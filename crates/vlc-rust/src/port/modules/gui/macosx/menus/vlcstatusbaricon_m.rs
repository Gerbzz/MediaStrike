//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/menus/VLCStatusBarIcon.m`
//! (with interface declarations from `modules/gui/macosx/menus/VLCStatusBarIcon.h`).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/menus/VLCStatusBarIcon.m`
//! - Copyright (C) 2016-2019 VLC authors and VideoLAN
//! - Authors: Goran Dokic, Felix Paul Kühne
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (compatible with `vlc-rust` crate
//!   LGPL-2.1-or-later / GPL-2.0-or-later provenance).
//!
//! This module models the macOS status bar icon controller/delegate state machine,
//! notification observers, metadata & time formatting, dynamic Path/URL menu action
//! resolution, and playback control dispatch without Cocoa/FFI dependencies.

use std::fmt;

use crate::prelude::*;

/// Main menu nib resource name loaded during initialization.
pub const STATUS_BAR_ICON_NIB_NAME: &str = "VLCStatusBarIconMainMenu";

/// Configuration variable controlling status bar icon visibility (`0` or `1`).
pub const CONFIG_KEY_MACOSX_STATUSICON: &str = "macosx-statusicon";

/// Autosave identifier assigned to the `NSStatusItem`.
pub const STATUS_BAR_ITEM_AUTOSAVE_NAME: &str = "statusBarItem";

/// KVO key path observed on the status bar item.
pub const KVO_KEYPATH_IS_VISIBLE: &str = "isVisible";

/// Notification names observed by `VLCStatusBarIcon`.
pub const NOTIF_PLAYER_TIME_AND_POSITION_CHANGED: &str = "VLCPlayerTimeAndPositionChanged";
pub const NOTIF_PLAYER_CURRENT_MEDIA_ITEM_CHANGED: &str = "VLCPlayerCurrentMediaItemChanged";
pub const NOTIF_PLAYBACK_HAS_PREVIOUS_CHANGED: &str = "VLCPlaybackHasPreviousChanged";
pub const NOTIF_PLAYBACK_HAS_NEXT_CHANGED: &str = "VLCPlaybackHasNextChanged";
pub const NOTIF_PLAYER_STATE_CHANGED: &str = "VLCPlayerStateChanged";
pub const NOTIF_CONFIGURATION_CHANGED: &str = "VLCConfigurationChangedNotification";

/// Placeholder displayed when no media is active or duration is unknown.
pub const TIME_PLACEHOLDER: &str = "--:--";

/// Infinity symbol displayed for live/unbounded streams (`duration == 0`).
pub const INFINITY_SYMBOL: &str = "\u{221E}";

/// Default title shown when nothing is playing.
pub const DEFAULT_TITLE: &str = "VLC media player";

/// Default artist/status string shown when nothing is playing.
pub const DEFAULT_ARTIST: &str = "Nothing playing";

/// Player playback state (`enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Play queue ordering mode (`enum vlc_playlist_playback_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Binary toggle state matching `NSControlStateValue`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlState {
    #[default]
    Off,
    On,
}

/// Status item removal behavior (`NSStatusItemBehavior`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum StatusItemBehavior {
    #[default]
    RemovalAllowed,
}

/// Image asset reference used by buttons, cover art view, and the status item.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ImageSource {
    /// Fallback artwork (`NSImage.VLCNoArtImage`).
    NoArt,
    /// Status bar menu icon (`NSImage.VLCStatusBarIconImage`).
    StatusBarIcon { template: bool },
    /// SF Symbol introduced in macOS 11.0+.
    SystemSymbol {
        name: &'static str,
        accessibility_description: &'static str,
    },
    /// Resolved artwork identifier/path from `VLCLibraryImageCache`.
    Thumbnail(String),
}

/// State of an `NSButton` outlet.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ButtonState {
    pub image: Option<ImageSource>,
    pub alternate_image: Option<ImageSource>,
    pub accessibility_label: String,
    pub enabled: bool,
    pub state: ControlState,
}

/// State of an `NSMenuItem` outlet.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MenuItemState {
    pub title: String,
    pub enabled: bool,
    pub hidden: bool,
}

/// State of the `NSStatusItem` managed by `VLCStatusBarIcon`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StatusItemState {
    pub created: bool,
    pub visible: bool,
    pub highlight_mode: bool,
    pub enabled: bool,
    pub image: Option<ImageSource>,
    pub behavior: StatusItemBehavior,
    pub autosave_name: String,
    pub observing_is_visible: bool,
}

impl Default for StatusItemState {
    fn default() -> Self {
        Self {
            created: false,
            visible: false,
            highlight_mode: false,
            enabled: false,
            image: None,
            behavior: StatusItemBehavior::RemovalAllowed,
            autosave_name: String::new(),
            observing_is_visible: false,
        }
    }
}

/// View autoresizing mask flags (`NSViewAutoresizing`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ViewLayoutFlags {
    pub width_sizable: bool,
}

/// Now-playing metadata & duration snapshot from `VLCInputItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputItemSnapshot {
    /// Stable identity token matching `inputItem == playerController.currentMedia`.
    pub id: u64,
    pub duration: VlcTick,
    pub decoded_mrl: Option<String>,
    pub title: Option<String>,
    pub now_playing: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
}

/// Snapshot of `VLCPlayerController` and `VLCPlayQueueController` state.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlayerSnapshot {
    pub player_state: PlayerState,
    pub time: VlcTick,
    pub current_media: Option<InputItemSnapshot>,
    pub has_previous: bool,
    pub has_next: bool,
    pub playback_order: PlaybackOrder,
}

/// Side-effect commands emitted by `VLCStatusBarIcon` actions and observers.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum StatusBarCommand {
    LoadNib {
        name: String,
    },
    ConfigPutInt {
        key: String,
        value: i64,
    },
    LogDebug(String),
    RequestThumbnail {
        item_id: u64,
        decoded_mrl: Option<String>,
    },
    RevealInFinder {
        path: String,
    },
    CopyToClipboard {
        text: String,
    },
    ActivateAppAndShowMainWindow,
    ShowMiniAudioPlayer,
    PlayerPause,
    PlayerResume,
    StartPlayQueue,
    PlayNextItem,
    PlayPreviousItem,
    SetPlaybackOrder(PlaybackOrder),
    QuitVlc {
        intf_id: u64,
    },
}

/// Parsed URI components needed by `updateDynamicMenuItemText` and
/// `copyOrOpenCurrentPlaybackItem:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ParsedUri {
    pub scheme: String,
    pub path: String,
}

/// Formats `ticks` as `h:mm:ss` (when `hours > 0`) or `mm:ss`, prefixed with `-`
/// if negative, matching VLC's `vlc_tick_to_str`.
pub fn vlc_tick_to_str(ticks: VlcTick) -> String {
    let negative = ticks < 0;
    let abs_ticks = ticks.unsigned_abs();
    let total_seconds = abs_ticks / (CLOCK_FREQ as u64);
    let seconds = total_seconds % 60;
    let total_minutes = total_seconds / 60;
    let minutes = total_minutes % 60;
    let hours = total_minutes / 60;

    let core = if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes:02}:{seconds:02}")
    };

    if negative {
        format!("-{core}")
    } else {
        core
    }
}

/// Formats elapsed or remaining time matching
/// `[NSString stringWithDuration:currentTime:negative:]` in `NSString+Helpers.m`.
pub fn format_duration(duration: VlcTick, current_time: VlcTick, negative: bool) -> String {
    if negative && duration > 0 {
        let remaining = if duration > current_time {
            duration - current_time
        } else {
            0
        };
        format!("-{}", vlc_tick_to_str(remaining))
    } else {
        vlc_tick_to_str(current_time)
    }
}

/// Parses a URL string into its lowercase scheme and decoded path, matching
/// the subset of `[NSURL URLWithString:]` used by `VLCStatusBarIcon`.
pub fn parse_uri(raw: &str) -> Option<ParsedUri> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let colon_idx = trimmed.find(':')?;
    let scheme_raw = &trimmed[..colon_idx];
    if scheme_raw.is_empty()
        || !scheme_raw
            .bytes()
            .enumerate()
            .all(|(idx, b)| match idx {
                0 => b.is_ascii_alphabetic(),
                _ => b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'),
            })
    {
        return None;
    }

    let scheme = scheme_raw.to_ascii_lowercase();
    let after_colon = &trimmed[colon_idx + 1..];
    let without_fragment = after_colon.split('#').next().unwrap_or("");
    let without_query = without_fragment.split('?').next().unwrap_or("");

    let path_raw = if let Some(rest) = without_query.strip_prefix("//") {
        // Strip authority (`host[:port]`) if present, leaving `/...` or empty.
        match rest.find('/') {
            Some(slash) => &rest[slash..],
            None => "",
        }
    } else {
        without_query
    };

    Some(ParsedUri {
        scheme,
        path: percent_decode(path_raw),
    })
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

/// Controller/delegate for VLC's macOS menu-bar status item (`VLCStatusBarIcon`).
#[derive(Debug, Clone)]
pub struct VlcStatusBarIcon {
    /// Interface thread handle identifier (`intf_thread_t *_intf`).
    pub intf_id: u64,

    /// Status bar item state (`statusItem`).
    pub status_item: StatusItemState,

    /// Layout masks for container views.
    pub controls_view_layout: ViewLayoutFlags,
    pub playback_info_view_layout: ViewLayoutFlags,

    /// Now Playing label outlets.
    pub title_field: String,
    pub artist_field: String,
    pub album_field: String,
    pub progress_field: String,
    pub separator_field: String,
    pub total_field: String,
    pub progress_enabled: bool,
    pub separator_enabled: bool,
    pub total_enabled: bool,
    pub cover_image: ImageSource,

    /// Player control button outlets.
    pub backwards_button: ButtonState,
    pub play_pause_button: ButtonState,
    pub forward_button: ButtonState,
    pub random_button: ButtonState,

    /// Menu item outlets.
    pub path_action_item: MenuItemState,
    pub show_main_window_item: MenuItemState,
    pub quit_item: MenuItemState,

    /// Internal controller state.
    pub show_time_elapsed: bool,
    pub current_playback_url: Option<String>,
    pub current_media_id: Option<u64>,
    pub menu_delegate_attached: bool,
    pub registered_notifications: Vec<&'static str>,
    pub is_deallocated: bool,

    /// Queue of emitted commands for host execution / inspection.
    pub pending_commands: Vec<StatusBarCommand>,
}

impl fmt::Display for VlcStatusBarIcon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VlcStatusBarIcon(intf={}, visible={}, title={:?}, progress={}/{})",
            self.intf_id,
            self.status_item.visible,
            self.title_field,
            self.progress_field,
            self.total_field
        )
    }
}

impl VlcStatusBarIcon {
    /// Equivalent to `-[VLCStatusBarIcon init:]`.
    pub fn new(intf_id: u64) -> Self {
        let mut instance = Self {
            intf_id,
            status_item: StatusItemState::default(),
            controls_view_layout: ViewLayoutFlags::default(),
            playback_info_view_layout: ViewLayoutFlags::default(),
            title_field: String::new(),
            artist_field: String::new(),
            album_field: String::new(),
            progress_field: TIME_PLACEHOLDER.to_string(),
            separator_field: "/".to_string(),
            total_field: TIME_PLACEHOLDER.to_string(),
            progress_enabled: true,
            separator_enabled: true,
            total_enabled: true,
            cover_image: ImageSource::NoArt,
            backwards_button: ButtonState {
                enabled: true,
                ..ButtonState::default()
            },
            play_pause_button: ButtonState {
                enabled: true,
                ..ButtonState::default()
            },
            forward_button: ButtonState {
                enabled: true,
                ..ButtonState::default()
            },
            random_button: ButtonState {
                enabled: true,
                ..ButtonState::default()
            },
            path_action_item: MenuItemState {
                enabled: true,
                ..MenuItemState::default()
            },
            show_main_window_item: MenuItemState {
                enabled: true,
                ..MenuItemState::default()
            },
            quit_item: MenuItemState {
                enabled: true,
                ..MenuItemState::default()
            },
            show_time_elapsed: true,
            current_playback_url: None,
            current_media_id: None,
            menu_delegate_attached: false,
            registered_notifications: Vec::new(),
            is_deallocated: false,
            pending_commands: Vec::new(),
        };
        instance.pending_commands.push(StatusBarCommand::LoadNib {
            name: STATUS_BAR_ICON_NIB_NAME.to_string(),
        });
        instance
    }

    /// Equivalent to `-[VLCStatusBarIcon awakeFromNib]`.
    pub fn awake_from_nib(&mut self, macos_11_or_newer: bool, status_icon_enabled: bool) {
        self.controls_view_layout.width_sizable = true;
        self.playback_info_view_layout.width_sizable = true;

        if macos_11_or_newer {
            let back_img = ImageSource::SystemSymbol {
                name: "backward.fill",
                accessibility_description: "Previous",
            };
            self.backwards_button.image = Some(back_img.clone());
            self.backwards_button.alternate_image = Some(back_img);

            self.play_pause_button.image = Some(ImageSource::SystemSymbol {
                name: "play.fill",
                accessibility_description: "Play",
            });
            self.play_pause_button.alternate_image = Some(ImageSource::SystemSymbol {
                name: "pause.fill",
                accessibility_description: "Pause",
            });

            let fwd_img = ImageSource::SystemSymbol {
                name: "forward.fill",
                accessibility_description: "Next",
            };
            self.forward_button.image = Some(fwd_img.clone());
            self.forward_button.alternate_image = Some(fwd_img);

            self.random_button.image = Some(ImageSource::SystemSymbol {
                name: "shuffle",
                accessibility_description: "Shuffle",
            });
        }

        self.configuration_changed(status_icon_enabled);

        // Accessibility Attributes for Image Buttons
        self.backwards_button.accessibility_label = "Go to previous item".to_string();
        self.play_pause_button.accessibility_label = "Toggle Play/Pause".to_string();
        self.forward_button.accessibility_label = "Go to next item".to_string();
        self.random_button.accessibility_label = "Toggle random order playback".to_string();

        // Populate menu items with localized strings
        self.show_main_window_item.title = "Show Main Window".to_string();
        self.path_action_item.title = "Path/URL Action".to_string();
        self.quit_item.title = "Quit".to_string();

        self.show_time_elapsed = true;
        self.menu_delegate_attached = true;

        // Register notifications
        self.registered_notifications = vec![
            NOTIF_PLAYER_TIME_AND_POSITION_CHANGED,
            NOTIF_PLAYER_CURRENT_MEDIA_ITEM_CHANGED,
            NOTIF_PLAYBACK_HAS_PREVIOUS_CHANGED,
            NOTIF_PLAYBACK_HAS_NEXT_CHANGED,
            NOTIF_PLAYER_STATE_CHANGED,
            NOTIF_CONFIGURATION_CHANGED,
        ];

        self.input_item_changed(None);
        self.set_metadata(
            Some(DEFAULT_TITLE),
            Some(DEFAULT_ARTIST),
            None,
            ImageSource::NoArt,
        );
    }

    /// Equivalent to `-[VLCStatusBarIcon observeValueForKeyPath:ofObject:change:context:]`.
    pub fn observe_value_for_key_path(&mut self, key_path: &str, new_visible: bool) -> VlcResult<()> {
        if key_path == KVO_KEYPATH_IS_VISIBLE {
            self.status_item.visible = new_visible;
            let val_int = if new_visible { 1 } else { 0 };
            self.pending_commands.push(StatusBarCommand::LogDebug(format!(
                "Status bar icon visibility changed to {val_int}"
            )));
            self.pending_commands.push(StatusBarCommand::ConfigPutInt {
                key: CONFIG_KEY_MACOSX_STATUSICON.to_string(),
                value: val_int,
            });
            Ok(())
        } else {
            Err(VlcError::InvalidArg(format!(
                "unhandled keyPath `{key_path}`"
            )))
        }
    }

    /// Equivalent to `-[VLCStatusBarIcon configurationChanged:]`.
    pub fn configuration_changed(&mut self, status_icon_enabled: bool) {
        if status_icon_enabled {
            self.enable_menu_icon();
        } else {
            self.disable_status_item();
        }
    }

    /// Enables the Status Bar Item and initializes its image and context menu.
    pub fn enable_menu_icon(&mut self) {
        if !self.status_item.created {
            self.status_item.created = true;
            self.status_item.highlight_mode = true;
            self.status_item.enabled = true;
            self.status_item.image = Some(ImageSource::StatusBarIcon { template: true });
            self.status_item.behavior = StatusItemBehavior::RemovalAllowed;
            self.status_item.autosave_name = STATUS_BAR_ITEM_AUTOSAVE_NAME.to_string();
            self.status_item.observing_is_visible = true;
        }
        self.status_item.visible = true;
    }

    /// Hides the Status Bar Item if it has been created.
    pub fn disable_status_item(&mut self) {
        if !self.status_item.created {
            return;
        }
        self.status_item.visible = false;
    }

    /// Equivalent to `-[VLCStatusBarIcon dealloc]`.
    pub fn dealloc_cleanup(&mut self) {
        if self.status_item.created {
            self.status_item.observing_is_visible = false;
        }
        self.registered_notifications.clear();
        self.menu_delegate_attached = false;
        self.is_deallocated = true;
    }

    /// Menu update delegate (`menuNeedsUpdate:`), called before menu is displayed.
    pub fn menu_needs_update(&mut self, playback_order: PlaybackOrder) {
        self.update_menu_item_random(playback_order);
        self.update_dynamic_menu_item_text();
    }

    /// Callback to update current playback time (`updateTimeAndPosition:`).
    pub fn update_time_and_position(&mut self, player: &PlayerSnapshot) {
        if let Some(input_item) = &player.current_media {
            let duration = input_item.duration;
            let time = player.time;

            if duration == 0 {
                // Infinite duration
                self.progress_field = format_duration(duration, time, false);
                self.total_field = INFINITY_SYMBOL.to_string();
            } else {
                // Known duration
                if self.show_time_elapsed {
                    self.progress_field = format_duration(duration, time, false);
                } else {
                    self.progress_field = format_duration(duration, time, true);
                }
                self.total_field = vlc_tick_to_str(duration);
            }
        } else {
            // Nothing playing
            self.progress_field = TIME_PLACEHOLDER.to_string();
            self.total_field = TIME_PLACEHOLDER.to_string();
        }
    }

    /// Updates cached decoded MRL for the active media item.
    pub fn update_cached_url_of_current_media(&mut self, input_item: Option<&InputItemSnapshot>) {
        match input_item {
            Some(item) => {
                self.current_playback_url = item.decoded_mrl.clone();
            }
            None => {
                self.current_playback_url = None;
            }
        }
    }

    /// Equivalent to `-[VLCStatusBarIcon hasPreviousChanged:]`.
    pub fn has_previous_changed(&mut self, has_previous: bool) {
        self.backwards_button.enabled = has_previous;
    }

    /// Equivalent to `-[VLCStatusBarIcon hasNextChanged:]`.
    pub fn has_next_changed(&mut self, has_next: bool) {
        self.forward_button.enabled = has_next;
    }

    /// Equivalent to `-[VLCStatusBarIcon playerStateChanged:]`.
    pub fn player_state_changed(&mut self, player: &PlayerSnapshot) {
        let input_item = player.current_media.as_ref();
        match player.player_state {
            PlayerState::Playing => {
                self.play_pause_button.state = ControlState::On;
                self.set_progress_time_enabled(true);
                self.path_action_item.enabled = true;
                self.update_cached_url_of_current_media(input_item);
            }
            PlayerState::Paused => {
                self.play_pause_button.state = ControlState::Off;
                self.set_progress_time_enabled(true);
                self.path_action_item.enabled = true;
                self.update_cached_url_of_current_media(input_item);
            }
            PlayerState::Stopped => {
                self.play_pause_button.state = ControlState::Off;
                self.set_progress_time_enabled(false);
                self.path_action_item.enabled = false;
                self.current_playback_url = None;
            }
            PlayerState::Started | PlayerState::Stopping => {}
        }
    }

    /// Updates metadata for the currently playing item, or resets it if nothing is playing.
    pub fn input_item_changed(&mut self, input_item: Option<&InputItemSnapshot>) {
        self.update_cached_url_of_current_media(input_item);

        let cover_art_image = ImageSource::NoArt;
        let title: Option<&str>;
        let now_playing: Option<&str>;
        let mut artist: Option<&str>;
        let album: Option<&str>;

        if let Some(item) = input_item {
            self.current_media_id = Some(item.id);
            title = item.title.as_deref();
            now_playing = item.now_playing.as_deref();
            artist = item.artist.as_deref();
            album = item.album.as_deref();
        } else {
            self.current_media_id = None;
            title = Some(DEFAULT_TITLE);
            now_playing = None;
            artist = Some(DEFAULT_ARTIST);
            album = None;
        }

        // Hack to show now playing for streams (ICY)
        if now_playing.is_some() && artist.is_none() {
            artist = now_playing;
        }

        self.set_metadata(title, artist, album, cover_art_image);

        if let Some(item) = input_item {
            self.pending_commands.push(StatusBarCommand::RequestThumbnail {
                item_id: item.id,
                decoded_mrl: item.decoded_mrl.clone(),
            });
        }
    }

    /// Completes an asynchronous thumbnail lookup started by `input_item_changed`,
    /// mirroring the weakSelf + `inputItem != playerController.currentMedia` guard.
    pub fn apply_thumbnail_completion(
        &mut self,
        requested_item_id: u64,
        player_current_media_id: Option<u64>,
        thumbnail: Option<ImageSource>,
    ) -> bool {
        if self.is_deallocated || player_current_media_id != Some(requested_item_id) {
            return false;
        }
        self.cover_image = thumbnail.unwrap_or(ImageSource::NoArt);
        true
    }

    /// Updates dynamic Reveal-in-Finder / Copy-URL menu item title & visibility.
    pub fn update_dynamic_menu_item_text(&mut self) {
        let Some(url) = &self.current_playback_url else {
            self.path_action_item.hidden = true;
            return;
        };

        self.path_action_item.hidden = false;
        let is_file = parse_uri(url)
            .map(|u| u.scheme == "file")
            .unwrap_or(false);

        if is_file {
            self.path_action_item.title = "Reveal in Finder".to_string();
        } else {
            self.path_action_item.title = "Copy URL to Clipboard".to_string();
        }
    }

    /// Updates random/shuffle button state from play queue playback order.
    pub fn update_menu_item_random(&mut self, playback_order: PlaybackOrder) {
        self.random_button.state = if playback_order == PlaybackOrder::Random {
            ControlState::On
        } else {
            ControlState::Off
        };
    }

    /// Sets metadata text fields (replacing `None` with empty strings) and cover image.
    pub fn set_metadata(
        &mut self,
        title: Option<&str>,
        artist: Option<&str>,
        album: Option<&str>,
        cover: ImageSource,
    ) {
        self.title_field = title.unwrap_or("").to_string();
        self.artist_field = artist.unwrap_or("").to_string();
        self.album_field = album.unwrap_or("").to_string();
        self.cover_image = cover;
    }

    /// Sets play/pause button state from stopped flag (`setStoppedStatus:`).
    pub fn set_stopped_status(&mut self, stopped: bool) {
        self.play_pause_button.state = if stopped {
            ControlState::Off
        } else {
            ControlState::On
        };
    }

    /// Enables or disables the progress, separator, and total time labels.
    pub fn set_progress_time_enabled(&mut self, enabled: bool) {
        self.progress_enabled = enabled;
        self.separator_enabled = enabled;
        self.total_enabled = enabled;
    }

    /// Action: Select currently playing local file in Finder, or copy stream URL.
    pub fn copy_or_open_current_playback_item(&mut self) {
        let Some(url) = self.current_playback_url.clone() else {
            return;
        };

        if let Some(parsed) = parse_uri(&url) {
            if parsed.scheme == "file" {
                self.pending_commands
                    .push(StatusBarCommand::RevealInFinder { path: parsed.path });
                return;
            }
        }

        self.pending_commands
            .push(StatusBarCommand::CopyToClipboard { text: url });
    }

    /// Action: Show VLC main window (`statusBarIconShowMainWindow:`).
    pub fn show_main_window(&mut self) {
        self.pending_commands
            .push(StatusBarCommand::ActivateAppAndShowMainWindow);
    }

    /// Action: Toggle Play / Pause (`statusBarIconTogglePlayPause:`).
    ///
    /// Mirrors upstream branch semantics where `!= VLC_PLAYER_STATE_PAUSED`
    /// invokes `pause` and `== VLC_PLAYER_STATE_PAUSED` invokes `resume`.
    pub fn toggle_play_pause(&mut self, player_state: PlayerState) {
        if player_state != PlayerState::Paused {
            self.pending_commands.push(StatusBarCommand::PlayerPause);
        } else {
            self.pending_commands.push(StatusBarCommand::PlayerResume);
        }
    }

    /// Action: Go to next track (`statusBarIconNext:`).
    pub fn next(&mut self) {
        self.pending_commands.push(StatusBarCommand::PlayNextItem);
    }

    /// Action: Go to previous track (`statusBarIconPrevious:`).
    pub fn previous(&mut self) {
        self.pending_commands
            .push(StatusBarCommand::PlayPreviousItem);
    }

    /// Action: Toggle random playback / shuffle (`statusBarIconToggleRandom:`).
    pub fn toggle_random(&mut self, current_order: PlaybackOrder) -> PlaybackOrder {
        let new_order = if current_order == PlaybackOrder::Random {
            PlaybackOrder::Normal
        } else {
            PlaybackOrder::Random
        };
        self.pending_commands
            .push(StatusBarCommand::SetPlaybackOrder(new_order));
        new_order
    }

    /// Action: Toggle between elapsed and remaining time (`toggelProgressTime:` in upstream).
    pub fn toggle_progress_time(&mut self) -> bool {
        self.show_time_elapsed = !self.show_time_elapsed;
        self.show_time_elapsed
    }

    /// Action: Quit VLC (`quitAction:`).
    pub fn quit(&mut self) {
        self.pending_commands.push(StatusBarCommand::QuitVlc {
            intf_id: self.intf_id,
        });
    }

    /// Action: Show mini detached audio player (`statusBarIconShowMiniAudioPlayer:`).
    pub fn show_mini_audio_player(&mut self) {
        self.pending_commands
            .push(StatusBarCommand::ShowMiniAudioPlayer);
    }

    /// Drains all queued commands emitted by the controller.
    pub fn take_commands(&mut self) -> Vec<StatusBarCommand> {
        std::mem::take(&mut self.pending_commands)
    }
}

impl Drop for VlcStatusBarIcon {
    fn drop(&mut self) {
        if !self.is_deallocated {
            self.dealloc_cleanup();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_awake_and_visibility_kvo_sync() {
        let mut icon = VlcStatusBarIcon::new(42);
        assert_eq!(
            icon.take_commands(),
            vec![StatusBarCommand::LoadNib {
                name: STATUS_BAR_ICON_NIB_NAME.to_string(),
            }]
        );

        icon.awake_from_nib(true, true);
        assert!(icon.status_item.created);
        assert!(icon.status_item.visible);
        assert!(icon.status_item.observing_is_visible);
        assert_eq!(icon.title_field, DEFAULT_TITLE);
        assert_eq!(icon.artist_field, DEFAULT_ARTIST);
        assert_eq!(icon.album_field, "");
        assert_eq!(icon.show_main_window_item.title, "Show Main Window");
        assert_eq!(icon.registered_notifications.len(), 6);
        assert_eq!(
            icon.play_pause_button.accessibility_label,
            "Toggle Play/Pause"
        );

        // Toggle visibility via KVO and config change
        icon.observe_value_for_key_path(KVO_KEYPATH_IS_VISIBLE, false)
            .expect("isVisible keypath should succeed");
        assert!(!icon.status_item.visible);
        let cmds = icon.take_commands();
        assert!(cmds.contains(&StatusBarCommand::ConfigPutInt {
            key: CONFIG_KEY_MACOSX_STATUSICON.to_string(),
            value: 0,
        }));

        icon.configuration_changed(false);
        assert!(!icon.status_item.visible);
        icon.configuration_changed(true);
        assert!(icon.status_item.visible);
    }

    #[test]
    fn time_and_position_formatting_cases() {
        let mut icon = VlcStatusBarIcon::new(1);
        icon.awake_from_nib(false, false);

        // Nothing playing
        icon.update_time_and_position(&PlayerSnapshot::default());
        assert_eq!(icon.progress_field, "--:--");
        assert_eq!(icon.total_field, "--:--");

        // Infinite duration stream
        let live_snapshot = PlayerSnapshot {
            player_state: PlayerState::Playing,
            time: vlc_tick_from_sec(125),
            current_media: Some(InputItemSnapshot {
                id: 10,
                duration: 0,
                ..InputItemSnapshot::default()
            }),
            ..PlayerSnapshot::default()
        };
        icon.update_time_and_position(&live_snapshot);
        assert_eq!(icon.progress_field, "02:05");
        assert_eq!(icon.total_field, INFINITY_SYMBOL);

        // Bounded media: elapsed vs remaining (> 1 hour)
        let bounded = PlayerSnapshot {
            player_state: PlayerState::Playing,
            time: vlc_tick_from_sec(65),
            current_media: Some(InputItemSnapshot {
                id: 11,
                duration: vlc_tick_from_sec(3665),
                ..InputItemSnapshot::default()
            }),
            ..PlayerSnapshot::default()
        };
        icon.update_time_and_position(&bounded);
        assert_eq!(icon.progress_field, "01:05");
        assert_eq!(icon.total_field, "1:01:05");

        assert!(!icon.toggle_progress_time());
        icon.update_time_and_position(&bounded);
        assert_eq!(icon.progress_field, "-1:00:00");
        assert_eq!(icon.total_field, "1:01:05");
    }

    #[test]
    fn metadata_icy_fallback_and_stale_thumbnail_guard() {
        let mut icon = VlcStatusBarIcon::new(7);
        icon.awake_from_nib(true, true);
        let _ = icon.take_commands();

        let stream_item = InputItemSnapshot {
            id: 99,
            duration: 0,
            decoded_mrl: Some("https://stream.example.org/radio.mp3".to_string()),
            title: Some("Radio Stream".to_string()),
            now_playing: Some("Artist - Track Name".to_string()),
            artist: None,
            album: None,
        };
        icon.input_item_changed(Some(&stream_item));

        assert_eq!(icon.title_field, "Radio Stream");
        assert_eq!(icon.artist_field, "Artist - Track Name");
        assert_eq!(icon.album_field, "");
        assert_eq!(icon.cover_image, ImageSource::NoArt);
        assert_eq!(
            icon.take_commands(),
            vec![StatusBarCommand::RequestThumbnail {
                item_id: 99,
                decoded_mrl: Some("https://stream.example.org/radio.mp3".to_string()),
            }]
        );

        // Stale thumbnail completion for a different item is ignored
        let applied_stale = icon.apply_thumbnail_completion(
            88,
            Some(99),
            Some(ImageSource::Thumbnail("stale.png".to_string())),
        );
        assert!(!applied_stale);
        assert_eq!(icon.cover_image, ImageSource::NoArt);

        // Matching item thumbnail updates cover image
        let applied_fresh = icon.apply_thumbnail_completion(
            99,
            Some(99),
            Some(ImageSource::Thumbnail("cover99.png".to_string())),
        );
        assert!(applied_fresh);
        assert_eq!(
            icon.cover_image,
            ImageSource::Thumbnail("cover99.png".to_string())
        );
    }

    #[test]
    fn player_state_transitions_and_controls() {
        let mut icon = VlcStatusBarIcon::new(3);
        icon.awake_from_nib(true, true);

        let media = InputItemSnapshot {
            id: 5,
            duration: vlc_tick_from_sec(180),
            decoded_mrl: Some("file:///Users/alice/Music/Track%201.flac".to_string()),
            ..InputItemSnapshot::default()
        };

        icon.player_state_changed(&PlayerSnapshot {
            player_state: PlayerState::Playing,
            current_media: Some(media.clone()),
            ..PlayerSnapshot::default()
        });
        assert_eq!(icon.play_pause_button.state, ControlState::On);
        assert!(icon.progress_enabled && icon.separator_enabled && icon.total_enabled);
        assert!(icon.path_action_item.enabled);
        assert_eq!(
            icon.current_playback_url.as_deref(),
            Some("file:///Users/alice/Music/Track%201.flac")
        );

        icon.player_state_changed(&PlayerSnapshot {
            player_state: PlayerState::Paused,
            current_media: Some(media),
            ..PlayerSnapshot::default()
        });
        assert_eq!(icon.play_pause_button.state, ControlState::Off);
        assert!(icon.progress_enabled);
        assert!(icon.path_action_item.enabled);

        icon.player_state_changed(&PlayerSnapshot {
            player_state: PlayerState::Stopped,
            current_media: None,
            ..PlayerSnapshot::default()
        });
        assert_eq!(icon.play_pause_button.state, ControlState::Off);
        assert!(!icon.progress_enabled && !icon.separator_enabled && !icon.total_enabled);
        assert!(!icon.path_action_item.enabled);
        assert!(icon.current_playback_url.is_none());
    }

    #[test]
    fn dynamic_menu_url_dispatch_and_actions() {
        let mut icon = VlcStatusBarIcon::new(55);
        icon.awake_from_nib(true, true);
        let _ = icon.take_commands();

        // Nothing playing hides path action item and does nothing on click
        icon.menu_needs_update(PlaybackOrder::Random);
        assert_eq!(icon.random_button.state, ControlState::On);
        assert!(icon.path_action_item.hidden);
        icon.copy_or_open_current_playback_item();
        assert!(icon.take_commands().is_empty());

        // Local file URL -> Reveal in Finder with percent-decoded path
        icon.current_playback_url = Some("file:///Users/bob/My%20Video.mkv".to_string());
        icon.menu_needs_update(PlaybackOrder::Normal);
        assert_eq!(icon.random_button.state, ControlState::Off);
        assert!(!icon.path_action_item.hidden);
        assert_eq!(icon.path_action_item.title, "Reveal in Finder");
        icon.copy_or_open_current_playback_item();
        assert_eq!(
            icon.take_commands(),
            vec![StatusBarCommand::RevealInFinder {
                path: "/Users/bob/My Video.mkv".to_string(),
            }]
        );

        // Network stream URL -> Copy URL to Clipboard
        icon.current_playback_url = Some("rtsp://cam.local/live".to_string());
        icon.menu_needs_update(PlaybackOrder::Normal);
        assert_eq!(icon.path_action_item.title, "Copy URL to Clipboard");
        icon.copy_or_open_current_playback_item();
        assert_eq!(
            icon.take_commands(),
            vec![StatusBarCommand::CopyToClipboard {
                text: "rtsp://cam.local/live".to_string(),
            }]
        );

        // Playback and window actions
        icon.toggle_play_pause(PlayerState::Playing);
        icon.toggle_play_pause(PlayerState::Paused);
        icon.next();
        icon.previous();
        assert_eq!(
            icon.toggle_random(PlaybackOrder::Normal),
            PlaybackOrder::Random
        );
        icon.show_main_window();
        icon.show_mini_audio_player();
        icon.quit();

        assert_eq!(
            icon.take_commands(),
            vec![
                StatusBarCommand::PlayerPause,
                StatusBarCommand::PlayerResume,
                StatusBarCommand::PlayNextItem,
                StatusBarCommand::PlayPreviousItem,
                StatusBarCommand::SetPlaybackOrder(PlaybackOrder::Random),
                StatusBarCommand::ActivateAppAndShowMainWindow,
                StatusBarCommand::ShowMiniAudioPlayer,
                StatusBarCommand::QuitVlc { intf_id: 55 },
            ]
        );
    }
}
