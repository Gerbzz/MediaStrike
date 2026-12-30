//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/audio-library/VLCLibraryMusicViewController.h`
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream author: Claudio Cambra <developer@claudiocambra.com>
//! Upstream license: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)
//!
//! Declares the `VLCLibraryMusicViewController` interface, a subclass of
//! `VLCLibrarySearchOverviewController` that presents the macOS Music library
//! overview carousels (`Recently added`, `Recently played`, `Favorites`,
//! `Most played`, `Playlists`, `Genres`), scoped audio search overlay, and
//! empty-library placeholder state via `presentMusicView`.

use std::fmt;

use crate::prelude::*;

/// Square width/height constraint (in points) applied to the placeholder image
/// view in `VLCLibraryMusicViewController`.
pub const VLC_LIBRARY_MUSIC_PLACEHOLDER_IMAGE_SIZE_PT: f64 = 149.0;

/// Localized fallback placeholder message shown when all music carousels have
/// finished loading and contain no visible items.
pub const VLC_LIBRARY_MUSIC_EMPTY_PLACEHOLDER_MESSAGE: &str =
    "Your music will appear here.\nGo to the Browse section to add music you love.";

/// Bitflags mirroring `VLCLibraryWindowToolbarDisplayFlags` from
/// `modules/gui/macosx/library/VLCLibraryWindowToolbarDelegate.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VLCLibraryWindowToolbarDisplayFlags(pub u32);

impl VLCLibraryWindowToolbarDisplayFlags {
    pub const NONE: Self = Self(0);
    pub const NAVIGATION_BUTTONS: Self = Self(1 << 0);
    pub const TOGGLE_VIEW_MODE_SEGMENT_BUTTON: Self = Self(1 << 1);
    pub const SORT_ORDER_BUTTON: Self = Self(1 << 2);
    pub const LIBRARY_SEARCH_BAR: Self = Self(1 << 3);
    pub const CLEAR_HISTORY_BUTTON: Self = Self(1 << 4);
    pub const BACK_BUTTON: Self = Self(1 << 5);

    /// Returns `true` if all bits in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    /// Returns the bitwise union of two flag sets.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// View mode segment mirroring `VLCLibraryViewModeSegment`.
#[repr(usize)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCLibraryViewModeSegment {
    #[default]
    List = 0,
    Grid = 1,
}

/// Search scope provider kind passed to `VLCLibrarySearchViewController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCLibrarySearchScope {
    #[default]
    Audio,
    Video,
    All,
}

/// Layout constraint tuple `(width, height)` for the placeholder image view.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcLayoutSizeConstraints {
    pub width: f64,
    pub height: f64,
}

impl Default for VlcLayoutSizeConstraints {
    fn default() -> Self {
        Self {
            width: VLC_LIBRARY_MUSIC_PLACEHOLDER_IMAGE_SIZE_PT,
            height: VLC_LIBRARY_MUSIC_PLACEHOLDER_IMAGE_SIZE_PT,
        }
    }
}

/// Categories of carousels hosted in the music overview scroll stack.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VLCLibraryMusicCarouselKind {
    RecentlyAdded,
    RecentlyPlayed,
    Favorites,
    MostPlayed,
    Playlists,
    Genres,
}

impl VLCLibraryMusicCarouselKind {
    /// Human-readable section title matching `VLCLibraryMusicViewController.m`.
    pub const fn title(self) -> &'static str {
        match self {
            Self::RecentlyAdded => "Recently added",
            Self::RecentlyPlayed => "Recently played",
            Self::Favorites => "Favorites",
            Self::MostPlayed => "Most played",
            Self::Playlists => "Playlists",
            Self::Genres => "Genres",
        }
    }
}

/// State of an individual carousel container hosted inside `VLCLibraryMusicViewController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibraryMusicCarouselState {
    pub kind: VLCLibraryMusicCarouselKind,
    pub number_of_rows: usize,
    pub compact_style: bool,
    pub connected: bool,
    pub has_loaded_items: bool,
    pub hidden: bool,
    pub item_count: usize,
}

impl VLCLibraryMusicCarouselState {
    /// Creates a new carousel slot initialized to hidden/unloaded state.
    pub const fn new(
        kind: VLCLibraryMusicCarouselKind,
        number_of_rows: usize,
        compact_style: bool,
    ) -> Self {
        Self {
            kind,
            number_of_rows,
            compact_style,
            connected: false,
            has_loaded_items: false,
            hidden: true,
            item_count: 0,
        }
    }

    /// Updates loaded state and visibility from a collection reload.
    pub fn apply_item_count(&mut self, item_count: usize) {
        self.item_count = item_count;
        self.has_loaded_items = true;
        self.hidden = item_count == 0;
    }
}

/// Active presentation target inside `VLCLibraryWindow`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub enum VLCLibraryTargetPresentation {
    #[default]
    None,
    MusicOverviewPage,
    Placeholder {
        message: String,
    },
    SearchOverlay,
}

/// Pure-Rust representation of `VLCLibraryWindow` state observed by
/// `VLCLibraryMusicViewController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibraryMusicWindowContext {
    pub window_id: u64,
    pub is_active_segment_music: bool,
    pub embedded_video_playback_active: bool,
    pub target_presentation: VLCLibraryTargetPresentation,
    pub toolbar_update_count: u64,
}

impl Default for VLCLibraryMusicWindowContext {
    fn default() -> Self {
        Self {
            window_id: 1,
            is_active_segment_music: true,
            embedded_video_playback_active: false,
            target_presentation: VLCLibraryTargetPresentation::None,
            toolbar_update_count: 0,
        }
    }
}

impl VLCLibraryMusicWindowContext {
    pub fn new(window_id: u64) -> Self {
        Self {
            window_id,
            ..Self::default()
        }
    }
}

/// Scoped search controller produced by `-[VLCLibraryMusicViewController newSearchViewController]`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibraryMusicSearchViewController {
    pub window_id: u64,
    pub scope: VLCLibrarySearchScope,
    pub query: String,
}

impl VLCLibraryMusicSearchViewController {
    pub fn new(window_id: u64, scope: VLCLibrarySearchScope) -> Self {
        Self {
            window_id,
            scope,
            query: String::new(),
        }
    }
}

/// Pure-Rust trait mirroring `@protocol VLCLibraryDynamicToolbarFlagsCapable`.
pub trait VLCLibraryDynamicToolbarFlagsCapable {
    fn toolbar_display_flags(&self) -> VLCLibraryWindowToolbarDisplayFlags;
}

/// Pure-Rust trait mirroring `@protocol VLCLibraryDynamicViewModeCapable`.
pub trait VLCLibraryDynamicViewModeCapable {
    fn view_mode(&self) -> VLCLibraryViewModeSegment;
    fn set_view_mode(&mut self, view_mode: VLCLibraryViewModeSegment);
}

/// Pure-Rust trait mirroring the superclass interface declared in
/// `VLCLibrarySearchOverviewController.h`.
pub trait VLCLibrarySearchOverviewControlling {
    fn is_showing_search_overlay(&self) -> bool;
    fn present_overview(&mut self);
    fn dismiss_search(&mut self);
    fn present_overview_content(&mut self);
    fn new_search_view_controller(&self) -> VLCLibraryMusicSearchViewController;
}

/// Pure-Rust port of `@interface VLCLibraryMusicViewController : VLCLibrarySearchOverviewController`.
///
/// Declared in `modules/gui/macosx/library/audio-library/VLCLibraryMusicViewController.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryMusicViewController {
    library_window: VLCLibraryMusicWindowContext,
    connected: bool,
    showing_search_overlay: bool,
    view_mode: VLCLibraryViewModeSegment,
    placeholder_image_view_size_constraints: VlcLayoutSizeConstraints,
    carousels: Vec<VLCLibraryMusicCarouselState>,
    active_search_controller: Option<VLCLibraryMusicSearchViewController>,
}

impl fmt::Display for VLCLibraryMusicViewController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "VLCLibraryMusicViewController(window={}, connected={}, search_overlay={})",
            self.library_window.window_id, self.connected, self.showing_search_overlay
        )
    }
}

impl VLCLibraryMusicViewController {
    /// Mirrors `-[VLCLibraryMusicViewController initWithLibraryWindow:]`.
    pub fn init_with_library_window(library_window: VLCLibraryMusicWindowContext) -> Self {
        let carousels = vec![
            VLCLibraryMusicCarouselState::new(VLCLibraryMusicCarouselKind::RecentlyAdded, 2, false),
            VLCLibraryMusicCarouselState::new(
                VLCLibraryMusicCarouselKind::RecentlyPlayed,
                1,
                false,
            ),
            VLCLibraryMusicCarouselState::new(VLCLibraryMusicCarouselKind::Favorites, 3, true),
            VLCLibraryMusicCarouselState::new(VLCLibraryMusicCarouselKind::MostPlayed, 1, false),
            VLCLibraryMusicCarouselState::new(VLCLibraryMusicCarouselKind::Playlists, 1, false),
            VLCLibraryMusicCarouselState::new(VLCLibraryMusicCarouselKind::Genres, 3, true),
        ];

        Self {
            library_window,
            connected: false,
            showing_search_overlay: false,
            view_mode: VLCLibraryViewModeSegment::List,
            placeholder_image_view_size_constraints: VlcLayoutSizeConstraints::default(),
            carousels,
            active_search_controller: None,
        }
    }

    /// Mirrors `-[VLCLibraryMusicViewController presentMusicView]`.
    ///
    /// Connects to library model notifications if not already connected and
    /// embedded video playback is inactive, then presents the overview.
    pub fn present_music_view(&mut self) {
        if !self.connected && !self.library_window.embedded_video_playback_active {
            self.connect();
        }
        self.present_overview();
    }

    /// Mirrors `-[VLCLibraryAbstractMediaLibrarySegmentViewController connect]`.
    pub fn connect(&mut self) {
        self.connected = true;
        for carousel in &mut self.carousels {
            carousel.connected = true;
        }
    }

    /// Mirrors `-[VLCLibraryAbstractMediaLibrarySegmentViewController disconnect]`.
    pub fn disconnect(&mut self) {
        self.connected = false;
        for carousel in &mut self.carousels {
            carousel.connected = false;
        }
    }

    /// Returns whether the controller is connected to library model notifications.
    pub const fn connected(&self) -> bool {
        self.connected
    }

    /// Returns the placeholder image size constraints (`149.0 x 149.0`).
    pub const fn placeholder_image_view_size_constraints(&self) -> VlcLayoutSizeConstraints {
        self.placeholder_image_view_size_constraints
    }

    /// Returns the immutable `VLCLibraryWindow` context.
    pub const fn library_window(&self) -> &VLCLibraryMusicWindowContext {
        &self.library_window
    }

    /// Returns a mutable reference to the `VLCLibraryWindow` context.
    pub fn library_window_mut(&mut self) -> &mut VLCLibraryMusicWindowContext {
        &mut self.library_window
    }

    /// Returns the carousel states managed by the music view controller.
    pub fn carousels(&self) -> &[VLCLibraryMusicCarouselState] {
        &self.carousels
    }

    /// Updates a specific carousel's item count and invokes `carouselItemsChanged:`
    /// handling to refresh the overview content when appropriate.
    pub fn update_carousel_items(
        &mut self,
        kind: VLCLibraryMusicCarouselKind,
        item_count: usize,
    ) -> VlcResult<()> {
        let carousel = self
            .carousels
            .iter_mut()
            .find(|c| c.kind == kind)
            .ok_or_else(|| VlcError::NotFound(format!("carousel {:?} not registered", kind)))?;
        carousel.apply_item_count(item_count);
        self.carousel_items_changed();
        Ok(())
    }

    /// Mirrors `-[VLCLibraryMusicViewController carouselItemsChanged:]`.
    pub fn carousel_items_changed(&mut self) {
        if self.library_window.is_active_segment_music
            && !self.library_window.embedded_video_playback_active
            && !self.showing_search_overlay
        {
            self.present_overview_content();
        }
    }

    /// Activates the search overlay with a scoped audio search controller.
    pub fn show_search_overlay(&mut self, query: impl Into<String>) {
        let mut search = self.new_search_view_controller();
        search.query = query.into();
        self.active_search_controller = Some(search);
        self.showing_search_overlay = true;
        self.library_window.target_presentation = VLCLibraryTargetPresentation::SearchOverlay;
        self.library_window.toolbar_update_count =
            self.library_window.toolbar_update_count.saturating_add(1);
    }

    /// Returns the active scoped search controller, if the search overlay is open.
    pub const fn active_search_controller(&self) -> Option<&VLCLibraryMusicSearchViewController> {
        self.active_search_controller.as_ref()
    }
}

impl VLCLibrarySearchOverviewControlling for VLCLibraryMusicViewController {
    fn is_showing_search_overlay(&self) -> bool {
        self.showing_search_overlay
    }

    fn present_overview(&mut self) {
        if self.showing_search_overlay {
            self.library_window.target_presentation = VLCLibraryTargetPresentation::SearchOverlay;
        } else {
            self.present_overview_content();
        }
    }

    fn dismiss_search(&mut self) {
        if self.showing_search_overlay {
            self.showing_search_overlay = false;
            self.active_search_controller = None;
            self.library_window.toolbar_update_count =
                self.library_window.toolbar_update_count.saturating_add(1);
            self.present_overview_content();
        }
    }

    fn present_overview_content(&mut self) {
        let show_placeholder = self
            .carousels
            .iter()
            .all(|carousel| carousel.has_loaded_items && carousel.hidden);

        if show_placeholder {
            let needs_placeholder = !matches!(
                self.library_window.target_presentation,
                VLCLibraryTargetPresentation::Placeholder { .. }
            );
            if needs_placeholder {
                self.library_window.target_presentation =
                    VLCLibraryTargetPresentation::Placeholder {
                        message: VLC_LIBRARY_MUSIC_EMPTY_PLACEHOLDER_MESSAGE.to_string(),
                    };
            }
        } else if self.library_window.target_presentation
            != VLCLibraryTargetPresentation::MusicOverviewPage
        {
            self.library_window.target_presentation =
                VLCLibraryTargetPresentation::MusicOverviewPage;
        }
    }

    fn new_search_view_controller(&self) -> VLCLibraryMusicSearchViewController {
        VLCLibraryMusicSearchViewController::new(
            self.library_window.window_id,
            VLCLibrarySearchScope::Audio,
        )
    }
}

impl VLCLibraryDynamicToolbarFlagsCapable for VLCLibraryMusicViewController {
    fn toolbar_display_flags(&self) -> VLCLibraryWindowToolbarDisplayFlags {
        let base = VLCLibraryWindowToolbarDisplayFlags::NAVIGATION_BUTTONS
            .union(VLCLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR);
        if self.showing_search_overlay {
            base.union(VLCLibraryWindowToolbarDisplayFlags::TOGGLE_VIEW_MODE_SEGMENT_BUTTON)
                .union(VLCLibraryWindowToolbarDisplayFlags::SORT_ORDER_BUTTON)
                .union(VLCLibraryWindowToolbarDisplayFlags::BACK_BUTTON)
        } else {
            base
        }
    }
}

impl VLCLibraryDynamicViewModeCapable for VLCLibraryMusicViewController {
    fn view_mode(&self) -> VLCLibraryViewModeSegment {
        self.view_mode
    }

    fn set_view_mode(&mut self, view_mode: VLCLibraryViewModeSegment) {
        self.view_mode = view_mode;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_sets_placeholder_constraints_and_six_carousels() {
        let window = VLCLibraryMusicWindowContext::new(7);
        let controller = VLCLibraryMusicViewController::init_with_library_window(window);

        assert!(!controller.connected());
        assert!(!controller.is_showing_search_overlay());
        assert_eq!(
            controller.placeholder_image_view_size_constraints(),
            VlcLayoutSizeConstraints {
                width: 149.0,
                height: 149.0,
            }
        );
        assert_eq!(controller.carousels().len(), 6);
        assert_eq!(
            controller.carousels()[0].kind.title(),
            "Recently added"
        );
        assert_eq!(controller.carousels()[0].number_of_rows, 2);
        assert!(controller.carousels()[2].compact_style);
        assert_eq!(controller.carousels()[2].number_of_rows, 3);
    }

    #[test]
    fn present_music_view_connects_unless_embedded_video_is_active() {
        let mut embedded_ctx = VLCLibraryMusicWindowContext::new(1);
        embedded_ctx.embedded_video_playback_active = true;
        let mut embedded_ctrl =
            VLCLibraryMusicViewController::init_with_library_window(embedded_ctx);

        embedded_ctrl.present_music_view();
        assert!(!embedded_ctrl.connected());

        let mut normal_ctrl = VLCLibraryMusicViewController::init_with_library_window(
            VLCLibraryMusicWindowContext::new(2),
        );
        normal_ctrl.present_music_view();
        assert!(normal_ctrl.connected());
        assert!(normal_ctrl.carousels().iter().all(|c| c.connected));
        assert_eq!(
            normal_ctrl.library_window().target_presentation,
            VLCLibraryTargetPresentation::MusicOverviewPage
        );

        normal_ctrl.disconnect();
        assert!(!normal_ctrl.connected());
        assert!(normal_ctrl.carousels().iter().all(|c| !c.connected));
    }

    #[test]
    fn overview_content_switches_between_placeholder_and_music_page() {
        let mut controller = VLCLibraryMusicViewController::init_with_library_window(
            VLCLibraryMusicWindowContext::new(10),
        );
        controller.present_music_view();

        let kinds = [
            VLCLibraryMusicCarouselKind::RecentlyAdded,
            VLCLibraryMusicCarouselKind::RecentlyPlayed,
            VLCLibraryMusicCarouselKind::Favorites,
            VLCLibraryMusicCarouselKind::MostPlayed,
            VLCLibraryMusicCarouselKind::Playlists,
            VLCLibraryMusicCarouselKind::Genres,
        ];
        for kind in kinds {
            controller
                .update_carousel_items(kind, 0)
                .expect("known carousel should update");
        }

        assert_eq!(
            controller.library_window().target_presentation,
            VLCLibraryTargetPresentation::Placeholder {
                message: VLC_LIBRARY_MUSIC_EMPTY_PLACEHOLDER_MESSAGE.to_string(),
            }
        );

        controller
            .update_carousel_items(VLCLibraryMusicCarouselKind::RecentlyAdded, 4)
            .expect("recently added carousel should update");
        assert_eq!(
            controller.library_window().target_presentation,
            VLCLibraryTargetPresentation::MusicOverviewPage
        );
    }

    #[test]
    fn search_overlay_updates_toolbar_flags_and_dismisses_cleanly() {
        let mut controller = VLCLibraryMusicViewController::init_with_library_window(
            VLCLibraryMusicWindowContext::new(5),
        );
        controller.present_music_view();

        let idle_flags = controller.toolbar_display_flags();
        assert!(idle_flags.contains(VLCLibraryWindowToolbarDisplayFlags::LIBRARY_SEARCH_BAR));
        assert!(!idle_flags.contains(VLCLibraryWindowToolbarDisplayFlags::BACK_BUTTON));

        controller.show_search_overlay("Miles Davis");
        assert!(controller.is_showing_search_overlay());
        assert_eq!(
            controller.active_search_controller().map(|s| s.scope),
            Some(VLCLibrarySearchScope::Audio)
        );
        assert!(
            controller
                .toolbar_display_flags()
                .contains(VLCLibraryWindowToolbarDisplayFlags::BACK_BUTTON)
        );

        controller.set_view_mode(VLCLibraryViewModeSegment::Grid);
        assert_eq!(controller.view_mode(), VLCLibraryViewModeSegment::Grid);

        controller.dismiss_search();
        assert!(!controller.is_showing_search_overlay());
        assert!(controller.active_search_controller().is_none());
        assert_eq!(
            controller.library_window().target_presentation,
            VLCLibraryTargetPresentation::MusicOverviewPage
        );
    }
}
