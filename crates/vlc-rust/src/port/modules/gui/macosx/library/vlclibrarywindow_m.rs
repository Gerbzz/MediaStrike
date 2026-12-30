//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryWindow.m`.
//!
//! Upstream source: `videolan/vlc` (`modules/gui/macosx/library/VLCLibraryWindow.m`,
//! `VLCLibraryWindow.h`), Copyright (C) 2019 VLC authors and VideoLAN,
//! licensed under GPL-2.0-or-later / LGPL-2.1-or-later.
//!
//! This module preserves the constants, segment/toolbar flag definitions,
//! navigation stack and overlay lifecycle, search debounce/completion logic,
//! player state reactions, artwork button visibility rules, embedded vs.
//! external video playback appearance state machine, loading overlay deferral,
//! and window/input event routing from `VLCLibraryWindow.m` in 100% safe,
//! self-contained Rust.

use std::collections::BTreeSet;

use crate::prelude::*;

/// Maximum number of title completion suggestions returned by the search field delegate.
/// Mirrors `VLCLibrarySearchMaxMatchingTitles`.
pub const VLC_LIBRARY_SEARCH_MAX_MATCHING_TITLES: usize = 5;

/// Minimal window width in points (`VLCLibraryWindowMinimalWidth`).
pub const VLC_LIBRARY_WINDOW_MINIMAL_WIDTH: f64 = 604.0;

/// Minimal window height in points (`VLCLibraryWindowMinimalHeight`).
pub const VLC_LIBRARY_WINDOW_MINIMAL_HEIGHT: f64 = 307.0;

/// Window user interface identifier (`VLCLibraryWindowIdentifier`).
pub const VLC_LIBRARY_WINDOW_IDENTIFIER: &str = "VLCLibraryWindow";

/// State restoration key for the selected library segment.
pub const VLC_LIBRARY_SELECTED_SEGMENT_RESTORATION_KEY: &str = "macosx-library-selected-segment";

/// Search debounce timer duration in seconds (`0.3`s in `filterLibrary:`).
pub const VLC_SEARCH_INPUT_TIMER_INTERVAL_SECS: f64 = 0.3;

/// Loading overlay fade-in duration in seconds (`0.5`s in `showLoadingOverlay`).
pub const VLC_LOADING_OVERLAY_SHOW_DURATION_SECS: f64 = 0.5;

/// Loading overlay fade-out duration in seconds (`1.0`s in `hideLoadingOverlay`).
pub const VLC_LOADING_OVERLAY_HIDE_DURATION_SECS: f64 = 1.0;

/// LibVLC variable name for toggling the fullscreen controller.
pub const VLC_INTF_TOGGLE_FSCONTROL_VAR: &str = "intf-toggle-fscontrol";

/// LibVLC variable name for showing the main controller.
pub const VLC_INTF_SHOW_VAR: &str = "intf-show";

/// LibVLC variable name controlling embedded video playback.
pub const VLC_EMBEDDED_VIDEO_VAR: &str = "embedded-video";

/// Notification posted when the fullscreen controller should be shown.
pub const VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER: &str =
    "VLCVideoWindowShouldShowFullscreenController";

/// Notification posted when the controller window should be shown.
pub const VLC_WINDOW_SHOULD_SHOW_CONTROLLER: &str = "VLCWindowShouldShowController";

/// Notification posted when the current media item changes.
pub const VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED: &str = "VLCPlayerCurrentMediaItemChanged";

/// Notification posted when the player state changes.
pub const VLC_PLAYER_STATE_CHANGED: &str = "VLCPlayerStateChanged";

/// Notification posted when track selection changes.
pub const VLC_PLAYER_TRACK_SELECTION_CHANGED: &str = "VLCPlayerTrackSelectionChanged";

/// Carbon virtual key code for the Space bar (`kVK_Space`).
pub const K_VK_SPACE: u16 = 0x31;

/// Well-known view identifiers managed inside `VLCLibraryWindow`.
pub const VIEW_HOME_LIBRARY: &str = "homeLibraryView";
pub const VIEW_EMPTY_LIBRARY: &str = "emptyLibraryView";
pub const VIEW_NO_RESULTS_LABEL: &str = "noResultsLabel";
pub const VIEW_LOADING_OVERLAY: &str = "loadingOverlayView";
pub const VIEW_VIDEO: &str = "videoView";
pub const VIEW_SNOW_EFFECT: &str = "snowEffectView";
pub const VIEW_ARTWORK_LIVE_VIDEO: &str = "acquiredVideoView";

/// Grid vs. list view mode segment (`VLCLibraryViewModeSegment`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(isize)]
pub enum VlcLibraryViewModeSegment {
    SmallestSentinel = -1,
    #[default]
    Grid = 0,
    List = 1,
    LargestSentinel = 2,
}

impl VlcLibraryViewModeSegment {
    /// Converts a raw integer segment index into a [`VlcLibraryViewModeSegment`].
    pub fn from_raw(value: isize) -> Self {
        match value {
            -1 => Self::SmallestSentinel,
            0 => Self::Grid,
            1 => Self::List,
            _ => Self::LargestSentinel,
        }
    }
}

/// Library sidebar segment identifiers (`VLCLibrarySegmentType` in `VLCLibrarySegment.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(isize)]
pub enum VlcLibrarySegmentType {
    LowSentinel = -1,
    #[default]
    Home = 0,
    Favorites = 1,
    Header = 2,
    Video = 3,
    ShowsVideoSub = 4,
    MoviesVideoSub = 5,
    Music = 6,
    ArtistsMusicSub = 7,
    AlbumsMusicSub = 8,
    SongsMusicSub = 9,
    GenresMusicSub = 10,
    Playlists = 11,
    PlaylistsMusicOnlySub = 12,
    PlaylistsVideoOnlySub = 13,
    Browse = 16,
    BrowseBookmarkedLocationSub = 17,
    Streams = 18,
    History = 19,
    Search = 20,
    HighSentinel = 21,
}

impl VlcLibrarySegmentType {
    /// Converts a persisted integer segment ID into [`VlcLibrarySegmentType`].
    pub fn from_raw(value: isize) -> Option<Self> {
        match value {
            -1 => Some(Self::LowSentinel),
            0 => Some(Self::Home),
            1 => Some(Self::Favorites),
            2 => Some(Self::Header),
            3 => Some(Self::Video),
            4 => Some(Self::ShowsVideoSub),
            5 => Some(Self::MoviesVideoSub),
            6 => Some(Self::Music),
            7 => Some(Self::ArtistsMusicSub),
            8 => Some(Self::AlbumsMusicSub),
            9 => Some(Self::SongsMusicSub),
            10 => Some(Self::GenresMusicSub),
            11 => Some(Self::Playlists),
            12 => Some(Self::PlaylistsMusicOnlySub),
            13 => Some(Self::PlaylistsVideoOnlySub),
            16 => Some(Self::Browse),
            17 => Some(Self::BrowseBookmarkedLocationSub),
            18 => Some(Self::Streams),
            19 => Some(Self::History),
            20 => Some(Self::Search),
            21 => Some(Self::HighSentinel),
            _ => None,
        }
    }
}

/// Bitmask controlling toolbar item visibility (`VLCLibraryWindowToolbarDisplayFlags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcLibraryWindowToolbarDisplayFlags(pub u32);

impl VlcLibraryWindowToolbarDisplayFlags {
    pub const NONE: Self = Self(0);
    pub const NAVIGATION_BUTTONS: Self = Self(1 << 0);
    pub const TOGGLE_VIEW_MODE_SEGMENT_BUTTON: Self = Self(1 << 1);
    pub const SORT_ORDER_BUTTON: Self = Self(1 << 2);
    pub const LIBRARY_SEARCH_BAR: Self = Self(1 << 3);
    pub const CLEAR_HISTORY_BUTTON: Self = Self(1 << 4);
    pub const BACK_BUTTON: Self = Self(1 << 5);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Player playback state (`enum vlc_player_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlayerState {
    #[default]
    Stopped,
    Started,
    Playing,
    Paused,
    Stopping,
}

/// Window appearance mode applied during embedded video playback.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum WindowAppearance {
    #[default]
    Default,
    DarkAqua,
    VibrantDark,
}

/// Controls bar visibility/fade state.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ControlsBarState {
    #[default]
    Hidden,
    FadingOut,
    FadingIn,
    Visible,
}

/// 2D point in window coordinates.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// 2D size in points.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

/// 2D rectangle in window coordinates.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    /// Mirrors `-[NSView mouse:inRect:]` half-open containment check.
    pub fn contains_point(&self, p: Point) -> bool {
        self.width > 0.0
            && self.height > 0.0
            && p.x >= self.x
            && p.x < self.x + self.width
            && p.y >= self.y
            && p.y < self.y + self.height
    }
}

/// Segment controller classification mirroring the Objective-C runtime class checks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SegmentControllerKind {
    #[default]
    AbstractMediaLibrary,
    SearchOverview,
    Search,
    MediaSource,
    NonMediaLibrary,
}

/// Metadata and capabilities of a library segment controller.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentDescriptor {
    pub segment_type: VlcLibrarySegmentType,
    pub display_string: String,
    pub search_field_placeholder: Option<String>,
    pub view_mode: VlcLibraryViewModeSegment,
    pub toolbar_display_flags: VlcLibraryWindowToolbarDisplayFlags,
    pub controller_kind: SegmentControllerKind,
    pub dynamic_view_mode: Option<VlcLibraryViewModeSegment>,
    pub dynamic_toolbar_flags: Option<VlcLibraryWindowToolbarDisplayFlags>,
    pub supports_item_presenting: bool,
    pub default_page_view_id: String,
}

impl SegmentDescriptor {
    /// Creates a descriptor with sensible defaults for a given segment type.
    pub fn for_segment(segment_type: VlcLibrarySegmentType) -> Self {
        let (display_string, controller_kind, flags) = match segment_type {
            VlcLibrarySegmentType::Home => (
                "Home".to_string(),
                SegmentControllerKind::AbstractMediaLibrary,
                VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR,
            ),
            VlcLibrarySegmentType::Video
            | VlcLibrarySegmentType::ShowsVideoSub
            | VlcLibrarySegmentType::MoviesVideoSub => (
                "Video".to_string(),
                SegmentControllerKind::AbstractMediaLibrary,
                VlcLibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON
                    .union(VlcLibraryWindowToolbarDisplayFlags::SORT_ORDER_BUTTON)
                    .union(VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR),
            ),
            VlcLibrarySegmentType::Music
            | VlcLibrarySegmentType::ArtistsMusicSub
            | VlcLibrarySegmentType::AlbumsMusicSub
            | VlcLibrarySegmentType::SongsMusicSub
            | VlcLibrarySegmentType::GenresMusicSub => (
                "Music".to_string(),
                SegmentControllerKind::AbstractMediaLibrary,
                VlcLibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON
                    .union(VlcLibraryWindowToolbarDisplayFlags::SORT_ORDER_BUTTON)
                    .union(VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR),
            ),
            VlcLibrarySegmentType::Playlists
            | VlcLibrarySegmentType::PlaylistsMusicOnlySub
            | VlcLibrarySegmentType::PlaylistsVideoOnlySub => (
                "Playlists".to_string(),
                SegmentControllerKind::AbstractMediaLibrary,
                VlcLibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON
                    .union(VlcLibraryWindowToolbarDisplayFlags::SORT_ORDER_BUTTON)
                    .union(VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR),
            ),
            VlcLibrarySegmentType::Browse
            | VlcLibrarySegmentType::BrowseBookmarkedLocationSub
            | VlcLibrarySegmentType::Streams => (
                "Browse".to_string(),
                SegmentControllerKind::MediaSource,
                VlcLibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS
                    .union(VlcLibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON),
            ),
            VlcLibrarySegmentType::History => (
                "History".to_string(),
                SegmentControllerKind::AbstractMediaLibrary,
                VlcLibraryWindowToolbarDisplayFlags::CLEAR_HISTORY_BUTTON
                    .union(VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR),
            ),
            VlcLibrarySegmentType::Search => (
                "Search".to_string(),
                SegmentControllerKind::Search,
                VlcLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR,
            ),
            _ => (
                "Library".to_string(),
                SegmentControllerKind::NonMediaLibrary,
                VlcLibraryWindowToolbarDisplayFlags::NONE,
            ),
        };

        let default_page_view_id = if segment_type == VlcLibrarySegmentType::Home {
            VIEW_HOME_LIBRARY.to_string()
        } else {
            format!("segmentView:{:?}", segment_type)
        };

        Self {
            segment_type,
            display_string,
            search_field_placeholder: Some("Search".to_string()),
            view_mode: VlcLibraryViewModeSegment::Grid,
            toolbar_display_flags: flags,
            controller_kind,
            dynamic_view_mode: None,
            dynamic_toolbar_flags: None,
            supports_item_presenting: matches!(
                controller_kind,
                SegmentControllerKind::AbstractMediaLibrary
            ),
            default_page_view_id,
        }
    }
}

/// Snapshot of player and play-queue state queried by `VLCLibraryWindow`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PlayerSnapshot {
    pub player_state: VlcPlayerState,
    pub play_queue_count: usize,
    pub video_tracks_enabled: bool,
    pub selected_video_track_selected: bool,
    pub audio_tracks_enabled: bool,
    pub selected_audio_track_selected: bool,
    pub video_track_count: usize,
    pub audio_track_count: usize,
    pub current_media_is_audio_only: bool,
}

impl PlayerSnapshot {
    /// Returns `true` when video tracks are disabled or no video track is selected.
    pub fn video_track_disabled(&self) -> bool {
        !self.video_tracks_enabled || !self.selected_video_track_selected
    }

    /// Returns `true` when audio tracks are disabled or no audio track is selected.
    pub fn audio_track_disabled(&self) -> bool {
        !self.audio_tracks_enabled || !self.selected_audio_track_selected
    }

    /// Returns `true` when there are no video tracks and at least one audio track.
    pub fn current_item_is_audio(&self) -> bool {
        self.video_track_count == 0 && self.audio_track_count > 0
    }
}

/// Represents a page managed by [`LibraryNavigationStack`] (`VLCLibraryPage`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibraryPage {
    pub view_id: String,
    pub shows_page_title: bool,
}

/// Represents a pushed container controller or overlay page in [`LibraryNavigationStack`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LibraryStackEntry {
    pub page: LibraryPage,
    pub container_title: Option<String>,
    pub source_view_id: Option<String>,
    pub is_overlay: bool,
}

/// Pure-Rust model of `VLCLibraryNavigationStack`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryNavigationStack {
    root_page: Option<LibraryPage>,
    entries: Vec<LibraryStackEntry>,
}

impl LibraryNavigationStack {
    pub fn new() -> Self {
        Self::default()
    }

    /// View identifier of the root page (`originalView`).
    pub fn original_view(&self) -> Option<&str> {
        self.root_page.as_ref().map(|p| p.view_id.as_str())
    }

    /// Current top page (topmost entry if present, otherwise root page).
    pub fn current_page(&self) -> Option<&LibraryPage> {
        self.entries
            .last()
            .map(|e| &e.page)
            .or(self.root_page.as_ref())
    }

    /// Title of the active container controller, if one is pushed on the stack.
    pub fn current_controller_title(&self) -> Option<&str> {
        self.entries
            .iter()
            .rev()
            .find(|e| !e.is_overlay)
            .and_then(|e| e.container_title.as_deref())
    }

    /// Returns `true` if a container controller is currently active.
    pub fn has_current_controller(&self) -> bool {
        self.current_controller_title().is_some()
    }

    /// Replaces the root page (`replaceRootPage:`).
    pub fn replace_root_page(&mut self, page: Option<LibraryPage>) {
        self.root_page = page;
    }

    /// Pushes an overlay page (`pushOverlayPage:`).
    pub fn push_overlay_page(&mut self, page: LibraryPage) {
        self.entries.push(LibraryStackEntry {
            page,
            container_title: None,
            source_view_id: None,
            is_overlay: true,
        });
    }

    /// Dismisses an overlay matching `view_id` (`dismissOverlayForView:`).
    pub fn dismiss_overlay_for_view(&mut self, view_id: &str) -> bool {
        if let Some(pos) = self
            .entries
            .iter()
            .rposition(|e| e.is_overlay && e.page.view_id == view_id)
        {
            self.entries.remove(pos);
            true
        } else {
            false
        }
    }

    /// Pushes a container controller (`pushController:showsPageTitle:fromView:`).
    pub fn push_controller(
        &mut self,
        container_title: String,
        shows_page_title: bool,
        source_view_id: Option<String>,
        container_view_id: String,
    ) -> bool {
        if container_title.is_empty() {
            return false;
        }
        self.entries.push(LibraryStackEntry {
            page: LibraryPage {
                view_id: container_view_id,
                shows_page_title,
            },
            container_title: Some(container_title),
            source_view_id,
            is_overlay: false,
        });
        true
    }

    /// Pops the topmost container entry (`goBack`).
    pub fn go_back(&mut self) -> bool {
        if let Some(pos) = self.entries.iter().rposition(|e| !e.is_overlay) {
            self.entries.remove(pos);
            true
        } else {
            false
        }
    }

    /// Dismisses container entries originating from `source_view_id` (`dismissFromView:`).
    pub fn dismiss_from_view(&mut self, source_view_id: &str) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| {
            e.is_overlay || e.source_view_id.as_deref() != Some(source_view_id)
        });
        self.entries.len() != before
    }

    /// Dismisses all pushed container controllers (`dismiss`).
    pub fn dismiss(&mut self) {
        self.entries.retain(|e| e.is_overlay);
    }
}

/// Actions emitted by `VLCLibraryWindow` toward external controllers/subsystems.
#[derive(Debug, Clone, PartialEq)]
pub enum LibraryWindowCommand {
    RegisterVarCallback(String),
    UnregisterVarCallback(String),
    PostNotification { name: String, from_self: bool },
    FilterLibrary(String),
    PresentSearchOverview,
    DismissSearchOverview,
    DismissSearchView,
    FocusSearchField,
    SelectSidebarSegment(VlcLibrarySegmentType),
    PresentLibraryItem { item_id: u64, title: String },
    BrowseFolderByMrl(String),
    MediaSourceBackwards,
    MediaSourceForwards,
    UpdateToolbarFlags(VlcLibraryWindowToolbarDisplayFlags),
    UpdateToolbarSectionTitle { title: String, page: Option<LibraryPage> },
    PresentDetachedAudioWindow,
    PresentVoutWindow(String),
    UpdateHelperWindowLevelNormal,
    ShowVideoViewControls,
    AcquireArtworkLiveVideoView,
    ReturnArtworkLiveVideoView,
    DisconnectMediaLibraryController,
    ConnectMediaLibraryController,
    MakeKeyAndOrderFront,
    ShowStandardWindowButtons,
    PopUpSortingMenu,
    ScheduleSearchTimer { interval_secs: f64 },
    CompleteSearchFieldEditor,
    InvalidateRestorableState,
    ForwardKeyDown(u16),
    HandleHotkeySpace,
}

/// Menu items validated by `validateMenuItem:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LibraryMenuAction {
    FindInLibrary,
    Other,
}

/// State and controller logic of `VLCLibraryWindow`.
#[derive(Debug, Clone)]
pub struct VlcLibraryWindow {
    pub identifier: String,
    pub min_size: Size,
    pub tabbing_disallowed: bool,
    pub awake: bool,
    pub alpha_value: f64,
    pub appearance: WindowAppearance,
    pub library_segment_type: VlcLibrarySegmentType,
    pub current_selected_view_mode_segment: isize,
    pub nonembedded: bool,
    pub main_video_mode_enabled: bool,
    pub video_title_bar_mode_enabled: bool,
    pub video_view_hidden: bool,
    pub video_view_displays_library_controls: bool,
    pub video_view_rect: Rect,
    pub pip_is_active: bool,
    pub acquired_video_view: bool,
    pub present_loading_overlay_on_video_playback_hide: bool,
    pub play_queue_visible: bool,
    pub library_content_underlaps_navigation_sidebar: bool,
    pub controls_bar_state: ControlsBarState,
    pub controls_bar_alpha: f64,
    pub controls_bar_hidden: bool,
    pub artwork_button_enabled: bool,
    pub artwork_button_hidden: bool,
    pub thumbnail_tracking_enabled: bool,
    pub thumbnail_tracking_views_hidden: bool,
    pub backwards_navigation_enabled: bool,
    pub search_field_string: String,
    pub search_field_placeholder: Option<String>,
    pub search_field_is_first_responder: bool,
    pub has_search_toolbar_item: bool,
    pub search_timer_active: bool,
    pub loading_overlay_active: bool,
    pub loading_overlay_alpha: f64,
    pub loading_overlay_animating: bool,
    pub placeholder_message: String,
    pub placeholder_image_name: Option<String>,
    pub placeholder_constraints_active: Vec<String>,
    pub winter_holidays_theming: bool,
    pub has_metal_library: bool,
    pub embedded_video_setting: bool,
    pub has_library_model: bool,
    pub library_model_filter_string: String,
    pub library_titles: Vec<String>,
    pub vout_window_ids: Vec<String>,
    pub target_subviews: Vec<String>,
    pub current_segment: SegmentDescriptor,
    pub navigation_stack: LibraryNavigationStack,
    pub registered_var_callbacks: BTreeSet<String>,
    pub registered_notifications: BTreeSet<String>,
    pub player: PlayerSnapshot,
    pub commands: Vec<LibraryWindowCommand>,
}

impl Default for VlcLibraryWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryWindow {
    /// Creates an unawakened `VlcLibraryWindow` instance.
    pub fn new() -> Self {
        let initial_segment = VlcLibrarySegmentType::Home;
        Self {
            identifier: String::new(),
            min_size: Size::default(),
            tabbing_disallowed: false,
            awake: false,
            alpha_value: 1.0,
            appearance: WindowAppearance::Default,
            library_segment_type: initial_segment,
            current_selected_view_mode_segment: VlcLibraryViewModeSegment::Grid as isize,
            nonembedded: false,
            main_video_mode_enabled: false,
            video_title_bar_mode_enabled: false,
            video_view_hidden: false,
            video_view_displays_library_controls: false,
            video_view_rect: Rect::default(),
            pip_is_active: false,
            acquired_video_view: false,
            present_loading_overlay_on_video_playback_hide: false,
            play_queue_visible: false,
            library_content_underlaps_navigation_sidebar: false,
            controls_bar_state: ControlsBarState::Hidden,
            controls_bar_alpha: 0.0,
            controls_bar_hidden: true,
            artwork_button_enabled: false,
            artwork_button_hidden: true,
            thumbnail_tracking_enabled: false,
            thumbnail_tracking_views_hidden: true,
            backwards_navigation_enabled: false,
            search_field_string: String::new(),
            search_field_placeholder: None,
            search_field_is_first_responder: false,
            has_search_toolbar_item: true,
            search_timer_active: false,
            loading_overlay_active: false,
            loading_overlay_alpha: 0.0,
            loading_overlay_animating: false,
            placeholder_message: String::new(),
            placeholder_image_name: None,
            placeholder_constraints_active: Vec::new(),
            winter_holidays_theming: false,
            has_metal_library: false,
            embedded_video_setting: true,
            has_library_model: true,
            library_model_filter_string: String::new(),
            library_titles: Vec::new(),
            vout_window_ids: Vec::new(),
            target_subviews: Vec::new(),
            current_segment: SegmentDescriptor::for_segment(initial_segment),
            navigation_stack: LibraryNavigationStack::new(),
            registered_var_callbacks: BTreeSet::new(),
            registered_notifications: BTreeSet::new(),
            player: PlayerSnapshot::default(),
            commands: Vec::new(),
        }
    }

    /// Ports `ShowFullscreenController` static LibVLC variable callback.
    pub fn show_fullscreen_controller_callback(&mut self) -> i32 {
        self.commands.push(LibraryWindowCommand::PostNotification {
            name: VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER.to_string(),
            from_self: false,
        });
        0
    }

    /// Ports `ShowController` static LibVLC variable callback.
    pub fn show_controller_callback(&mut self) -> i32 {
        self.commands.push(LibraryWindowCommand::PostNotification {
            name: VLC_WINDOW_SHOULD_SHOW_CONTROLLER.to_string(),
            from_self: false,
        });
        0
    }

    /// Ports `-awakeFromNib`.
    pub fn awake_from_nib(&mut self) {
        self.identifier = VLC_LIBRARY_WINDOW_IDENTIFIER.to_string();
        self.min_size = Size {
            width: VLC_LIBRARY_WINDOW_MINIMAL_WIDTH,
            height: VLC_LIBRARY_WINDOW_MINIMAL_HEIGHT,
        };
        self.tabbing_disallowed = true;

        for var_name in [VLC_INTF_TOGGLE_FSCONTROL_VAR, VLC_INTF_SHOW_VAR] {
            self.registered_var_callbacks.insert(var_name.to_string());
            self.commands
                .push(LibraryWindowCommand::RegisterVarCallback(var_name.to_string()));
        }

        self.video_view_hidden = true;
        self.video_view_displays_library_controls = true;
        self.hide_controls_bar_immediately();

        for notif in [
            VLC_WINDOW_SHOULD_SHOW_CONTROLLER,
            VLC_PLAYER_CURRENT_MEDIA_ITEM_CHANGED,
            VLC_PLAYER_STATE_CHANGED,
            VLC_PLAYER_TRACK_SELECTION_CHANGED,
        ] {
            self.registered_notifications.insert(notif.to_string());
        }

        self.set_view_for_selected_segment();
        self.awake = true;
    }

    /// Ports `-dealloc` cleanup of observers and LibVLC variable callbacks.
    pub fn teardown(&mut self) {
        self.registered_notifications.clear();
        let vars: Vec<String> = self.registered_var_callbacks.iter().cloned().collect();
        for var_name in vars {
            self.commands
                .push(LibraryWindowCommand::UnregisterVarCallback(var_name));
        }
        self.registered_var_callbacks.clear();
        self.stop_search_timer();
    }

    /// Ports `-encodeRestorableStateWithCoder:`.
    pub fn encode_restorable_state(&self) -> (&'static str, isize) {
        (
            VLC_LIBRARY_SELECTED_SEGMENT_RESTORATION_KEY,
            self.library_segment_type as isize,
        )
    }

    /// Ports `-embeddedVideoPlaybackActive`.
    pub fn embedded_video_playback_active(&self) -> bool {
        self.main_video_mode_enabled
    }

    /// Ports `-currentViewMode`.
    pub fn current_view_mode(&self) -> isize {
        if let Some(mode) = self.current_segment.dynamic_view_mode {
            mode as isize
        } else {
            self.current_segment.view_mode as isize
        }
    }

    /// Ports `-setCurrentViewMode:`.
    pub fn set_current_view_mode(&mut self, view_mode: isize) {
        let parsed = VlcLibraryViewModeSegment::from_raw(view_mode);
        if self.current_segment.dynamic_view_mode.is_some() {
            self.current_segment.dynamic_view_mode = Some(parsed);
        } else {
            self.current_segment.view_mode = parsed;
        }
    }

    /// Ports `-updateGridVsListViewModeSegmentedControl`.
    pub fn update_grid_vs_list_view_mode_segmented_control(&mut self) {
        self.current_selected_view_mode_segment = self.current_view_mode();
    }

    /// Ports `-gridVsListSegmentedControlAction:`.
    pub fn grid_vs_list_segmented_control_action(&mut self, selected_segment: isize) {
        if selected_segment == self.current_selected_view_mode_segment {
            return;
        }
        self.dismiss_library_containers();
        self.current_selected_view_mode_segment = selected_segment;
        self.set_current_view_mode(selected_segment);
        self.set_view_for_selected_segment();
    }

    /// Ports `-updateToolbarDisplayFlags`.
    pub fn update_toolbar_display_flags(&mut self) -> VlcResult<()> {
        if self.current_segment.dynamic_toolbar_flags.is_none() {
            return Err(VlcError::InvalidArg(
                "librarySegmentViewController does not provide dynamic toolbar flags".into(),
            ));
        }
        let seg = self.current_segment.clone();
        self.apply_toolbar_display_flags_for_segment(&seg);
        Ok(())
    }

    /// Ports `-updateLibraryToolbarSectionTitle`.
    pub fn update_library_toolbar_section_title(&mut self) {
        if self.embedded_video_playback_active() {
            self.commands.push(LibraryWindowCommand::UpdateToolbarSectionTitle {
                title: String::new(),
                page: None,
            });
            return;
        }

        let page = self.navigation_stack.current_page().cloned();
        let title = self
            .navigation_stack
            .current_controller_title()
            .map(ToOwned::to_owned)
            .unwrap_or_else(|| self.current_segment.display_string.clone());

        self.commands.push(LibraryWindowCommand::UpdateToolbarSectionTitle {
            title,
            page,
        });
    }

    /// Ports `-applyToolbarDisplayFlagsForSegment:`.
    pub fn apply_toolbar_display_flags_for_segment(&mut self, segment: &SegmentDescriptor) {
        let mut flags = self
            .current_segment
            .dynamic_toolbar_flags
            .unwrap_or(segment.toolbar_display_flags);

        if self.navigation_stack.has_current_controller() {
            flags = flags.union(VlcLibraryWindowToolbarDisplayFlags::BACK_BUTTON);
            self.backwards_navigation_enabled = true;
        }
        self.commands.push(LibraryWindowCommand::UpdateToolbarFlags(flags));
        self.update_library_toolbar_section_title();
    }

    /// Ports `-setViewForSelectedSegment`.
    pub fn set_view_for_selected_segment(&mut self) {
        let segment = if self.current_segment.segment_type == self.library_segment_type {
            self.current_segment.clone()
        } else {
            SegmentDescriptor::for_segment(self.library_segment_type)
        };
        self.apply_segment_view(segment);
    }

    /// Ports `-applySegmentView:`.
    pub fn apply_segment_view(&mut self, segment: SegmentDescriptor) {
        self.search_field_placeholder = segment.search_field_placeholder.clone();
        let was_search_overview =
            self.current_segment.controller_kind == SegmentControllerKind::SearchOverview;
        if self.current_segment.controller_kind != segment.controller_kind
            || self.current_segment.segment_type != segment.segment_type
        {
            self.stop_search_timer();
            if was_search_overview {
                self.commands.push(LibraryWindowCommand::DismissSearchOverview);
            } else if self.current_segment.controller_kind == SegmentControllerKind::Search {
                self.commands.push(LibraryWindowCommand::DismissSearchView);
            }
            self.current_segment = segment.clone();
        }

        self.apply_toolbar_display_flags_for_segment(&segment);

        if self.current_segment.controller_kind == SegmentControllerKind::SearchOverview {
            self.library_model_filter_string.clear();
            self.commands
                .push(LibraryWindowCommand::FilterLibrary(String::new()));
        } else if was_search_overview {
            self.update_filter_string();
        }

        let page = LibraryPage {
            view_id: segment.default_page_view_id,
            shows_page_title: true,
        };
        self.display_library_page(page);
        self.commands.push(LibraryWindowCommand::InvalidateRestorableState);
    }

    /// Ports `-setLibrarySegmentType:`.
    pub fn set_library_segment_type(&mut self, segment_type: VlcLibrarySegmentType) {
        if segment_type == self.library_segment_type {
            return;
        }
        self.dismiss_library_containers();
        self.library_segment_type = segment_type;
        self.set_view_for_selected_segment();
        self.update_grid_vs_list_view_mode_segmented_control();
    }

    /// Ports `-displayLibraryPage:`.
    pub fn display_library_page(&mut self, page: LibraryPage) {
        if self.navigation_stack.original_view() == Some(page.view_id.as_str()) {
            return;
        }
        self.dismiss_library_containers();
        let view_id = page.view_id.clone();
        self.navigation_stack.replace_root_page(Some(page));
        self.library_content_underlaps_navigation_sidebar = view_id == VIEW_HOME_LIBRARY;

        let had_loading_overlay = self
            .target_subviews
            .iter()
            .any(|v| v == VIEW_LOADING_OVERLAY);
        self.target_subviews.clear();
        self.target_subviews.push(view_id);
        if had_loading_overlay {
            self.target_subviews.push(VIEW_LOADING_OVERLAY.to_string());
        }
        if self.has_metal_library && self.winter_holidays_theming {
            self.target_subviews.push(VIEW_SNOW_EFFECT.to_string());
        }
        self.update_library_toolbar_section_title();
    }

    /// Ports `-presentLibraryOverlayWithView:`.
    pub fn present_library_overlay_with_view(&mut self, view_id: impl Into<String>) {
        let view_id = view_id.into();
        let page = LibraryPage {
            view_id: view_id.clone(),
            shows_page_title: false,
        };
        self.navigation_stack.push_overlay_page(page);
        self.target_subviews.push(view_id);
        self.update_library_container_presentation();
    }

    /// Ports `-dismissLibraryOverlayWithView:`.
    pub fn dismiss_library_overlay_with_view(&mut self, view_id: &str) {
        let removed = self.navigation_stack.dismiss_overlay_for_view(view_id);
        self.target_subviews.retain(|v| v != view_id);
        if removed {
            self.update_library_container_presentation();
        }
    }

    /// Ports `-updateLibraryContainerPresentation`.
    pub fn update_library_container_presentation(&mut self) {
        let seg = self.current_segment.clone();
        self.apply_toolbar_display_flags_for_segment(&seg);
    }

    /// Ports `-openLibraryContainer:fromView:`.
    pub fn open_library_container(
        &mut self,
        title: impl Into<String>,
        is_container_item: bool,
        shows_page_title: bool,
        source_view_id: Option<String>,
        container_view_id: impl Into<String>,
    ) -> bool {
        if self.embedded_video_playback_active() || !is_container_item {
            return false;
        }
        let pushed = self.navigation_stack.push_controller(
            title.into(),
            shows_page_title,
            source_view_id,
            container_view_id.into(),
        );
        if !pushed {
            return false;
        }
        self.update_library_container_presentation();
        true
    }

    /// Ports `-dismissLibraryContainersFromView:`.
    pub fn dismiss_library_containers_from_view(&mut self, source_view_id: &str) {
        if self.navigation_stack.dismiss_from_view(source_view_id) {
            self.update_library_container_presentation();
        }
    }

    /// Ports `-dismissLibraryContainers`.
    pub fn dismiss_library_containers(&mut self) {
        if !self.navigation_stack.has_current_controller() {
            return;
        }
        self.navigation_stack.dismiss();
        self.update_library_container_presentation();
    }

    /// Ports `-displayLibraryPlaceholderViewWithImage:usingConstraints:displayingMessage:`.
    pub fn display_library_placeholder_view(
        &mut self,
        image_name: Option<String>,
        constraints: Vec<String>,
        message: impl Into<String>,
    ) {
        self.placeholder_constraints_active = constraints;
        let page = LibraryPage {
            view_id: VIEW_EMPTY_LIBRARY.to_string(),
            shows_page_title: false,
        };
        self.display_library_page(page);
        self.placeholder_image_name = image_name;
        self.placeholder_message = message.into();
    }

    /// Ports `-displayNoResultsMessage`.
    pub fn display_no_results_message(&mut self) {
        self.dismiss_library_containers();
        self.library_content_underlaps_navigation_sidebar = false;
        let page = LibraryPage {
            view_id: VIEW_NO_RESULTS_LABEL.to_string(),
            shows_page_title: false,
        };
        self.navigation_stack.replace_root_page(Some(page));

        let had_loading_overlay = self
            .target_subviews
            .iter()
            .any(|v| v == VIEW_LOADING_OVERLAY);
        self.target_subviews.clear();
        self.target_subviews.push(VIEW_NO_RESULTS_LABEL.to_string());
        if had_loading_overlay {
            self.target_subviews.push(VIEW_LOADING_OVERLAY.to_string());
        }
        self.update_library_toolbar_section_title();
    }

    /// Ports `-presentLibraryItem:`.
    pub fn present_library_item(
        &mut self,
        target_segment: VlcLibrarySegmentType,
        item_id: u64,
        title: impl Into<String>,
    ) {
        self.dismiss_library_containers();
        self.commands
            .push(LibraryWindowCommand::SelectSidebarSegment(target_segment));
        if self.current_segment.supports_item_presenting {
            self.commands.push(LibraryWindowCommand::PresentLibraryItem {
                item_id,
                title: title.into(),
            });
        }
    }

    /// Ports `-browseFolderByMrl:`.
    pub fn browse_folder_by_mrl(&mut self, mrl: impl Into<String>) {
        self.go_to_browse_section();
        self.commands
            .push(LibraryWindowCommand::BrowseFolderByMrl(mrl.into()));
    }

    /// Ports `-sortLibrary:`.
    pub fn sort_library(&mut self) {
        self.commands.push(LibraryWindowCommand::PopUpSortingMenu);
    }

    /// Ports `-stopSearchTimer`.
    pub fn stop_search_timer(&mut self) {
        self.search_timer_active = false;
    }

    /// Ports `-filterLibrary:`.
    pub fn filter_library(&mut self) {
        self.stop_search_timer();
        if self.current_segment.controller_kind == SegmentControllerKind::SearchOverview {
            if !self.embedded_video_playback_active() {
                self.commands.push(LibraryWindowCommand::PresentSearchOverview);
            }
            return;
        }
        self.search_timer_active = true;
        self.commands.push(LibraryWindowCommand::ScheduleSearchTimer {
            interval_secs: VLC_SEARCH_INPUT_TIMER_INTERVAL_SECS,
        });
        self.commands
            .push(LibraryWindowCommand::CompleteSearchFieldEditor);
    }

    /// Ports `-updateFilterString`.
    pub fn update_filter_string(&mut self) {
        if self.current_segment.controller_kind == SegmentControllerKind::SearchOverview {
            return;
        }
        let filter = self.search_field_string.clone();
        if self.library_model_filter_string != filter {
            self.dismiss_library_containers();
        }
        self.library_model_filter_string = filter.clone();
        self.commands.push(LibraryWindowCommand::FilterLibrary(filter));
    }

    /// Ports `-clearFilterString`.
    pub fn clear_filter_string(&mut self) {
        self.stop_search_timer();
        self.search_field_string.clear();
        self.update_filter_string();
    }

    /// Ports `-goToBrowseSection:`.
    pub fn go_to_browse_section(&mut self) {
        self.commands
            .push(LibraryWindowCommand::SelectSidebarSegment(VlcLibrarySegmentType::Browse));
    }

    /// Ports `-findInLibrary:`.
    pub fn find_in_library(&mut self) {
        if self.has_search_toolbar_item {
            self.commands.push(LibraryWindowCommand::FocusSearchField);
            return;
        }
        self.commands
            .push(LibraryWindowCommand::SelectSidebarSegment(VlcLibrarySegmentType::Search));
        if self.library_segment_type == VlcLibrarySegmentType::Search {
            self.commands.push(LibraryWindowCommand::FocusSearchField);
        }
    }

    /// Ports `-validateMenuItem:`.
    pub fn validate_menu_item(&self, action: LibraryMenuAction) -> bool {
        match action {
            LibraryMenuAction::FindInLibrary => {
                !self.embedded_video_playback_active() && self.has_library_model
            }
            LibraryMenuAction::Other => true,
        }
    }

    /// Ports `-backwardsNavigationAction:`.
    pub fn backwards_navigation_action(&mut self) {
        if self.navigation_stack.has_current_controller() {
            self.navigation_stack.go_back();
            self.update_library_container_presentation();
            return;
        }
        if !self.embedded_video_playback_active() {
            self.commands.push(LibraryWindowCommand::MediaSourceBackwards);
        } else {
            self.disable_video_playback_appearance();
        }
    }

    /// Ports `-forwardsNavigationAction:`.
    pub fn forwards_navigation_action(&mut self) {
        self.commands.push(LibraryWindowCommand::MediaSourceForwards);
    }

    /// Ports `-playerStateChanged:`.
    pub fn player_state_changed(&mut self) {
        if self.player.player_state == VlcPlayerState::Stopped {
            self.hide_controls_bar();
            return;
        }
        if !self.embedded_video_playback_active() {
            self.show_controls_bar();
        }
    }

    /// Ports `-playerCurrentMediaItemChanged:`.
    pub fn player_current_media_item_changed(&mut self) -> VlcResult<()> {
        if self.embedded_video_playback_active() {
            return Ok(());
        }
        if self.player.current_media_is_audio_only && self.acquired_video_view {
            self.commands
                .push(LibraryWindowCommand::ReturnArtworkLiveVideoView);
            self.acquired_video_view = false;
        } else if !self.player.current_media_is_audio_only && !self.acquired_video_view {
            self.configure_artwork_button_live_video_view();
        }
        Ok(())
    }

    /// Ports `-playerTrackSelectionChanged:`.
    pub fn player_track_selection_changed(&mut self) {
        self.update_artwork_button_enabled_state();
    }

    /// Ports `-updateArtworkButtonEnabledState`.
    pub fn update_artwork_button_enabled_state(&mut self) {
        let video_track_disabled = self.player.video_track_disabled();
        let audio_track_disabled = self.player.audio_track_disabled();
        let current_item_is_audio = self.player.current_item_is_audio();
        let pip_open = self.pip_is_active;

        let artwork_button_disabled = (video_track_disabled && audio_track_disabled)
            || (video_track_disabled && !current_item_is_audio)
            || pip_open;

        self.artwork_button_enabled = !artwork_button_disabled;
        self.artwork_button_hidden = artwork_button_disabled;
        self.thumbnail_tracking_enabled = !artwork_button_disabled;
        self.thumbnail_tracking_views_hidden = artwork_button_disabled;
    }

    /// Ports `-configureArtworkButtonLiveVideoView`.
    pub fn configure_artwork_button_live_video_view(&mut self) {
        if self.player.video_track_disabled() || !self.embedded_video_setting {
            return;
        }
        self.acquired_video_view = true;
        self.commands
            .push(LibraryWindowCommand::AcquireArtworkLiveVideoView);
    }

    /// Ports `-hideControlsBarImmediately`.
    pub fn hide_controls_bar_immediately(&mut self) {
        self.controls_bar_hidden = true;
        self.controls_bar_alpha = 0.0;
        self.controls_bar_state = ControlsBarState::Hidden;
    }

    /// Ports `-hideControlsBar`.
    pub fn hide_controls_bar(&mut self) {
        self.controls_bar_state = ControlsBarState::FadingOut;
        self.controls_bar_alpha = 0.0;
        self.controls_bar_hidden = self.controls_bar_alpha == 0.0;
        if self.controls_bar_hidden {
            self.controls_bar_state = ControlsBarState::Hidden;
        }
    }

    /// Ports `-showControlsBarImmediately`.
    pub fn show_controls_bar_immediately(&mut self) {
        self.controls_bar_hidden = false;
        self.controls_bar_alpha = 1.0;
        self.controls_bar_state = ControlsBarState::Visible;
    }

    /// Ports `-showControlsBar`.
    pub fn show_controls_bar(&mut self) {
        self.controls_bar_hidden = false;
        self.controls_bar_state = ControlsBarState::FadingIn;
        self.controls_bar_alpha = 1.0;
        self.controls_bar_state = ControlsBarState::Visible;
    }

    /// Ports `-shouldShowControlsBarForPlaybackContext`.
    pub fn should_show_controls_bar_for_playback_context(&self) -> bool {
        self.player.player_state != VlcPlayerState::Stopped && self.player.play_queue_count > 0
    }

    /// Ports `-presentExternalWindows`.
    pub fn present_external_windows(&mut self) {
        if self.vout_window_ids.is_empty() && self.player.video_track_count == 0 {
            self.commands
                .push(LibraryWindowCommand::PresentDetachedAudioWindow);
            return;
        }
        for id in &self.vout_window_ids {
            self.commands
                .push(LibraryWindowCommand::PresentVoutWindow(id.clone()));
        }
    }

    /// Ports `-presentVideoView`.
    pub fn present_video_view(&mut self) {
        self.dismiss_library_containers();
        self.navigation_stack.replace_root_page(None);
        self.commands.push(LibraryWindowCommand::UpdateToolbarSectionTitle {
            title: String::new(),
            page: None,
        });
        self.library_content_underlaps_navigation_sidebar = false;
        self.target_subviews.clear();
        self.video_view_hidden = false;
        self.target_subviews.push(VIEW_VIDEO.to_string());
    }

    /// Ports `-enableVideoPlaybackAppearance`.
    pub fn enable_video_playback_appearance(&mut self) {
        let video_track_disabled = self.player.video_track_disabled();
        let audio_track_disabled = self.player.audio_track_disabled();
        let current_item_is_audio = self.player.current_item_is_audio();
        if (video_track_disabled && audio_track_disabled)
            || (video_track_disabled && !current_item_is_audio)
        {
            return;
        }

        if !self.embedded_video_setting {
            self.present_external_windows();
            return;
        }

        self.appearance = WindowAppearance::DarkAqua;

        if self.acquired_video_view {
            self.commands
                .push(LibraryWindowCommand::ReturnArtworkLiveVideoView);
            self.acquired_video_view = false;
        }

        self.present_video_view();
        self.video_title_bar_mode_enabled = true;
        self.hide_controls_bar_immediately();
        self.commands
            .push(LibraryWindowCommand::ShowVideoViewControls);
        self.main_video_mode_enabled = true;

        if self.current_segment.controller_kind == SegmentControllerKind::AbstractMediaLibrary {
            self.commands
                .push(LibraryWindowCommand::DisconnectMediaLibraryController);
        }
    }

    /// Ports `-disableVideoPlaybackAppearance`.
    pub fn disable_video_playback_appearance(&mut self) {
        self.appearance = WindowAppearance::Default;
        self.commands
            .push(LibraryWindowCommand::UpdateHelperWindowLevelNormal);
        self.alpha_value = 1.0;
        self.video_title_bar_mode_enabled = false;
        self.video_view_hidden = true;
        self.set_view_for_selected_segment();

        if self.should_show_controls_bar_for_playback_context() {
            self.show_controls_bar_immediately();
        } else {
            self.hide_controls_bar_immediately();
        }

        self.update_artwork_button_enabled_state();

        if !self.player.current_media_is_audio_only {
            self.configure_artwork_button_live_video_view();
        }

        self.main_video_mode_enabled = false;
        self.update_library_toolbar_section_title();

        if self.present_loading_overlay_on_video_playback_hide {
            self.show_loading_overlay();
        }

        if self.current_segment.controller_kind == SegmentControllerKind::AbstractMediaLibrary {
            self.commands
                .push(LibraryWindowCommand::ConnectMediaLibraryController);
        }
    }

    /// Ports `-showLoadingOverlay`.
    pub fn show_loading_overlay(&mut self) {
        if self.target_subviews.iter().any(|v| v == VIEW_LOADING_OVERLAY) {
            return;
        }
        if self.target_subviews.iter().any(|v| v == VIEW_VIDEO) {
            self.present_loading_overlay_on_video_playback_hide = true;
            return;
        }
        self.loading_overlay_active = true;
        self.loading_overlay_alpha = 1.0;
        self.loading_overlay_animating = true;
        self.target_subviews.push(VIEW_LOADING_OVERLAY.to_string());
    }

    /// Ports `-hideLoadingOverlay`.
    pub fn hide_loading_overlay(&mut self) {
        self.present_loading_overlay_on_video_playback_hide = false;
        if !self.target_subviews.iter().any(|v| v == VIEW_LOADING_OVERLAY) {
            return;
        }
        self.loading_overlay_alpha = 0.0;
        self.target_subviews.retain(|v| v != VIEW_LOADING_OVERLAY);
        self.loading_overlay_animating = false;
        self.loading_overlay_active = false;
    }

    /// Ports `-mouseMoved:`.
    pub fn mouse_moved(&mut self, location_in_window: Point) {
        if self.embedded_video_playback_active()
            && self.video_view_rect.contains_point(location_in_window)
        {
            self.commands.push(LibraryWindowCommand::PostNotification {
                name: VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER.to_string(),
                from_self: true,
            });
        }
    }

    /// Ports `-control:textView:completions:forPartialWordRange:indexOfSelectedItem:`.
    ///
    /// `char_range` is `(utf16_or_char_start, len)` measured in Unicode scalar values
    /// (matching Cocoa `NSString` range semantics for BMP/ASCII strings safely without panicking).
    pub fn search_completions(
        &self,
        current_text: &str,
        char_range: (usize, usize),
    ) -> (Vec<String>, isize) {
        let partial_word: String = current_text
            .chars()
            .skip(char_range.0)
            .take(char_range.1)
            .collect();

        if partial_word.is_empty() || !self.has_library_model {
            return (Vec::new(), -1);
        }

        let needle = partial_word.to_lowercase();
        let mut matching_titles = Vec::with_capacity(VLC_LIBRARY_SEARCH_MAX_MATCHING_TITLES);
        for title in &self.library_titles {
            if !title.to_lowercase().starts_with(&needle) {
                continue;
            }
            matching_titles.push(title.clone());
            if matching_titles.len() >= VLC_LIBRARY_SEARCH_MAX_MATCHING_TITLES {
                break;
            }
        }
        (matching_titles, -1)
    }

    /// Ports `-shouldShowController:`.
    pub fn should_show_controller(&mut self) {
        self.commands.push(LibraryWindowCommand::MakeKeyAndOrderFront);
        if self.video_view_hidden {
            self.show_controls_bar();
            self.commands
                .push(LibraryWindowCommand::ShowStandardWindowButtons);
        }
    }

    /// Ports `-windowWillEnterFullScreen:`.
    pub fn window_will_enter_full_screen(&mut self) {
        if self.embedded_video_playback_active() {
            self.hide_controls_bar();
            self.play_queue_visible = false;
        }
    }

    /// Ports `-windowDidEnterFullScreen:`.
    pub fn window_did_enter_full_screen(&mut self) {
        if !self.embedded_video_playback_active() {
            self.show_controls_bar();
        }
    }

    /// Ports `-keyDown:`.
    pub fn key_down(
        &mut self,
        key_code: u16,
        first_responder_handled: bool,
        hotkey_handled: bool,
    ) {
        if key_code == K_VK_SPACE && !self.search_field_is_first_responder {
            if first_responder_handled {
                return;
            }
            if hotkey_handled {
                self.commands.push(LibraryWindowCommand::HandleHotkeySpace);
                return;
            }
        }
        self.commands.push(LibraryWindowCommand::ForwardKeyDown(key_code));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awake_constants_and_restoration_state() {
        let mut win = VlcLibraryWindow::new();
        win.awake_from_nib();

        assert!(win.awake);
        assert_eq!(win.identifier, "VLCLibraryWindow");
        assert_eq!(win.min_size.width, 604.0);
        assert_eq!(win.min_size.height, 307.0);
        assert!(win.tabbing_disallowed);
        assert!(win.video_view_hidden);
        assert!(win.controls_bar_hidden);
        assert!(win.registered_var_callbacks.contains(VLC_INTF_TOGGLE_FSCONTROL_VAR));
        assert!(win.registered_var_callbacks.contains(VLC_INTF_SHOW_VAR));

        win.set_library_segment_type(VlcLibrarySegmentType::Music);
        assert_eq!(
            win.encode_restorable_state(),
            ("macosx-library-selected-segment", 6)
        );
    }

    #[test]
    fn navigation_stack_containers_and_overlays() {
        let mut win = VlcLibraryWindow::new();
        win.awake_from_nib();

        assert!(win.open_library_container(
            "Album A",
            true,
            true,
            Some("audioView".into()),
            "albumContainerView",
        ));
        assert_eq!(win.navigation_stack.current_controller_title(), Some("Album A"));
        assert!(win.backwards_navigation_enabled);

        win.present_library_overlay_with_view("overlayInfo");
        assert_eq!(
            win.navigation_stack.current_page().map(|p| p.view_id.as_str()),
            Some("overlayInfo")
        );
        win.dismiss_library_overlay_with_view("overlayInfo");
        assert_eq!(
            win.navigation_stack.current_controller_title(),
            Some("Album A")
        );

        win.backwards_navigation_action();
        assert_eq!(win.navigation_stack.current_controller_title(), None);
    }

    #[test]
    fn search_completions_prefix_cap_and_empty_handling() {
        let mut win = VlcLibraryWindow::new();
        win.library_titles = vec![
            "Alpha".into(),
            "alpine".into(),
            "Albatross".into(),
            "Always".into(),
            "Alligator".into(),
            "Almanac".into(),
            "Beta".into(),
        ];

        let (matches, idx) = win.search_completions("al", (0, 2));
        assert_eq!(idx, -1);
        assert_eq!(matches.len(), VLC_LIBRARY_SEARCH_MAX_MATCHING_TITLES);
        assert_eq!(
            matches,
            vec!["Alpha", "alpine", "Albatross", "Always", "Alligator"]
        );

        let (empty, idx2) = win.search_completions("al", (0, 0));
        assert!(empty.is_empty());
        assert_eq!(idx2, -1);
    }

    #[test]
    fn embedded_video_appearance_and_deferred_loading_overlay() {
        let mut win = VlcLibraryWindow::new();
        win.awake_from_nib();
        win.player = PlayerSnapshot {
            player_state: VlcPlayerState::Playing,
            play_queue_count: 2,
            video_tracks_enabled: true,
            selected_video_track_selected: true,
            audio_tracks_enabled: true,
            selected_audio_track_selected: true,
            video_track_count: 1,
            audio_track_count: 1,
            current_media_is_audio_only: false,
        };
        win.configure_artwork_button_live_video_view();
        assert!(win.acquired_video_view);

        win.enable_video_playback_appearance();
        assert!(win.embedded_video_playback_active());
        assert_eq!(win.appearance, WindowAppearance::DarkAqua);
        assert!(!win.acquired_video_view);
        assert!(win.controls_bar_hidden);

        // Requesting loading overlay while video is active defers presentation.
        win.show_loading_overlay();
        assert!(win.present_loading_overlay_on_video_playback_hide);
        assert!(!win.loading_overlay_active);

        win.disable_video_playback_appearance();
        assert!(!win.embedded_video_playback_active());
        assert_eq!(win.appearance, WindowAppearance::Default);
        assert!(!win.controls_bar_hidden);
        assert!(win.loading_overlay_active);
    }

    #[test]
    fn mouse_moved_and_space_hotkey_routing() {
        let mut win = VlcLibraryWindow::new();
        win.awake_from_nib();
        win.main_video_mode_enabled = true;
        win.video_view_rect = Rect {
            x: 10.0,
            y: 20.0,
            width: 300.0,
            height: 200.0,
        };
        win.commands.clear();

        win.mouse_moved(Point { x: 50.0, y: 50.0 });
        assert!(matches!(
            win.commands.last(),
            Some(LibraryWindowCommand::PostNotification { name, from_self: true })
            if name == VLC_VIDEO_WINDOW_SHOULD_SHOW_FULLSCREEN_CONTROLLER
        ));

        win.commands.clear();
        win.search_field_is_first_responder = false;
        win.key_down(K_VK_SPACE, false, true);
        assert!(matches!(
            win.commands.as_slice(),
            [LibraryWindowCommand::HandleHotkeySpace]
        ));
    }
}
