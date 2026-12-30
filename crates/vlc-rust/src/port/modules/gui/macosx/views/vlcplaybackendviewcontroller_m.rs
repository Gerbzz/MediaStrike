//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/views/VLCPlaybackEndViewController.m`
//! (and its companion declaration in `VLCPlaybackEndViewController.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/views/VLCPlaybackEndViewController.m`
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version
//!   (`GPL-2.0-or-later`; compatible with VLC `LGPL-2.1-or-later` / `GPL-2.0-or-later` provenance).

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Countdown timeout in seconds before auto-advancing or returning to library (`kVLCPlaybackEndTimeout`).
pub const VLC_PLAYBACK_END_TIMEOUT_SECS: i64 = 10;

/// Countdown UI refresh interval in milliseconds (`kVLCPlaybackEndUpdateInterval = 0.1` s).
pub const VLC_PLAYBACK_END_UPDATE_INTERVAL_MS: i64 = 100;

/// Countdown timeout as a `VlcTick` duration.
pub const VLC_PLAYBACK_END_TIMEOUT_TICKS: VlcTick = vlc_tick_from_sec(VLC_PLAYBACK_END_TIMEOUT_SECS);

/// Countdown update interval as a `VlcTick` duration.
pub const VLC_PLAYBACK_END_UPDATE_INTERVAL_TICKS: VlcTick =
    vlc_tick_from_ms(VLC_PLAYBACK_END_UPDATE_INTERVAL_MS);

/// User defaults preference key controlling whether the playback-end view is enabled.
pub const VLC_PLAYBACK_END_VIEW_ENABLED_KEY: &str = "VLCPlaybackEndViewEnabledKey";

/// Notification posted when the playback-end view requests to be hidden.
pub const VLC_PLAYBACK_END_VIEW_HIDE_NOTIFICATION_NAME: &str = "VLCPlaybackEndViewRequestHide";

/// Notification posted when the user or timer chooses to return to the media library.
pub const VLC_PLAYBACK_END_VIEW_RETURN_TO_LIBRARY_NOTIFICATION_NAME: &str =
    "VLCPlaybackEndViewReturnToLibrary";

/// Nib / view resource identifier passed to `initWithNibName:bundle:`.
pub const VLC_PLAYBACK_END_VIEW_NIB_NAME: &str = "VLCPlaybackEndView";

/// Upstream `EXTENSIONS_VIDEO` from `include/vlc_interface.h`.
pub const EXTENSIONS_VIDEO: &str = "*.3g2;*.3gp;*.3gp2;*.3gpp;*.amrec;*.amv;*.asf;*.avi;*.bik;*.bin;*.crf;*.dav;*.divx;*.drc;*.dv;*.dvr-ms;*.evo;*.f4v;*.flv;*.gvi;*.gxf;*.iso;*.k3g;*.m1v;*.m2v;*.m2t;*.m2ts;*.m4v;*.mkv;*.mov;*.mp2;*.mp2v;*.mp4;*.mp4v;*.mpe;*.mpeg;*.mpeg1;*.mpeg2;*.mpeg4;*.mpg;*.mpv2;*.mts;*.mtv;*.mxf;*.mxg;*.nsv;*.nuv;*.ogg;*.ogm;*.ogv;*.ogx;*.ps;*.qt;*.rec;*.rm;*.rmvb;*.rpl;*.skm;*.thp;*.tod;*.tp;*.ts;*.tts;*.txd;*.vob;*.vp6;*.vro;*.webm;*.wm;*.wmv;*.wtv;*.xesc";

/// Upstream `EXTENSIONS_AUDIO` from `include/vlc_interface.h`.
pub const EXTENSIONS_AUDIO: &str = "*.3ga;*.669;*.a52;*.aac;*.ac3;*.adt;*.adts;*.aif;*.aifc;*.aiff;*.alac;*.amb;*.amr;*.aob;*.ape;*.au;*.awb;*.caf;*.dts;*.dsf;*.dff;*.flac;*.it;*.kar;*.m4a;*.m4b;*.m4p;*.m5p;*.mid;*.mka;*.mlp;*.mod;*.mpa;*.mp1;*.mp2;*.mp3;*.mpc;*.mpga;*.mus;*.oga;*.ogg;*.oma;*.opus;*.qcp;*.ra;*.rmi;*.s3m;*.sid;*.spx;*.tak;*.thd;*.tta;*.voc;*.vqf;*.w64;*.wav;*.wma;*.wv;*.xa;*.xm";

/// Upstream `EXTENSIONS_PLAYLIST` from `include/vlc_interface.h`.
pub const EXTENSIONS_PLAYLIST: &str = "*.asx;*.b4s;*.cue;*.ifo;*.m3u;*.m3u8;*.pls;*.ram;*.rar;*.sdp;*.vlc;*.xspf;*.wax;*.wpl;*.wvx;*.zip;*.conf";

/// Media library sub-type (`vlc_ml_media_subtype_t` from `include/vlc_media_library.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MediaSubType {
    #[default]
    Unknown,
    ShowEpisode,
    Movie,
    AlbumTrack,
}

/// Actions bound to UI controls on `VLCPlaybackEndViewController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaybackEndAction {
    ReturnToLibrary,
    RestartPlayQueue,
    PlayNextItem,
}

/// Lightweight model of an AppKit `NSTextField` outlet.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TextFieldState {
    pub string_value: String,
    pub hidden: bool,
}

/// Lightweight model of an AppKit `NSButton` outlet.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ButtonState {
    pub title: String,
    pub hidden: bool,
    pub action: Option<PlaybackEndAction>,
}

/// Layer/container visual properties configured in `viewDidLoad`.
#[derive(Debug, Clone, PartialEq)]
pub struct ViewLayerStyle {
    pub wants_layer: bool,
    pub corner_radius: f64,
    pub border_width: f64,
    pub border_color_name: String,
}

impl Default for ViewLayerStyle {
    fn default() -> Self {
        Self {
            wants_layer: false,
            corner_radius: 0.0,
            border_width: 0.0,
            border_color_name: String::new(),
        }
    }
}

/// Repeating countdown timer state (`NSTimer` equivalent).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CountdownTimerState {
    pub active: bool,
    pub interval_ticks: VlcTick,
    pub repeats: bool,
}

impl CountdownTimerState {
    /// Invalidates the timer (`[timer invalidate]`).
    pub fn invalidate(&mut self) {
        self.active = false;
    }
}

/// Representation of `VLCInputItem` needed by the playback-end view controller.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlaybackInputItem {
    pub mrl: String,
    pub decoded_mrl: String,
    pub title: String,
    pub is_stream: bool,
}

impl PlaybackInputItem {
    /// Builds a local file `PlaybackInputItem` from a directory path and file name.
    pub fn from_file_path(parent_folder: &str, file_name: &str) -> Self {
        let joined = join_folder_and_file(parent_folder, file_name);
        let mrl = path_to_file_url(&joined);
        let title = file_name.to_string();
        Self {
            mrl,
            decoded_mrl: joined,
            title,
            is_stream: false,
        }
    }
}

/// Representation of `VLCMediaLibraryMediaItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaLibraryItem {
    pub id: i64,
    pub media_sub_type: MediaSubType,
    pub album_id: i64,
    pub input_item: PlaybackInputItem,
}

/// Representation of `VLCMediaLibraryAlbum`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MediaLibraryAlbum {
    pub album_id: i64,
    pub media_items: Vec<MediaLibraryItem>,
}

/// Representation of `VLCMediaLibraryShow`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MediaLibraryShow {
    pub show_id: i64,
    pub name: String,
    pub media_items: Vec<MediaLibraryItem>,
}

/// Side-effect events emitted by `VLCPlaybackEndViewController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PlaybackEndEvent {
    NotificationPosted {
        name: String,
    },
    PlayQueuePlayAtIndex {
        index: usize,
    },
    PlayQueueAddAndPlay {
        item: PlaybackInputItem,
        position: isize,
        start_playback: bool,
    },
    LogMessage {
        message: String,
    },
}

/// Environment/host adapter abstracting `VLCMain`, `VLCMediaLibrary`, `NSFileManager`,
/// `NSNotificationCenter`, and UI unit constants.
pub trait PlaybackEndEnvironment {
    /// Currently playing item from `VLCPlayQueueController.currentlyPlayingInputItem`.
    fn currently_playing_input_item(&self) -> Option<PlaybackInputItem>;

    /// Looks up a media library item matching `mrl` (`[VLCMediaLibraryMediaItem mediaItemForURL:]`).
    fn media_item_for_url(&self, mrl: &str) -> Option<MediaLibraryItem>;

    /// Returns the media items belonging to `album_id` (`[VLCMediaLibraryAlbum albumWithID:].mediaItems`).
    fn album_media_items(&self, album_id: i64) -> Option<Vec<MediaLibraryItem>>;

    /// Returns all shows in the media library (`libraryModel.listOfShows`).
    fn list_of_shows(&self) -> Vec<MediaLibraryShow>;

    /// Lists file names inside `parent_folder_path` (`NSFileManager.contentsOfDirectoryAtPath:`).
    fn contents_of_directory(&self, parent_folder_path: &str) -> VlcResult<Vec<String>>;

    /// Creates a `PlaybackInputItem` from a resolved file URL (`[VLCInputItem inputItemFromURL:]`).
    fn input_item_from_url(&self, file_url: &str, decoded_path: &str) -> Option<PlaybackInputItem>;

    /// Plays the item at `index` in the play queue (`playItemAtIndex:`).
    fn play_item_at_index(&mut self, index: usize);

    /// Appends or inserts `item` into the play queue (`addInputItem:atPosition:startPlayback:`).
    fn add_input_item(&mut self, item: &PlaybackInputItem, position: isize, start_playback: bool);

    /// Posts a notification on `NSNotificationCenter.defaultCenter`.
    fn post_notification(&mut self, name: &str);

    /// Records a diagnostic log line.
    fn log_message(&mut self, message: &str);

    /// Corner radius from `VLCUIUnits.cornerRadius`.
    fn ui_corner_radius(&self) -> f64 {
        5.0
    }

    /// Border thickness from `VLCUIUnits.borderThickness`.
    fn ui_border_thickness(&self) -> f64 {
        1.0
    }
}

/// Self-contained in-memory implementation of `PlaybackEndEnvironment` for host wiring and tests.
#[derive(Debug, Clone, Default)]
pub struct InMemoryPlaybackEndEnvironment {
    pub currently_playing: Option<PlaybackInputItem>,
    pub media_items_by_mrl: HashMap<String, MediaLibraryItem>,
    pub albums: HashMap<i64, Vec<MediaLibraryItem>>,
    pub shows: Vec<MediaLibraryShow>,
    pub directories: HashMap<String, VlcResult<Vec<String>>>,
    pub events: Vec<PlaybackEndEvent>,
}

impl InMemoryPlaybackEndEnvironment {
    pub fn new() -> Self {
        Self::default()
    }
}

impl PlaybackEndEnvironment for InMemoryPlaybackEndEnvironment {
    fn currently_playing_input_item(&self) -> Option<PlaybackInputItem> {
        self.currently_playing.clone()
    }

    fn media_item_for_url(&self, mrl: &str) -> Option<MediaLibraryItem> {
        self.media_items_by_mrl.get(mrl).cloned()
    }

    fn album_media_items(&self, album_id: i64) -> Option<Vec<MediaLibraryItem>> {
        self.albums.get(&album_id).cloned()
    }

    fn list_of_shows(&self) -> Vec<MediaLibraryShow> {
        self.shows.clone()
    }

    fn contents_of_directory(&self, parent_folder_path: &str) -> VlcResult<Vec<String>> {
        match self.directories.get(parent_folder_path) {
            Some(Ok(entries)) => Ok(entries.clone()),
            Some(Err(err)) => Err(err.clone()),
            None => Err(VlcError::NotFound(format!(
                "directory not found: {parent_folder_path}"
            ))),
        }
    }

    fn input_item_from_url(&self, file_url: &str, decoded_path: &str) -> Option<PlaybackInputItem> {
        let title = last_path_component(decoded_path)
            .unwrap_or(decoded_path)
            .to_string();
        Some(PlaybackInputItem {
            mrl: file_url.to_string(),
            decoded_mrl: decoded_path.to_string(),
            title,
            is_stream: false,
        })
    }

    fn play_item_at_index(&mut self, index: usize) {
        self.events
            .push(PlaybackEndEvent::PlayQueuePlayAtIndex { index });
    }

    fn add_input_item(&mut self, item: &PlaybackInputItem, position: isize, start_playback: bool) {
        self.events.push(PlaybackEndEvent::PlayQueueAddAndPlay {
            item: item.clone(),
            position,
            start_playback,
        });
    }

    fn post_notification(&mut self, name: &str) {
        self.events.push(PlaybackEndEvent::NotificationPosted {
            name: name.to_string(),
        });
    }

    fn log_message(&mut self, message: &str) {
        self.events.push(PlaybackEndEvent::LogMessage {
            message: message.to_string(),
        });
    }
}

/// Pure-Rust state machine & view controller ported from `VLCPlaybackEndViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCPlaybackEndViewController {
    pub nib_name: String,
    pub layer_style: ViewLayerStyle,
    pub large_title_label: TextFieldState,
    pub countdown_label: TextFieldState,
    pub return_to_library_button: ButtonState,
    pub restart_play_queue_button: ButtonState,
    pub play_next_item_button: ButtonState,
    pub hide_library_controls: bool,
    pub countdown_timer: CountdownTimerState,
    pub timeout_tick: VlcTick,
    pub next_item: Option<PlaybackInputItem>,
}

impl Default for VLCPlaybackEndViewController {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCPlaybackEndViewController {
    /// Creates a new controller initialized with `VLCPlaybackEndView` nib metadata (`init`).
    pub fn new() -> Self {
        Self {
            nib_name: VLC_PLAYBACK_END_VIEW_NIB_NAME.to_string(),
            layer_style: ViewLayerStyle::default(),
            large_title_label: TextFieldState::default(),
            countdown_label: TextFieldState::default(),
            return_to_library_button: ButtonState::default(),
            restart_play_queue_button: ButtonState::default(),
            play_next_item_button: ButtonState::default(),
            hide_library_controls: false,
            countdown_timer: CountdownTimerState::default(),
            timeout_tick: VLC_TICK_INVALID,
            next_item: None,
        }
    }

    /// Configures labels, button targets/actions, and layer borders (`viewDidLoad`).
    pub fn view_did_load(&mut self, env: &dyn PlaybackEndEnvironment) {
        self.layer_style = ViewLayerStyle {
            wants_layer: true,
            corner_radius: env.ui_corner_radius(),
            border_width: env.ui_border_thickness(),
            border_color_name: "VLCSubtleBorderColor".to_string(),
        };
        self.large_title_label.string_value = "Reached the end of the play queue".to_string();

        self.return_to_library_button.title = "Return to library".to_string();
        self.return_to_library_button.action = Some(PlaybackEndAction::ReturnToLibrary);

        self.restart_play_queue_button.title = "Restart play queue".to_string();
        self.restart_play_queue_button.action = Some(PlaybackEndAction::RestartPlayQueue);

        self.play_next_item_button.title = "Play next item".to_string();
        self.play_next_item_button.action = Some(PlaybackEndAction::PlayNextItem);
    }

    /// Resolves the next playable item, starts the 10s countdown timer, and renders the first tick (`startCountdown`).
    pub fn start_countdown(&mut self, env: &mut dyn PlaybackEndEnvironment, now_tick: VlcTick) {
        self.countdown_timer.invalidate();

        let current_input_item = env.currently_playing_input_item();
        self.next_item = match current_input_item {
            Some(ref current) => {
                if let Some(media_library_item) = env.media_item_for_url(&current.mrl) {
                    self.next_item_for_media_library_item(env, &media_library_item)
                } else {
                    self.next_item_for_input_item(env, current)
                }
            }
            None => None,
        };

        self.play_next_item_button.hidden = self.next_item.is_none();
        self.timeout_tick = now_tick.saturating_add(VLC_PLAYBACK_END_TIMEOUT_TICKS);
        self.countdown_timer = CountdownTimerState {
            active: true,
            interval_ticks: VLC_PLAYBACK_END_UPDATE_INTERVAL_TICKS,
            repeats: true,
        };
        self.handle_update_interval(env, now_tick);
    }

    /// Finds the next item in an album or TV show, falling back to sibling directory scan (`nextItemForMediaLibraryItem:`).
    pub fn next_item_for_media_library_item(
        &self,
        env: &mut dyn PlaybackEndEnvironment,
        item: &MediaLibraryItem,
    ) -> Option<PlaybackInputItem> {
        let mut parent_collection: Option<Vec<MediaLibraryItem>> = None;
        let mut item_index: Option<usize> = None;

        match item.media_sub_type {
            MediaSubType::AlbumTrack => {
                if let Some(items) = env.album_media_items(item.album_id) {
                    item_index = index_of_media_library_item(&items, item);
                    parent_collection = Some(items);
                }
            }
            MediaSubType::ShowEpisode => {
                let shows = env.list_of_shows();
                for show in shows {
                    if let Some(idx) = index_of_media_library_item(&show.media_items, item) {
                        item_index = Some(idx);
                        parent_collection = Some(show.media_items);
                        break;
                    }
                }
            }
            MediaSubType::Unknown | MediaSubType::Movie => {}
        }

        if let (Some(collection), Some(idx)) = (parent_collection, item_index) {
            if idx + 1 < collection.len() {
                return Some(collection[idx + 1].input_item.clone());
            }
        }

        self.next_item_for_input_item(env, &item.input_item)
    }

    /// Scans the parent folder of `item` for the next sorted playable media file (`nextItemForInputItem:`).
    pub fn next_item_for_input_item(
        &self,
        env: &mut dyn PlaybackEndEnvironment,
        item: &PlaybackInputItem,
    ) -> Option<PlaybackInputItem> {
        if item.is_stream {
            return None;
        }

        let item_path = mrl_to_path(&item.mrl)?;
        let parent_folder_path = parent_folder(&item_path)?;
        let current_file_name = last_path_component(&item_path)?;

        let sibling_paths = match env.contents_of_directory(&parent_folder_path) {
            Ok(paths) => paths,
            Err(err) => {
                env.log_message(&format!(
                    "Could not find siblings for item: {}\n\tReceived error:{}",
                    item.decoded_mrl, err
                ));
                return None;
            }
        };

        let playable_extensions = playable_media_extensions();
        let mut playable_siblings: Vec<String> = sibling_paths
            .into_iter()
            .filter(|name| {
                path_extension(name)
                    .map(|ext| playable_extensions.contains(&ext.to_ascii_lowercase()))
                    .unwrap_or(false)
            })
            .collect();

        playable_siblings.sort_by(|a, b| {
            a.to_lowercase()
                .cmp(&b.to_lowercase())
                .then_with(|| a.cmp(b))
        });

        let item_idx = playable_siblings.iter().position(|name| name == current_file_name)?;
        if item_idx + 1 >= playable_siblings.len() {
            env.log_message("Played item was last in parent folder.");
            return None;
        }

        let next_file_name = &playable_siblings[item_idx + 1];
        let next_decoded_path = join_folder_and_file(&parent_folder_path, next_file_name);
        let next_file_url = path_to_file_url(&next_decoded_path);
        env.input_item_from_url(&next_file_url, &next_decoded_path)
    }

    /// Updates the countdown label or fires the timeout action when `now_tick >= timeout_tick` (`handleUpdateInterval:`).
    pub fn handle_update_interval(&mut self, env: &mut dyn PlaybackEndEnvironment, now_tick: VlcTick) {
        let time_remaining = self.timeout_tick.saturating_sub(now_tick);
        if time_remaining <= 0 {
            if self.next_item.is_some() {
                self.play_next_item(env);
            } else {
                self.return_to_library(env);
            }
            return;
        }

        let remaining_time_string = format_relative_countdown(time_remaining);
        let countdown_label_string = if let Some(ref next_item) = self.next_item {
            format!("Playing {} {}", next_item.title, remaining_time_string)
        } else {
            format!("Returning to library {}", remaining_time_string)
        };
        self.countdown_label.string_value = countdown_label_string;
    }

    /// Toggles library control visibility (`setHideLibraryControls:`).
    pub fn set_hide_library_controls(&mut self, hide_library_controls: bool) {
        if self.hide_library_controls == hide_library_controls {
            return;
        }
        self.hide_library_controls = hide_library_controls;
        self.countdown_label.hidden = hide_library_controls;
        self.return_to_library_button.hidden = hide_library_controls;
    }

    /// Stops the countdown and requests return to library + hiding the overlay (`returnToLibrary:`).
    pub fn return_to_library(&mut self, env: &mut dyn PlaybackEndEnvironment) {
        self.countdown_timer.invalidate();
        env.post_notification(VLC_PLAYBACK_END_VIEW_RETURN_TO_LIBRARY_NOTIFICATION_NAME);
        env.post_notification(VLC_PLAYBACK_END_VIEW_HIDE_NOTIFICATION_NAME);
    }

    /// Stops the countdown, restarts the play queue at index 0, and hides the overlay (`restartPlayQueue:`).
    pub fn restart_play_queue(&mut self, env: &mut dyn PlaybackEndEnvironment) {
        self.countdown_timer.invalidate();
        env.play_item_at_index(0);
        env.post_notification(VLC_PLAYBACK_END_VIEW_HIDE_NOTIFICATION_NAME);
    }

    /// Stops the countdown, enqueues `next_item` and starts playback if present, then hides the overlay (`playNextItem:`).
    pub fn play_next_item(&mut self, env: &mut dyn PlaybackEndEnvironment) {
        self.countdown_timer.invalidate();
        let Some(ref next_item) = self.next_item else {
            return;
        };
        env.add_input_item(next_item, -1, true);
        env.post_notification(VLC_PLAYBACK_END_VIEW_HIDE_NOTIFICATION_NAME);
    }
}

/// Parses a VLC semicolon-delimited extension pattern string (e.g. `"*.mp4;*.mkv"`)
/// into lowercase extension strings without `"*."`, matching `extensionsArrayFromVLCStyleString:`.
pub fn extensions_array_from_vlc_style_string(vlc_extensions: &str) -> Vec<String> {
    vlc_extensions
        .split(';')
        .filter_map(|token| {
            let trimmed = token.trim();
            if trimmed.is_empty() {
                return None;
            }
            let stripped = trimmed
                .strip_prefix("*.")
                .or_else(|| trimmed.strip_prefix('.'))
                .unwrap_or(trimmed);
            if stripped.is_empty() {
                None
            } else {
                Some(stripped.to_ascii_lowercase())
            }
        })
        .collect()
}

/// Builds the full `HashSet` of playable extensions from `EXTENSIONS_VIDEO`, `EXTENSIONS_AUDIO`, and `EXTENSIONS_PLAYLIST`.
pub fn playable_media_extensions() -> HashSet<String> {
    let mut set = HashSet::new();
    for group in [EXTENSIONS_VIDEO, EXTENSIONS_AUDIO, EXTENSIONS_PLAYLIST] {
        for ext in extensions_array_from_vlc_style_string(group) {
            set.insert(ext);
        }
    }
    set
}

/// Formats remaining ticks into a localized relative countdown string (e.g. `"in 10 seconds"`).
pub fn format_relative_countdown(time_remaining_ticks: VlcTick) -> String {
    if time_remaining_ticks <= 0 {
        return "now".to_string();
    }
    let ms = ms_from_vlc_tick(time_remaining_ticks).max(1);
    let whole_secs = (ms + 999) / 1000;
    if whole_secs >= 60 {
        let mins = whole_secs / 60;
        let secs = whole_secs % 60;
        if secs == 0 {
            if mins == 1 {
                "in 1 minute".to_string()
            } else {
                format!("in {mins} minutes")
            }
        } else {
            format!("in {mins}:{secs:02}")
        }
    } else if whole_secs == 1 {
        "in 1 second".to_string()
    } else {
        format!("in {whole_secs} seconds")
    }
}

fn index_of_media_library_item(
    items: &[MediaLibraryItem],
    target: &MediaLibraryItem,
) -> Option<usize> {
    items
        .iter()
        .position(|candidate| candidate.id == target.id || candidate.input_item.mrl == target.input_item.mrl)
}

fn mrl_to_path(mrl: &str) -> Option<String> {
    if mrl.is_empty() {
        return None;
    }
    if let Some(rest) = mrl.strip_prefix("file://") {
        let cleaned = if let Some(after_localhost) = rest.strip_prefix("localhost") {
            after_localhost
        } else {
            rest
        };
        if cleaned.is_empty() {
            return None;
        }
        return Some(percent_decode(cleaned));
    }
    if mrl.contains("://") {
        return None;
    }
    Some(mrl.to_string())
}

fn path_to_file_url(path: &str) -> String {
    if path.starts_with("file://") {
        return path.to_string();
    }
    let normalized = path.replace('\\', "/");
    if normalized.starts_with('/') {
        format!("file://{normalized}")
    } else {
        format!("file:///{normalized}")
    }
}

fn parent_folder(path: &str) -> Option<String> {
    let trimmed = path.trim_end_matches(['/', '\\']);
    let idx = trimmed.rfind(['/', '\\'])?;
    if idx == 0 {
        Some("/".to_string())
    } else {
        Some(trimmed[..idx].to_string())
    }
}

fn last_path_component(path: &str) -> Option<&str> {
    let trimmed = path.trim_end_matches(['/', '\\']);
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.rfind(['/', '\\']) {
        Some(idx) => {
            let name = &trimmed[idx + 1..];
            if name.is_empty() { None } else { Some(name) }
        }
        None => Some(trimmed),
    }
}

fn path_extension(file_name: &str) -> Option<&str> {
    let base = last_path_component(file_name)?;
    let dot_idx = base.rfind('.')?;
    if dot_idx == 0 || dot_idx + 1 >= base.len() {
        return None;
    }
    Some(&base[dot_idx + 1..])
}

fn join_folder_and_file(parent_folder: &str, file_name: &str) -> String {
    if parent_folder == "/" {
        format!("/{file_name}")
    } else if parent_folder.ends_with('/') || parent_folder.ends_with('\\') {
        format!("{parent_folder}{file_name}")
    } else {
        format!("{parent_folder}/{file_name}")
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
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

    fn make_item(id: i64, title: &str, mrl: &str, sub_type: MediaSubType, album_id: i64) -> MediaLibraryItem {
        MediaLibraryItem {
            id,
            media_sub_type: sub_type,
            album_id,
            input_item: PlaybackInputItem {
                mrl: mrl.to_string(),
                decoded_mrl: mrl.trim_start_matches("file://").to_string(),
                title: title.to_string(),
                is_stream: false,
            },
        }
    }

    #[test]
    fn view_did_load_and_hide_library_controls() {
        let env = InMemoryPlaybackEndEnvironment::new();
        let mut ctrl = VLCPlaybackEndViewController::new();
        assert_eq!(ctrl.nib_name, VLC_PLAYBACK_END_VIEW_NIB_NAME);

        ctrl.view_did_load(&env);
        assert!(ctrl.layer_style.wants_layer);
        assert_eq!(ctrl.large_title_label.string_value, "Reached the end of the play queue");
        assert_eq!(ctrl.return_to_library_button.action, Some(PlaybackEndAction::ReturnToLibrary));
        assert_eq!(ctrl.restart_play_queue_button.action, Some(PlaybackEndAction::RestartPlayQueue));
        assert_eq!(ctrl.play_next_item_button.action, Some(PlaybackEndAction::PlayNextItem));

        ctrl.set_hide_library_controls(true);
        assert!(ctrl.hide_library_controls);
        assert!(ctrl.countdown_label.hidden);
        assert!(ctrl.return_to_library_button.hidden);

        // Idempotent repeat call keeps state unchanged, toggling false restores visibility.
        ctrl.set_hide_library_controls(true);
        assert!(ctrl.countdown_label.hidden);
        ctrl.set_hide_library_controls(false);
        assert!(!ctrl.hide_library_controls);
        assert!(!ctrl.countdown_label.hidden);
        assert!(!ctrl.return_to_library_button.hidden);
    }

    #[test]
    fn next_item_for_input_item_filters_and_sorts_siblings() {
        let mut env = InMemoryPlaybackEndEnvironment::new();
        env.directories.insert(
            "/media/movies".to_string(),
            Ok(vec![
                "notes.txt".to_string(),
                "ep02.MKV".to_string(),
                "ep01.mp4".to_string(),
                "cover.jpg".to_string(),
                "ep03.webm".to_string(),
            ]),
        );

        let ctrl = VLCPlaybackEndViewController::new();
        let stream = PlaybackInputItem {
            mrl: "https://example.org/live.m3u8".to_string(),
            decoded_mrl: "https://example.org/live.m3u8".to_string(),
            title: "Live".to_string(),
            is_stream: true,
        };
        assert_eq!(ctrl.next_item_for_input_item(&mut env, &stream), None);

        let ep1 = PlaybackInputItem::from_file_path("/media/movies", "ep01.mp4");
        let next = ctrl.next_item_for_input_item(&mut env, &ep1).expect("should find ep02.MKV");
        assert_eq!(next.mrl, "file:///media/movies/ep02.MKV");
        assert_eq!(next.title, "ep02.MKV");

        let ep3 = PlaybackInputItem::from_file_path("/media/movies", "ep03.webm");
        assert_eq!(ctrl.next_item_for_input_item(&mut env, &ep3), None);
    }

    #[test]
    fn next_item_for_media_library_album_and_show_with_fallback() {
        let mut env = InMemoryPlaybackEndEnvironment::new();
        let track1 = make_item(1, "Track 1", "file:///music/01.flac", MediaSubType::AlbumTrack, 42);
        let track2 = make_item(2, "Track 2", "file:///music/02.flac", MediaSubType::AlbumTrack, 42);
        env.albums.insert(42, vec![track1.clone(), track2.clone()]);

        let ep1 = make_item(10, "Episode 1", "file:///shows/s01e01.mkv", MediaSubType::ShowEpisode, 0);
        let ep2 = make_item(11, "Episode 2", "file:///shows/s01e02.mkv", MediaSubType::ShowEpisode, 0);
        env.shows.push(MediaLibraryShow {
            show_id: 7,
            name: "Demo Show".to_string(),
            media_items: vec![ep1.clone(), ep2.clone()],
        });
        env.directories.insert(
            "/shows".to_string(),
            Ok(vec!["s01e01.mkv".to_string(), "s01e02.mkv".to_string(), "s01e03.mkv".to_string()]),
        );

        let ctrl = VLCPlaybackEndViewController::new();
        assert_eq!(
            ctrl.next_item_for_media_library_item(&mut env, &track1).map(|i| i.mrl),
            Some("file:///music/02.flac".to_string())
        );
        assert_eq!(
            ctrl.next_item_for_media_library_item(&mut env, &ep1).map(|i| i.mrl),
            Some("file:///shows/s01e02.mkv".to_string())
        );
        // At end of show, falls back to directory scan and discovers s01e03.mkv.
        assert_eq!(
            ctrl.next_item_for_media_library_item(&mut env, &ep2).map(|i| i.mrl),
            Some("file:///shows/s01e03.mkv".to_string())
        );
    }

    #[test]
    fn start_countdown_updates_label_and_triggers_next_item_on_timeout() {
        let mut env = InMemoryPlaybackEndEnvironment::new();
        let track1 = make_item(1, "Track 1", "file:///music/01.mp3", MediaSubType::AlbumTrack, 9);
        let track2 = make_item(2, "Track 2", "file:///music/02.mp3", MediaSubType::AlbumTrack, 9);
        env.currently_playing = Some(track1.input_item.clone());
        env.media_items_by_mrl.insert(track1.input_item.mrl.clone(), track1);
        env.albums.insert(9, vec![
            make_item(1, "Track 1", "file:///music/01.mp3", MediaSubType::AlbumTrack, 9),
            track2.clone(),
        ]);

        let mut ctrl = VLCPlaybackEndViewController::new();
        ctrl.view_did_load(&env);
        let t0 = VLC_TICK_0 + vlc_tick_from_sec(100);
        ctrl.start_countdown(&mut env, t0);

        assert!(ctrl.countdown_timer.active);
        assert!(!ctrl.play_next_item_button.hidden);
        assert_eq!(ctrl.countdown_label.string_value, "Playing Track 2 in 10 seconds");

        ctrl.handle_update_interval(&mut env, t0 + vlc_tick_from_sec(9) + vlc_tick_from_ms(500));
        assert_eq!(ctrl.countdown_label.string_value, "Playing Track 2 in 1 second");

        ctrl.handle_update_interval(&mut env, t0 + VLC_PLAYBACK_END_TIMEOUT_TICKS);
        assert!(!ctrl.countdown_timer.active);
        assert_eq!(
            env.events,
            vec![
                PlaybackEndEvent::PlayQueueAddAndPlay {
                    item: track2.input_item,
                    position: -1,
                    start_playback: true,
                },
                PlaybackEndEvent::NotificationPosted {
                    name: VLC_PLAYBACK_END_VIEW_HIDE_NOTIFICATION_NAME.to_string(),
                },
            ]
        );
    }

    #[test]
    fn actions_invalidate_timer_and_guard_missing_next_item() {
        let mut env = InMemoryPlaybackEndEnvironment::new();
        let mut ctrl = VLCPlaybackEndViewController::new();
        ctrl.start_countdown(&mut env, VLC_TICK_0);
        assert!(ctrl.play_next_item_button.hidden);
        assert_eq!(ctrl.countdown_label.string_value, "Returning to library in 10 seconds");

        // play_next_item invalidates timer and returns early when next_item is None.
        ctrl.play_next_item(&mut env);
        assert!(!ctrl.countdown_timer.active);
        assert!(env.events.is_empty());

        ctrl.restart_play_queue(&mut env);
        assert_eq!(
            env.events,
            vec![
                PlaybackEndEvent::PlayQueuePlayAtIndex { index: 0 },
                PlaybackEndEvent::NotificationPosted {
                    name: VLC_PLAYBACK_END_VIEW_HIDE_NOTIFICATION_NAME.to_string(),
                },
            ]
        );

        env.events.clear();
        ctrl.handle_update_interval(&mut env, VLC_TICK_0 + VLC_PLAYBACK_END_TIMEOUT_TICKS);
        assert_eq!(
            env.events,
            vec![
                PlaybackEndEvent::NotificationPosted {
                    name: VLC_PLAYBACK_END_VIEW_RETURN_TO_LIBRARY_NOTIFICATION_NAME.to_string(),
                },
                PlaybackEndEvent::NotificationPosted {
                    name: VLC_PLAYBACK_END_VIEW_HIDE_NOTIFICATION_NAME.to_string(),
                },
            ]
        );
    }
}
