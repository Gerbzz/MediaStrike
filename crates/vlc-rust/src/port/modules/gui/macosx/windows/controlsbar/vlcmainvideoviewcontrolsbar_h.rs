//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/windows/controlsbar/VLCMainVideoViewControlsBar.h`.
//!
//! Upstream source: `modules/gui/macosx/windows/controlsbar/VLCMainVideoViewControlsBar.h`
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::BTreeMap;
use std::fmt;

use crate::prelude::*;

/// Safe Rust representation of an AppKit `NSControlStateValue` for toggleable buttons.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlStateValue {
    #[default]
    Off,
    On,
    Mixed,
}

/// Safe Rust representation of an AppKit `NSButton` outlet declared in
/// `VLCMainVideoViewControlsBar.h` and `VLCControlsBarCommon.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct ControlsBarButton {
    pub identifier: String,
    pub title: String,
    pub tool_tip: String,
    pub accessibility_label: String,
    pub enabled: bool,
    pub hidden: bool,
    pub has_window: bool,
    pub highlighted: bool,
    pub state: ControlStateValue,
}

impl ControlsBarButton {
    /// Creates a new visible, enabled button attached to a host window by default.
    pub fn new(identifier: impl Into<String>, tool_tip: impl Into<String>) -> Self {
        let tip = tool_tip.into();
        Self {
            identifier: identifier.into(),
            title: String::new(),
            accessibility_label: tip.clone(),
            tool_tip: tip,
            enabled: true,
            hidden: false,
            has_window: true,
            highlighted: false,
            state: ControlStateValue::Off,
        }
    }

    /// Sets both `tool_tip` and `accessibility_label`, matching macOS controls bar setup.
    pub fn set_tool_tip(&mut self, tool_tip: impl Into<String>) {
        let tip = tool_tip.into();
        self.tool_tip = tip.clone();
        self.accessibility_label = tip;
    }

    /// Returns whether the button is effectively hidden for layout/overflow checks.
    pub fn is_hidden_for_overflow(&self) -> bool {
        self.hidden || !self.has_window
    }
}

/// Popover menu/settings panels triggered by `VLCMainVideoViewControlsBar` actions.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaybackSettingsKind {
    PlaybackRate,
    Bookmarks,
    SubtitlesMenu,
    AudioMenu,
    TitlesAndChapters,
    VideoMenu,
}

impl fmt::Display for PlaybackSettingsKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PlaybackRate => write!(f, "Playback Speed"),
            Self::Bookmarks => write!(f, "Bookmarks"),
            Self::SubtitlesMenu => write!(f, "Subtitles"),
            Self::AudioMenu => write!(f, "Audio"),
            Self::TitlesAndChapters => write!(f, "Titles and Chapters"),
            Self::VideoMenu => write!(f, "Video"),
        }
    }
}

/// Current active popover state for `playbackSettingsShown`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum ControlsPopoverState {
    #[default]
    Closed,
    PlaybackSettings {
        kind: PlaybackSettingsKind,
        anchor_button_id: String,
    },
    OverflowRoot,
    OverflowDetail {
        kind: PlaybackSettingsKind,
        title: String,
    },
}

/// Sender origin passed into `IBAction` handlers on `VLCMainVideoViewControlsBar`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlsActionSender {
    #[default]
    ToolbarButton,
    OverflowPopoverItem,
    Programmatic,
}

/// Safe Rust representation of inherited `VLCControlsBarCommon` state from
/// `VLCControlsBarCommon.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct ControlsBarCommonState {
    pub play_button: ControlsBarButton,
    pub backward_button: ControlsBarButton,
    pub forward_button: ControlsBarButton,
    pub jump_backward_button: ControlsBarButton,
    pub jump_forward_button: ControlsBarButton,
    pub mute_volume_button: ControlsBarButton,
    pub fullscreen_button: ControlsBarButton,
    pub pip_button: ControlsBarButton,
    pub native_fullscreen_mode: bool,
    pub volume: f32,
    pub playback_position_ms: VlcTick,
}

impl Default for ControlsBarCommonState {
    fn default() -> Self {
        Self {
            play_button: ControlsBarButton::new("play", "Play"),
            backward_button: ControlsBarButton::new("backward", "Previous"),
            forward_button: ControlsBarButton::new("forward", "Next"),
            jump_backward_button: ControlsBarButton::new("jumpBackward", "Jump Backward"),
            jump_forward_button: ControlsBarButton::new("jumpForward", "Jump Forward"),
            mute_volume_button: ControlsBarButton::new("muteVolume", "Mute"),
            fullscreen_button: ControlsBarButton::new("fullscreen", "Fullscreen"),
            pip_button: ControlsBarButton::new("pip", "Picture in Picture"),
            native_fullscreen_mode: false,
            volume: 1.0,
            playback_position_ms: VLC_TICK_INVALID,
        }
    }
}

/// Recorded `IBAction` invocation for deterministic inspection and controller integration.
#[derive(Debug, Clone, PartialEq)]
pub struct DispatchedControlsAction {
    pub selector: &'static str,
    pub sender: ControlsActionSender,
    pub payload: VlcValue,
}

/// Pure-Rust port of `@interface VLCMainVideoViewControlsBar : VLCControlsBarCommon`
/// declared in `modules/gui/macosx/windows/controlsbar/VLCMainVideoViewControlsBar.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCMainVideoViewControlsBar {
    /// Inherited `VLCControlsBarCommon` state.
    pub common: ControlsBarCommonState,

    // IBOutlet properties declared in VLCMainVideoViewControlsBar.h
    pub bookmarks_button: ControlsBarButton,
    pub subtitles_button: ControlsBarButton,
    pub audio_button: ControlsBarButton,
    pub titles_and_chapters_button: ControlsBarButton,
    pub video_button: ControlsBarButton,
    pub lyrics_button: ControlsBarButton,
    pub float_on_top_button: ControlsBarButton,
    pub playback_rate_button: ControlsBarButton,
    pub overflow_button: Option<ControlsBarButton>,

    // Backing controller/popover state
    popover_state: ControlsPopoverState,
    float_on_top: bool,
    show_lyrics: bool,
    fullscreen: bool,
    playback_rate: f32,
    vout_variables: BTreeMap<String, VlcValue>,
    dispatched_actions: Vec<DispatchedControlsAction>,
}

impl Default for VLCMainVideoViewControlsBar {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCMainVideoViewControlsBar {
    /// Constructs a new `VLCMainVideoViewControlsBar` with default outlet metadata
    /// matching `awakeFromNib` initialization.
    pub fn new() -> Self {
        let mut playback_rate_button = ControlsBarButton::new("playbackRate", "Playback Speed");
        playback_rate_button.title = "1.00x".to_string();

        let mut vout_variables = BTreeMap::new();
        vout_variables.insert("video-on-top".to_string(), VlcValue::Bool(false));

        Self {
            common: ControlsBarCommonState::default(),
            bookmarks_button: ControlsBarButton::new("bookmarks", "Bookmarks"),
            subtitles_button: ControlsBarButton::new("subtitles", "Subtitles"),
            audio_button: ControlsBarButton::new("audio", "Audio"),
            titles_and_chapters_button: ControlsBarButton::new(
                "titlesAndChapters",
                "Titles and Chapters",
            ),
            video_button: ControlsBarButton::new("video", "Video"),
            lyrics_button: ControlsBarButton::new("lyrics", "Lyrics"),
            float_on_top_button: ControlsBarButton::new("floatOnTop", "Float on Top"),
            playback_rate_button,
            overflow_button: None,
            popover_state: ControlsPopoverState::Closed,
            float_on_top: false,
            show_lyrics: false,
            fullscreen: false,
            playback_rate: 1.0,
            vout_variables,
            dispatched_actions: Vec::new(),
        }
    }

    /// Attaches an optional `overflowButton` outlet (nullable in upstream `.h`).
    pub fn set_overflow_button(&mut self, button: Option<ControlsBarButton>) {
        self.overflow_button = button;
    }

    /// Port of `@property (readonly) BOOL playbackSettingsShown;`.
    ///
    /// Returns `true` when either a playback settings popover or the overflow popover is shown.
    pub fn playback_settings_shown(&self) -> bool {
        !matches!(self.popover_state, ControlsPopoverState::Closed)
    }

    /// Returns the active popover state.
    pub fn popover_state(&self) -> &ControlsPopoverState {
        &self.popover_state
    }

    /// Closes any open playback settings or overflow popover and clears button highlights.
    pub fn close_popovers(&mut self) {
        self.popover_state = ControlsPopoverState::Closed;
        self.clear_all_highlights();
    }

    /// Returns whether float-on-top (`"video-on-top"`) is currently enabled.
    pub fn is_float_on_top(&self) -> bool {
        self.float_on_top
    }

    /// Returns whether lyrics display (`showLyrics`) is currently enabled.
    pub fn is_showing_lyrics(&self) -> bool {
        self.show_lyrics
    }

    /// Returns the current playback rate displayed on `playbackRateButton`.
    pub fn playback_rate(&self) -> f32 {
        self.playback_rate
    }

    /// Returns the recorded `IBAction` dispatches in chronological order.
    pub fn dispatched_actions(&self) -> &[DispatchedControlsAction] {
        &self.dispatched_actions
    }

    /// Port of `- (IBAction)openPlaybackRate:(id)sender;`.
    pub fn open_playback_rate(&mut self, sender: ControlsActionSender) -> VlcResult<()> {
        self.record_action("openPlaybackRate:", sender, VlcValue::Float(self.playback_rate));
        if self.try_show_overflow_settings(
            sender,
            PlaybackSettingsKind::PlaybackRate,
            "Playback Speed",
        ) {
            return Ok(());
        }
        let anchor = self.playback_rate_button.clone();
        self.toggle_playback_settings_for_button(&anchor, PlaybackSettingsKind::PlaybackRate)
    }

    /// Port of `- (IBAction)openBookmarks:(id)sender;`.
    pub fn open_bookmarks(&mut self, sender: ControlsActionSender) -> VlcResult<()> {
        self.record_action(
            "openBookmarks:",
            sender,
            VlcValue::Bool(self.bookmarks_button.enabled),
        );
        if self.try_show_overflow_settings(sender, PlaybackSettingsKind::Bookmarks, "Bookmarks") {
            return Ok(());
        }
        let anchor = if self.bookmarks_button.has_window {
            self.bookmarks_button.clone()
        } else if let Some(overflow) = &self.overflow_button {
            overflow.clone()
        } else {
            self.bookmarks_button.clone()
        };
        self.toggle_playback_settings_for_button(&anchor, PlaybackSettingsKind::Bookmarks)
    }

    /// Port of `- (IBAction)openSubtitlesMenu:(id)sender;`.
    pub fn open_subtitles_menu(&mut self, sender: ControlsActionSender) -> VlcResult<()> {
        self.record_action("openSubtitlesMenu:", sender, VlcValue::Void);
        if self.try_show_overflow_settings(
            sender,
            PlaybackSettingsKind::SubtitlesMenu,
            "Subtitles",
        ) {
            return Ok(());
        }
        let anchor = self.subtitles_button.clone();
        self.toggle_playback_settings_for_button(&anchor, PlaybackSettingsKind::SubtitlesMenu)
    }

    /// Port of `- (IBAction)openAudioMenu:(id)sender;`.
    pub fn open_audio_menu(&mut self, sender: ControlsActionSender) -> VlcResult<()> {
        self.record_action("openAudioMenu:", sender, VlcValue::Void);
        if self.try_show_overflow_settings(sender, PlaybackSettingsKind::AudioMenu, "Audio") {
            return Ok(());
        }
        let anchor = self.audio_button.clone();
        self.toggle_playback_settings_for_button(&anchor, PlaybackSettingsKind::AudioMenu)
    }

    /// Port of `- (IBAction)openTitlesAndChapters:(id)sender;`.
    pub fn open_titles_and_chapters(&mut self, sender: ControlsActionSender) -> VlcResult<()> {
        let title = self.titles_and_chapters_button.tool_tip.clone();
        self.record_action(
            "openTitlesAndChapters:",
            sender,
            VlcValue::String(title.clone()),
        );
        if self.try_show_overflow_settings(
            sender,
            PlaybackSettingsKind::TitlesAndChapters,
            &title,
        ) {
            return Ok(());
        }
        let anchor = self.titles_and_chapters_button.clone();
        self.toggle_playback_settings_for_button(&anchor, PlaybackSettingsKind::TitlesAndChapters)
    }

    /// Port of `- (IBAction)openVideoMenu:(id)sender;`.
    pub fn open_video_menu(&mut self, sender: ControlsActionSender) -> VlcResult<()> {
        self.record_action("openVideoMenu:", sender, VlcValue::Void);
        if self.try_show_overflow_settings(sender, PlaybackSettingsKind::VideoMenu, "Video") {
            return Ok(());
        }
        let anchor = if self.video_button.has_window {
            self.video_button.clone()
        } else if let Some(overflow) = &self.overflow_button {
            overflow.clone()
        } else {
            self.video_button.clone()
        };
        self.toggle_playback_settings_for_button(&anchor, PlaybackSettingsKind::VideoMenu)
    }

    /// Port of `- (IBAction)showOverflowPopover:(id)sender;`.
    pub fn show_overflow_popover(&mut self, sender: ControlsActionSender) -> VlcResult<()> {
        self.record_action("showOverflowPopover:", sender, VlcValue::Void);
        let Some(overflow) = self.overflow_button.as_ref() else {
            return Err(VlcError::NoObj);
        };
        if !overflow.has_window {
            return Err(VlcError::InvalidArg(
                "overflowButton is not attached to a window".to_string(),
            ));
        }

        let overflow_open = matches!(
            self.popover_state,
            ControlsPopoverState::OverflowRoot | ControlsPopoverState::OverflowDetail { .. }
        );
        if overflow_open {
            self.close_popovers();
            return Ok(());
        }

        self.clear_all_highlights();
        if let Some(btn) = self.overflow_button.as_mut() {
            btn.highlighted = true;
        }
        self.popover_state = ControlsPopoverState::OverflowRoot;
        Ok(())
    }

    /// Port of `- (IBAction)toggleFloatOnTop:(id)sender;`.
    pub fn toggle_float_on_top(&mut self, sender: ControlsActionSender) -> VlcResult<()> {
        self.float_on_top = !self.float_on_top;
        self.vout_variables.insert(
            "video-on-top".to_string(),
            VlcValue::Bool(self.float_on_top),
        );
        self.float_on_top_button.state = if self.float_on_top {
            ControlStateValue::On
        } else {
            ControlStateValue::Off
        };
        self.record_action(
            "toggleFloatOnTop:",
            sender,
            VlcValue::Bool(self.float_on_top),
        );
        Ok(())
    }

    /// Port of `- (IBAction)toggleLyrics:(id)sender;`.
    pub fn toggle_lyrics(&mut self, sender: ControlsActionSender) -> VlcResult<()> {
        self.show_lyrics = !self.show_lyrics;
        self.lyrics_button.state = if self.show_lyrics {
            ControlStateValue::On
        } else {
            ControlStateValue::Off
        };
        self.record_action("toggleLyrics:", sender, VlcValue::Bool(self.show_lyrics));
        Ok(())
    }

    /// Updates `titlesAndChaptersButton` visibility and tooltip from title/chapter counts.
    pub fn update_titles_and_chapters_button(
        &mut self,
        number_of_titles: usize,
        number_of_chapters: usize,
    ) {
        let has_titles = number_of_titles > 1;
        let has_chapters = number_of_chapters > 0;
        self.titles_and_chapters_button.hidden = !has_titles && !has_chapters;
        let tip = if has_titles && has_chapters {
            "Titles and Chapters"
        } else if has_titles {
            "Titles"
        } else {
            "Chapters"
        };
        self.titles_and_chapters_button.set_tool_tip(tip);
    }

    /// Updates `subtitlesButton` and `lyricsButton` for audio-only playback state.
    pub fn update_audio_only_buttons(
        &mut self,
        audio_only: bool,
        lyrics_available: bool,
        show_lyrics: bool,
    ) {
        let lyrics_active = audio_only && lyrics_available;
        let showing = lyrics_active && show_lyrics;
        self.show_lyrics = showing;
        self.subtitles_button.hidden = audio_only;
        self.lyrics_button.hidden = !audio_only;
        self.lyrics_button.enabled = lyrics_active;
        self.lyrics_button.state = if showing {
            ControlStateValue::On
        } else {
            ControlStateValue::Off
        };
    }

    /// Updates `floatOnTopButton` enabled/active state based on vout and fullscreen mode.
    pub fn update_float_on_top_button(&mut self, float_on_top: bool, fullscreen: bool) {
        self.float_on_top = float_on_top;
        self.fullscreen = fullscreen;
        self.vout_variables
            .insert("video-on-top".to_string(), VlcValue::Bool(float_on_top));
        self.float_on_top_button.enabled = !fullscreen;
        self.float_on_top_button.state = if float_on_top && !fullscreen {
            ControlStateValue::On
        } else {
            ControlStateValue::Off
        };
    }

    /// Updates `playbackRateButton` title and enabled flag.
    pub fn update_playback_rate_button(&mut self, rate: f32, rate_changeable: bool) {
        let clamped = if rate.is_finite() && rate > 0.0 {
            rate
        } else {
            1.0
        };
        self.playback_rate = clamped;
        self.playback_rate_button.title = format!("{clamped:.2}x");
        self.playback_rate_button.enabled = rate_changeable;
    }

    /// Updates button visibility/availability when the current media item changes.
    pub fn update_available_buttons(
        &mut self,
        audio_only: bool,
        media_library_enabled: bool,
        lyrics_available: bool,
        show_lyrics: bool,
    ) {
        if matches!(
            self.popover_state,
            ControlsPopoverState::OverflowRoot | ControlsPopoverState::OverflowDetail { .. }
        ) {
            self.close_popovers();
        }
        self.video_button.hidden = audio_only;
        self.bookmarks_button.enabled = media_library_enabled;
        self.update_audio_only_buttons(audio_only, lyrics_available, show_lyrics);
    }

    fn try_show_overflow_settings(
        &mut self,
        sender: ControlsActionSender,
        kind: PlaybackSettingsKind,
        title: &str,
    ) -> bool {
        let overflow_ready = self
            .overflow_button
            .as_ref()
            .is_some_and(|btn| btn.has_window);
        let overflow_open = matches!(
            self.popover_state,
            ControlsPopoverState::OverflowRoot | ControlsPopoverState::OverflowDetail { .. }
        );
        if sender == ControlsActionSender::OverflowPopoverItem && overflow_ready && overflow_open {
            self.popover_state = ControlsPopoverState::OverflowDetail {
                kind,
                title: title.to_string(),
            };
            return true;
        }
        false
    }

    fn toggle_playback_settings_for_button(
        &mut self,
        button: &ControlsBarButton,
        kind: PlaybackSettingsKind,
    ) -> VlcResult<()> {
        if !button.has_window {
            return Err(VlcError::InvalidArg(format!(
                "button '{}' is not attached to a window",
                button.identifier
            )));
        }

        let same_settings = matches!(
            self.popover_state,
            ControlsPopoverState::PlaybackSettings { kind: active, .. } if active == kind
        );
        if same_settings {
            self.close_popovers();
            return Ok(());
        }

        self.clear_all_highlights();
        self.set_button_highlighted(&button.identifier, true);
        self.popover_state = ControlsPopoverState::PlaybackSettings {
            kind,
            anchor_button_id: button.identifier.clone(),
        };
        Ok(())
    }

    fn set_button_highlighted(&mut self, identifier: &str, highlighted: bool) {
        for btn in [
            &mut self.bookmarks_button,
            &mut self.subtitles_button,
            &mut self.audio_button,
            &mut self.titles_and_chapters_button,
            &mut self.video_button,
            &mut self.lyrics_button,
            &mut self.float_on_top_button,
            &mut self.playback_rate_button,
        ] {
            if btn.identifier == identifier {
                btn.highlighted = highlighted;
            }
        }
        if let Some(overflow) = self.overflow_button.as_mut() {
            if overflow.identifier == identifier {
                overflow.highlighted = highlighted;
            }
        }
    }

    fn clear_all_highlights(&mut self) {
        for btn in [
            &mut self.bookmarks_button,
            &mut self.subtitles_button,
            &mut self.audio_button,
            &mut self.titles_and_chapters_button,
            &mut self.video_button,
            &mut self.lyrics_button,
            &mut self.float_on_top_button,
            &mut self.playback_rate_button,
        ] {
            btn.highlighted = false;
        }
        if let Some(overflow) = self.overflow_button.as_mut() {
            overflow.highlighted = false;
        }
    }

    fn record_action(
        &mut self,
        selector: &'static str,
        sender: ControlsActionSender,
        payload: VlcValue,
    ) {
        self.dispatched_actions.push(DispatchedControlsAction {
            selector,
            sender,
            payload,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_outlets_and_playback_settings_shown_state() {
        let bar = VLCMainVideoViewControlsBar::new();
        assert!(!bar.playback_settings_shown());
        assert!(bar.overflow_button.is_none());
        assert_eq!(bar.bookmarks_button.tool_tip, "Bookmarks");
        assert_eq!(bar.subtitles_button.tool_tip, "Subtitles");
        assert_eq!(bar.audio_button.tool_tip, "Audio");
        assert_eq!(bar.video_button.tool_tip, "Video");
        assert_eq!(bar.lyrics_button.tool_tip, "Lyrics");
        assert_eq!(bar.float_on_top_button.tool_tip, "Float on Top");
        assert_eq!(bar.playback_rate_button.tool_tip, "Playback Speed");
        assert_eq!(bar.playback_rate_button.title, "1.00x");
    }

    #[test]
    fn popover_toggling_and_overflow_detail_navigation() {
        let mut bar = VLCMainVideoViewControlsBar::new();
        bar.set_overflow_button(Some(ControlsBarButton::new("overflow", "More Controls")));

        bar.open_audio_menu(ControlsActionSender::ToolbarButton)
            .expect("audio menu opens");
        assert!(bar.playback_settings_shown());
        assert!(bar.audio_button.highlighted);

        // Clicking same action again closes the popover.
        bar.open_audio_menu(ControlsActionSender::ToolbarButton)
            .expect("audio menu toggles closed");
        assert!(!bar.playback_settings_shown());
        assert!(!bar.audio_button.highlighted);

        // Open overflow popover and drill into video settings from overflow.
        bar.show_overflow_popover(ControlsActionSender::ToolbarButton)
            .expect("overflow popover opens");
        assert_eq!(bar.popover_state(), &ControlsPopoverState::OverflowRoot);

        bar.open_video_menu(ControlsActionSender::OverflowPopoverItem)
            .expect("overflow navigates to video page");
        assert_eq!(
            bar.popover_state(),
            &ControlsPopoverState::OverflowDetail {
                kind: PlaybackSettingsKind::VideoMenu,
                title: "Video".to_string(),
            }
        );

        // Closing overflow hides playbackSettingsShown.
        bar.show_overflow_popover(ControlsActionSender::ToolbarButton)
            .expect("overflow closes");
        assert!(!bar.playback_settings_shown());
    }

    #[test]
    fn float_on_top_lyrics_and_titles_chapters_updates() {
        let mut bar = VLCMainVideoViewControlsBar::new();

        bar.toggle_float_on_top(ControlsActionSender::ToolbarButton)
            .expect("toggle float on top");
        assert!(bar.is_float_on_top());
        assert_eq!(bar.float_on_top_button.state, ControlStateValue::On);

        bar.update_float_on_top_button(true, true);
        assert!(!bar.float_on_top_button.enabled);
        assert_eq!(bar.float_on_top_button.state, ControlStateValue::Off);

        bar.update_audio_only_buttons(true, true, false);
        assert!(bar.subtitles_button.hidden);
        assert!(!bar.lyrics_button.hidden);
        assert!(bar.lyrics_button.enabled);

        bar.toggle_lyrics(ControlsActionSender::ToolbarButton)
            .expect("toggle lyrics");
        assert!(bar.is_showing_lyrics());
        assert_eq!(bar.lyrics_button.state, ControlStateValue::On);

        bar.update_titles_and_chapters_button(1, 0);
        assert!(bar.titles_and_chapters_button.hidden);
        bar.update_titles_and_chapters_button(2, 5);
        assert!(!bar.titles_and_chapters_button.hidden);
        assert_eq!(
            bar.titles_and_chapters_button.tool_tip,
            "Titles and Chapters"
        );
        bar.update_titles_and_chapters_button(1, 4);
        assert_eq!(bar.titles_and_chapters_button.tool_tip, "Chapters");
    }

    #[test]
    fn overflow_popover_requires_attached_overflow_button() {
        let mut bar = VLCMainVideoViewControlsBar::new();
        let err = bar
            .show_overflow_popover(ControlsActionSender::ToolbarButton)
            .unwrap_err();
        assert_eq!(err, VlcError::NoObj);

        let mut detached = ControlsBarButton::new("overflow", "More Controls");
        detached.has_window = false;
        bar.set_overflow_button(Some(detached));
        let err = bar
            .show_overflow_popover(ControlsActionSender::ToolbarButton)
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
