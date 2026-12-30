//! Pure-Rust port of `modules/gui/macosx/windows/controlsbar/VLCVideoPopoverController.m`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Original author: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream provenance: GPL-2.0-or-later (compatible with MediaStrike's
//! LGPL-2.1-or-later / GPL-2.0-or-later VLC port).
//!
//! Implements the macOS controls-bar video settings popover controller state
//! machine: video track selection, window scaling / zoom presets, aspect ratio
//! & crop selection (including custom geometry triggers), aspect-ratio locking,
//! deinterlacing, post-processing, fullscreen display selection, collapsible
//! advanced rows, and snapshot dispatch.

use std::collections::HashMap;

use crate::prelude::*;

/// Window zoom scale presets corresponding to `Half`, `Normal`, and `Double`.
pub const WINDOW_SIZE_SCALES: [f32; 3] = [0.5, 1.0, 2.0];

/// Segment index of the `Fit` ("Fit to Screen") action in the window-size
/// segmented control (`ARRAY_SIZE(WindowSizeScales)`).
pub const WINDOW_SIZE_FIT_SEGMENT: usize = WINDOW_SIZE_SCALES.len();

/// VLC variable controlling macOS native fullscreen mode.
pub const VAR_MACOSX_NATIVE_FULLSCREEN_MODE: &str = "macosx-nativefullscreenmode";
/// VLC vout variable controlling video aspect ratio.
pub const VAR_ASPECT_RATIO: &str = "aspect-ratio";
/// VLC vout variable controlling video crop geometry.
pub const VAR_CROP: &str = "crop";
/// VLC vout variable enabling or disabling deinterlacing.
pub const VAR_DEINTERLACE: &str = "deinterlace";
/// VLC vout variable selecting the deinterlace algorithm.
pub const VAR_DEINTERLACE_MODE: &str = "deinterlace-mode";
/// VLC vout variable controlling window zoom scale factor.
pub const VAR_ZOOM: &str = "zoom";

/// Localized UI label strings used by `VLCVideoPopoverController`.
pub mod labels {
    pub const VIDEO_TRACK: &str = "Video Track";
    pub const WINDOW_SIZE: &str = "Window Size";
    pub const ASPECT_RATIO: &str = "Aspect Ratio";
    pub const CROP: &str = "Crop";
    pub const ADVANCED_OPTIONS: &str = "Advanced Options";
    pub const DEINTERLACE: &str = "Deinterlace";
    pub const DEINTERLACE_MODE: &str = "Deinterlace Mode";
    pub const POST_PROCESSING: &str = "Post-Processing";
    pub const FULLSCREEN_DISPLAY: &str = "Fullscreen Display";

    pub const SIZE_HALF: &str = "Half";
    pub const SIZE_NORMAL: &str = "Normal";
    pub const SIZE_DOUBLE: &str = "Double";
    pub const SIZE_FIT: &str = "Fit";
    pub const SIZE_FIT_TOOLTIP: &str = "Fit to Screen";

    pub const LOCK_ASPECT_RATIO: &str = "Lock Aspect Ratio";
    pub const TAKE_SNAPSHOT: &str = "Take Snapshot";

    pub const NO_VIDEO_TRACKS: &str = "No video tracks";
    pub const OFF: &str = "Off";
    pub const CUSTOM_ELLIPSIS: &str = "Custom…";
    pub const UNAVAILABLE: &str = "Unavailable";
}

/// Metadata describing a video elementary stream track (`VLCTrackMetaData`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcVideoTrackMetaData {
    pub id: String,
    pub name: String,
    pub codec: VlcFourcc,
    pub codec_description: String,
    pub selected: bool,
    pub category: EsCategory,
}

impl VlcVideoTrackMetaData {
    /// Creates a video track metadata record.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        codec: VlcFourcc,
        codec_description: impl Into<String>,
        selected: bool,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            codec,
            codec_description: codec_description.into(),
            selected,
            category: EsCategory::Video,
        }
    }
}

/// Object associated with a popup menu item (`NSMenuItem.representedObject`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PopUpRepresentedObject {
    /// A video track item in the track selector popup.
    Track(VlcVideoTrackMetaData),
    /// A menu option carrying an AppKit selector/action identifier.
    MenuAction {
        action: String,
        target: Option<String>,
    },
}

/// Pure-Rust representation of an `NSMenuItem` inside a popup menu.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PopUpMenuItem {
    pub title: String,
    pub subtitle: Option<String>,
    pub enabled: bool,
    pub selected: bool,
    pub hidden: bool,
    pub is_separator: bool,
    pub represented_object: Option<PopUpRepresentedObject>,
}

impl PopUpMenuItem {
    /// Creates a standard menu item with title and optional represented object.
    pub fn new(
        title: impl Into<String>,
        represented_object: Option<PopUpRepresentedObject>,
    ) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            enabled: true,
            selected: false,
            hidden: false,
            is_separator: false,
            represented_object,
        }
    }

    /// Creates a menu separator item (`NSMenuItem.separatorItem`).
    pub fn separator() -> Self {
        Self {
            title: String::new(),
            subtitle: None,
            enabled: false,
            selected: false,
            hidden: false,
            is_separator: true,
            represented_object: None,
        }
    }

    /// Creates an option item with an action selector name.
    pub fn option(
        title: impl Into<String>,
        action: impl Into<String>,
        enabled: bool,
        selected: bool,
    ) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            enabled,
            selected,
            hidden: false,
            is_separator: false,
            represented_object: Some(PopUpRepresentedObject::MenuAction {
                action: action.into(),
                target: None,
            }),
        }
    }
}

/// State model for an AppKit `NSPopUpButton`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PopUpButtonState {
    pub accessibility_label: String,
    pub enabled: bool,
    pub items: Vec<PopUpMenuItem>,
    pub selected_index: Option<usize>,
}

impl PopUpButtonState {
    /// Initializes a popup button bound to a label's string value.
    pub fn with_label(label: impl Into<String>) -> Self {
        Self {
            accessibility_label: label.into(),
            enabled: false,
            items: Vec::new(),
            selected_index: None,
        }
    }

    /// Removes all items and clears the selection.
    pub fn remove_all_items(&mut self) {
        self.items.clear();
        self.selected_index = None;
    }

    /// Appends an item with a title and no represented object, returning its index.
    pub fn add_item_with_title(&mut self, title: impl Into<String>) -> usize {
        self.add_item(title, None)
    }

    /// Appends an item with a title and optional represented object, returning its index.
    pub fn add_item(
        &mut self,
        title: impl Into<String>,
        represented_object: Option<PopUpRepresentedObject>,
    ) -> usize {
        let idx = self.items.len();
        self.items.push(PopUpMenuItem::new(title, represented_object));
        idx
    }

    /// Appends a separator item to the popup menu.
    pub fn add_separator(&mut self) -> usize {
        let idx = self.items.len();
        self.items.push(PopUpMenuItem::separator());
        idx
    }

    /// Selects the item at `index` if it exists.
    pub fn select_item(&mut self, index: Option<usize>) {
        self.selected_index = index.filter(|&i| i < self.items.len());
    }

    /// Returns the currently selected menu item, if any.
    pub fn selected_item(&self) -> Option<&PopUpMenuItem> {
        self.selected_index.and_then(|idx| self.items.get(idx))
    }

    /// Returns the number of menu items (including separators).
    pub fn item_count(&self) -> usize {
        self.items.len()
    }
}

/// State model for an AppKit `NSSegmentedControl`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SegmentedControlState {
    pub labels: Vec<String>,
    pub tooltips: Vec<Option<String>>,
    pub accessibility_label: String,
    pub enabled: bool,
    pub selected_segment: Option<usize>,
}

impl SegmentedControlState {
    /// Creates a segmented control with the given segment labels.
    pub fn new(labels: Vec<&str>, accessibility_label: impl Into<String>) -> Self {
        let len = labels.len();
        Self {
            labels: labels.into_iter().map(str::to_string).collect(),
            tooltips: vec![None; len],
            accessibility_label: accessibility_label.into(),
            enabled: false,
            selected_segment: None,
        }
    }

    /// Sets the tooltip for a segment index if in bounds.
    pub fn set_tooltip(&mut self, tooltip: impl Into<String>, segment: usize) {
        if let Some(slot) = self.tooltips.get_mut(segment) {
            *slot = Some(tooltip.into());
        }
    }
}

/// State model for an AppKit `NSButton` (disclosure toggle, checkbox, push button).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ButtonState {
    pub title: String,
    pub accessibility_label: String,
    pub accessibility_expanded: bool,
    pub enabled: bool,
    pub is_on: bool,
}

impl ButtonState {
    /// Creates a button state with title and optional accessibility label.
    pub fn new(title: impl Into<String>, accessibility_label: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            accessibility_label: accessibility_label.into(),
            accessibility_expanded: false,
            enabled: true,
            is_on: false,
        }
    }
}

/// Identifies each row in the video popover's `NSGridView` layout.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoPopoverRowKind {
    Track,
    WindowSize,
    AspectRatio,
    Crop,
    AdvancedDisclosure,
    LockAspectRatio,
    Deinterlace,
    DeinterlaceMode,
    PostProcessing,
    FullscreenDisplay,
}

/// Layout visibility state for a single row in the popover grid.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GridRowState {
    pub kind: VideoPopoverRowKind,
    pub label: Option<&'static str>,
    pub hidden: bool,
    pub merged: bool,
}

/// Identifies one of the option popup controls handled by `selectOption:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoOptionPopUp {
    AspectRatio,
    Crop,
    Deinterlace,
    DeinterlaceMode,
    PostProcessing,
    FullscreenDisplay,
}

/// Identifies a geometry popup control handled by `selectGeometry:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GeometryPopUp {
    AspectRatio,
    Crop,
}

impl GeometryPopUp {
    /// Returns the VLC vout variable name associated with this geometry popup.
    pub const fn variable_name(self) -> &'static str {
        match self {
            Self::AspectRatio => VAR_ASPECT_RATIO,
            Self::Crop => VAR_CROP,
        }
    }
}

/// Abstract runtime interface bridging `VLCVideoPopoverController` to
/// `VLCPlayerController`, `VLCMainMenu`, `vout_thread_t`, and `NSWindow`.
pub trait VideoPopoverBackend {
    /// Queries a boolean VLC config/object variable (`var_InheritBool`).
    fn inherit_bool(&self, var_name: &str) -> bool;

    /// Returns whether a `vout_thread_t` is currently available.
    fn has_video_output(&self) -> bool;

    /// Reads a non-empty string variable on the active `vout_thread_t`
    /// (`var_GetNonEmptyString`).
    fn vout_get_non_empty_string(&self, var_name: &str) -> Option<String>;

    /// Sets a float variable on the active `vout_thread_t` (`var_SetFloat`).
    fn vout_set_float(&mut self, var_name: &str, value: f32) -> VlcResult<()>;

    /// Returns whether `playerController.currentMedia != nil`.
    fn has_current_media(&self) -> bool;

    /// Returns whether `playerController.activeVideoPlayback` is true.
    fn active_video_playback(&self) -> bool;

    /// Returns the list of available video tracks (`playerController.videoTracks`).
    fn video_tracks(&self) -> Vec<VlcVideoTrackMetaData>;

    /// Selects a single video track exclusively.
    fn select_track_exclusively(&mut self, track: &VlcVideoTrackMetaData) -> VlcResult<()>;

    /// Unselects all tracks in the given elementary stream category.
    fn unselect_tracks_from_category(&mut self, category: EsCategory) -> VlcResult<()>;

    /// Returns whether aspect ratio is locked on `playerController`.
    fn aspect_ratio_is_locked(&self) -> bool;

    /// Updates `playerController.aspectRatioIsLocked`.
    fn set_aspect_ratio_locked(&mut self, locked: bool) -> VlcResult<()>;

    /// Queries menu choices for a video output variable (`[menu choicesForVideoOutput:vout variable:]`).
    fn choices_for_video_output(&self, variable: &str) -> Vec<PopUpMenuItem>;

    /// Returns post-processing menu items (`menu.postprocessingMenu.itemArray`).
    fn postprocessing_menu_items(&self) -> Vec<PopUpMenuItem>;

    /// Returns fullscreen display choices (`[menu fullscreenDisplayChoices]`).
    fn fullscreen_display_choices(&self) -> Vec<PopUpMenuItem>;

    /// Returns whether the popover anchor belongs to a valid window (`self.anchor.window != nil`).
    fn has_anchor_window(&self) -> bool;

    /// Invokes `[window performZoom:sender]`.
    fn perform_window_zoom(&mut self) -> VlcResult<()>;

    /// Dispatches a menu item's selector action (`[NSApp sendAction:to:from:]`).
    fn send_menu_action(&mut self, action: &str, title: &str) -> VlcResult<()>;

    /// Opens the custom geometry dialog for `"aspect-ratio"` or `"crop"`.
    fn show_custom_video_geometry(&mut self, variable: &str) -> VlcResult<()>;

    /// Triggers `[self.playerController takeSnapshot]`.
    fn take_snapshot(&mut self) -> VlcResult<()>;
}

/// Pure-Rust port of `VLCVideoPopoverController`.
#[derive(Debug, Clone)]
pub struct VlcVideoPopoverController {
    pub track_popup: PopUpButtonState,
    pub window_size: SegmentedControlState,
    pub aspect_ratio: PopUpButtonState,
    pub crop: PopUpButtonState,
    pub advanced: ButtonState,
    pub lock_aspect_ratio: ButtonState,
    pub deinterlace: PopUpButtonState,
    pub deinterlace_mode: PopUpButtonState,
    pub post_processing: PopUpButtonState,
    pub fullscreen_display: PopUpButtonState,
    pub snapshot: ButtonState,
    pub grid_rows: Vec<GridRowState>,
    pub advanced_row: usize,
    pub popover_visible: bool,
    pub fitting_size_updates: u32,
}

impl VlcVideoPopoverController {
    /// Constructs and initializes the popover controller layout (`loadView`).
    pub fn load_view(native_fullscreen_mode: bool) -> Self {
        let track_popup = PopUpButtonState::with_label(labels::VIDEO_TRACK);

        let mut window_size = SegmentedControlState::new(
            vec![
                labels::SIZE_HALF,
                labels::SIZE_NORMAL,
                labels::SIZE_DOUBLE,
                labels::SIZE_FIT,
            ],
            labels::WINDOW_SIZE,
        );
        window_size.set_tooltip(labels::SIZE_FIT_TOOLTIP, WINDOW_SIZE_FIT_SEGMENT);

        let aspect_ratio = PopUpButtonState::with_label(labels::ASPECT_RATIO);
        let crop = PopUpButtonState::with_label(labels::CROP);

        let advanced = ButtonState::new("", labels::ADVANCED_OPTIONS);
        let lock_aspect_ratio = ButtonState::new(labels::LOCK_ASPECT_RATIO, labels::LOCK_ASPECT_RATIO);
        let deinterlace = PopUpButtonState::with_label(labels::DEINTERLACE);
        let deinterlace_mode = PopUpButtonState::with_label(labels::DEINTERLACE_MODE);
        let post_processing = PopUpButtonState::with_label(labels::POST_PROCESSING);
        let fullscreen_display = PopUpButtonState::with_label(labels::FULLSCREEN_DISPLAY);
        let snapshot = ButtonState::new(labels::TAKE_SNAPSHOT, labels::TAKE_SNAPSHOT);

        let grid_rows = vec![
            GridRowState {
                kind: VideoPopoverRowKind::Track,
                label: Some(labels::VIDEO_TRACK),
                hidden: false,
                merged: false,
            },
            GridRowState {
                kind: VideoPopoverRowKind::WindowSize,
                label: Some(labels::WINDOW_SIZE),
                hidden: false,
                merged: false,
            },
            GridRowState {
                kind: VideoPopoverRowKind::AspectRatio,
                label: Some(labels::ASPECT_RATIO),
                hidden: false,
                merged: false,
            },
            GridRowState {
                kind: VideoPopoverRowKind::Crop,
                label: Some(labels::CROP),
                hidden: false,
                merged: false,
            },
            GridRowState {
                kind: VideoPopoverRowKind::AdvancedDisclosure,
                label: Some(labels::ADVANCED_OPTIONS),
                hidden: false,
                merged: true,
            },
            GridRowState {
                kind: VideoPopoverRowKind::LockAspectRatio,
                label: None,
                hidden: false,
                merged: false,
            },
            GridRowState {
                kind: VideoPopoverRowKind::Deinterlace,
                label: Some(labels::DEINTERLACE),
                hidden: false,
                merged: false,
            },
            GridRowState {
                kind: VideoPopoverRowKind::DeinterlaceMode,
                label: Some(labels::DEINTERLACE_MODE),
                hidden: false,
                merged: false,
            },
            GridRowState {
                kind: VideoPopoverRowKind::PostProcessing,
                label: Some(labels::POST_PROCESSING),
                hidden: false,
                merged: false,
            },
            GridRowState {
                kind: VideoPopoverRowKind::FullscreenDisplay,
                label: Some(labels::FULLSCREEN_DISPLAY),
                hidden: false,
                merged: false,
            },
        ];

        let advanced_row = 4;
        let mut controller = Self {
            track_popup,
            window_size,
            aspect_ratio,
            crop,
            advanced,
            lock_aspect_ratio,
            deinterlace,
            deinterlace_mode,
            post_processing,
            fullscreen_display,
            snapshot,
            grid_rows,
            advanced_row,
            popover_visible: false,
            fitting_size_updates: 0,
        };
        controller.update_advanced_rows_with_can_choose(!native_fullscreen_mode);
        controller
    }

    /// Clears video option popups when the popover disappears (`viewDidDisappear`).
    ///
    /// Upstream keeps track/post-processing/fullscreen-display items, while
    /// removing items on `_aspectRatio`, `_crop`, `_deinterlace`, and
    /// `_deinterlaceMode` because those items retain references to the vout.
    pub fn view_did_disappear(&mut self) {
        self.popover_visible = false;
        self.aspect_ratio.remove_all_items();
        self.crop.remove_all_items();
        self.deinterlace.remove_all_items();
        self.deinterlace_mode.remove_all_items();
    }

    /// Returns whether fullscreen display selection is permitted (`canChooseFullscreenDisplay`).
    pub fn can_choose_fullscreen_display(&self, backend: &dyn VideoPopoverBackend) -> bool {
        !backend.inherit_bool(VAR_MACOSX_NATIVE_FULLSCREEN_MODE)
    }

    /// Updates visibility of the advanced option rows (`updateAdvancedRows`).
    pub fn update_advanced_rows(&mut self, backend: &dyn VideoPopoverBackend) {
        let can_choose = self.can_choose_fullscreen_display(backend);
        self.update_advanced_rows_with_can_choose(can_choose);
    }

    fn update_advanced_rows_with_can_choose(&mut self, can_choose_fullscreen_display: bool) {
        let expanded = self.advanced.is_on;
        for row in self.grid_rows.iter_mut().skip(self.advanced_row + 1) {
            row.hidden = !expanded;
        }
        if expanded && !can_choose_fullscreen_display {
            if let Some(row) = self
                .grid_rows
                .iter_mut()
                .find(|r| r.kind == VideoPopoverRowKind::FullscreenDisplay)
            {
                row.hidden = true;
            }
        }
        self.advanced.accessibility_expanded = expanded;
    }

    /// Toggles the advanced disclosure control and updates row visibility (`toggleAdvanced:`).
    pub fn toggle_advanced(&mut self, backend: &dyn VideoPopoverBackend) {
        self.advanced.is_on = !self.advanced.is_on;
        self.update_advanced_rows(backend);
        if self.popover_visible {
            self.fitting_size_updates = self.fitting_size_updates.saturating_add(1);
        }
    }

    /// Explicitly sets the advanced disclosure state and updates row visibility.
    pub fn set_advanced_expanded(&mut self, expanded: bool, backend: &dyn VideoPopoverBackend) {
        self.advanced.is_on = expanded;
        self.update_advanced_rows(backend);
        if self.popover_visible {
            self.fitting_size_updates = self.fitting_size_updates.saturating_add(1);
        }
    }

    /// Rebuilds the video track popup menu (`refreshVideoTracksWithVideo:`).
    pub fn refresh_video_tracks(&mut self, has_video: bool, backend: &dyn VideoPopoverBackend) {
        let tracks = backend.video_tracks();
        self.track_popup.remove_all_items();
        self.track_popup.enabled = has_video && !tracks.is_empty();

        if tracks.is_empty() {
            self.track_popup.add_item_with_title(labels::NO_VIDEO_TRACKS);
            return;
        }

        let off_idx = self.track_popup.add_item(labels::OFF, None);
        let mut selected = off_idx;

        for track in tracks {
            let is_selected = track.selected;
            let codec_desc = track.codec_description.clone();
            let title = track.name.clone();
            let idx = self
                .track_popup
                .add_item(title, Some(PopUpRepresentedObject::Track(track)));
            if !codec_desc.is_empty() {
                if let Some(item) = self.track_popup.items.get_mut(idx) {
                    item.subtitle = Some(codec_desc);
                }
            }
            if is_selected && selected == off_idx {
                selected = idx;
            }
        }

        self.track_popup.select_item(Some(selected));
    }

    /// Populates a popup button with menu options (`refreshOptions:popUp:currentTitle:custom:`).
    pub fn refresh_options_on_popup(
        popup: &mut PopUpButtonState,
        options: &[PopUpMenuItem],
        current_title: Option<&str>,
        custom: bool,
    ) {
        popup.remove_all_items();
        popup.enabled = !options.is_empty();

        let mut selected: Option<usize> = None;
        for option in options {
            let idx = popup.add_item(option.title.clone(), option.represented_object.clone());
            if let Some(item) = popup.items.get_mut(idx) {
                item.enabled = option.enabled;
                item.subtitle = option.subtitle.clone();
                item.selected = option.selected;
            }
            if option.selected {
                selected = Some(idx);
            }
        }

        if custom && popup.enabled {
            popup.add_separator();
            popup.add_item(labels::CUSTOM_ELLIPSIS, None);
        }

        if selected.is_none() {
            let fallback_title = current_title.unwrap_or(labels::UNAVAILABLE);
            let idx = popup.add_item(fallback_title, None);
            if let Some(item) = popup.items.get_mut(idx) {
                item.hidden = popup.enabled;
            }
            selected = Some(idx);
        }

        popup.select_item(selected);
    }

    /// Refreshes a popup driven by a vout variable (`refreshVideoOptions:variable:output:custom:`).
    fn refresh_video_options(
        popup: &mut PopUpButtonState,
        variable: &str,
        active_vout: bool,
        custom: bool,
        backend: &dyn VideoPopoverBackend,
    ) {
        let options = if active_vout {
            backend.choices_for_video_output(variable)
        } else {
            Vec::new()
        };
        let current_title = if active_vout && custom {
            backend.vout_get_non_empty_string(variable)
        } else {
            None
        };
        Self::refresh_options_on_popup(popup, &options, current_title.as_deref(), custom);
    }

    /// Refreshes all controls from the current player, vout, and menu state (`refresh`).
    pub fn refresh(&mut self, backend: &dyn VideoPopoverBackend) {
        let has_vout = backend.has_video_output();
        let active = backend.has_current_media() && backend.active_video_playback();
        let active_vout = active && has_vout;
        let enabled = active_vout;

        self.refresh_video_tracks(enabled, backend);
        self.window_size.enabled = enabled;
        self.lock_aspect_ratio.enabled = enabled;
        self.lock_aspect_ratio.is_on = backend.aspect_ratio_is_locked();
        self.snapshot.enabled = enabled;

        Self::refresh_video_options(&mut self.aspect_ratio, VAR_ASPECT_RATIO, active_vout, true, backend);
        Self::refresh_video_options(&mut self.crop, VAR_CROP, active_vout, true, backend);
        Self::refresh_video_options(&mut self.deinterlace, VAR_DEINTERLACE, active_vout, false, backend);
        Self::refresh_video_options(
            &mut self.deinterlace_mode,
            VAR_DEINTERLACE_MODE,
            active_vout,
            false,
            backend,
        );

        let postprocessing = if enabled {
            backend.postprocessing_menu_items()
        } else {
            Vec::new()
        };
        Self::refresh_options_on_popup(&mut self.post_processing, &postprocessing, None, false);

        let fullscreen_choices = if enabled && self.can_choose_fullscreen_display(backend) {
            backend.fullscreen_display_choices()
        } else {
            Vec::new()
        };
        Self::refresh_options_on_popup(
            &mut self.fullscreen_display,
            &fullscreen_choices,
            None,
            false,
        );

        self.update_advanced_rows(backend);
    }

    /// Handles user selection in `_trackPopup` (`selectTrack:`).
    pub fn select_track(&mut self, index: usize, backend: &mut dyn VideoPopoverBackend) -> VlcResult<()> {
        self.track_popup.select_item(Some(index));
        let track = self
            .track_popup
            .selected_item()
            .and_then(|item| match &item.represented_object {
                Some(PopUpRepresentedObject::Track(t)) => Some(t.clone()),
                _ => None,
            });
        match track {
            Some(t) => backend.select_track_exclusively(&t),
            None => backend.unselect_tracks_from_category(EsCategory::Video),
        }
    }

    /// Handles window size segment selection (`resizeWindow:`).
    pub fn resize_window(
        &mut self,
        segment: usize,
        backend: &mut dyn VideoPopoverBackend,
    ) -> VlcResult<()> {
        if !backend.has_anchor_window() || segment > WINDOW_SIZE_FIT_SEGMENT {
            return Ok(());
        }
        self.window_size.selected_segment = Some(segment);
        self.popover_visible = false;

        if segment == WINDOW_SIZE_FIT_SEGMENT {
            return backend.perform_window_zoom();
        }

        if backend.has_video_output() {
            backend.vout_set_float(VAR_ZOOM, WINDOW_SIZE_SCALES[segment])?;
        }
        Ok(())
    }

    /// Updates aspect ratio lock state (`lockAspectRatio:`).
    pub fn lock_aspect_ratio(
        &mut self,
        locked: bool,
        backend: &mut dyn VideoPopoverBackend,
    ) -> VlcResult<()> {
        self.lock_aspect_ratio.is_on = locked;
        backend.set_aspect_ratio_locked(locked)
    }

    /// Returns a mutable reference to the popup matching `kind`.
    pub fn popup_mut(&mut self, kind: VideoOptionPopUp) -> &mut PopUpButtonState {
        match kind {
            VideoOptionPopUp::AspectRatio => &mut self.aspect_ratio,
            VideoOptionPopUp::Crop => &mut self.crop,
            VideoOptionPopUp::Deinterlace => &mut self.deinterlace,
            VideoOptionPopUp::DeinterlaceMode => &mut self.deinterlace_mode,
            VideoOptionPopUp::PostProcessing => &mut self.post_processing,
            VideoOptionPopUp::FullscreenDisplay => &mut self.fullscreen_display,
        }
    }

    /// Returns an immutable reference to the popup matching `kind`.
    pub fn popup(&self, kind: VideoOptionPopUp) -> &PopUpButtonState {
        match kind {
            VideoOptionPopUp::AspectRatio => &self.aspect_ratio,
            VideoOptionPopUp::Crop => &self.crop,
            VideoOptionPopUp::Deinterlace => &self.deinterlace,
            VideoOptionPopUp::DeinterlaceMode => &self.deinterlace_mode,
            VideoOptionPopUp::PostProcessing => &self.post_processing,
            VideoOptionPopUp::FullscreenDisplay => &self.fullscreen_display,
        }
    }

    /// Dispatches the selected menu option action (`selectOption:`).
    pub fn select_option(
        &mut self,
        kind: VideoOptionPopUp,
        index: usize,
        backend: &mut dyn VideoPopoverBackend,
    ) -> VlcResult<()> {
        let popup = self.popup_mut(kind);
        popup.select_item(Some(index));
        let dispatch = popup.selected_item().and_then(|item| match &item.represented_object {
            Some(PopUpRepresentedObject::MenuAction { action, .. }) if !action.is_empty() => {
                Some((action.clone(), item.title.clone()))
            }
            _ => None,
        });
        if let Some((action, title)) = dispatch {
            backend.send_menu_action(&action, &title)?;
        }
        Ok(())
    }

    /// Handles selection in `_aspectRatio` or `_crop` popups (`selectGeometry:`).
    pub fn select_geometry(
        &mut self,
        kind: GeometryPopUp,
        index: usize,
        backend: &mut dyn VideoPopoverBackend,
    ) -> VlcResult<()> {
        let popup_kind = match kind {
            GeometryPopUp::AspectRatio => VideoOptionPopUp::AspectRatio,
            GeometryPopUp::Crop => VideoOptionPopUp::Crop,
        };
        let popup = self.popup_mut(popup_kind);
        popup.select_item(Some(index));

        let (has_represented_object, is_hidden) = match popup.selected_item() {
            Some(choice) => (choice.represented_object.is_some(), choice.hidden),
            None => return Ok(()),
        };

        if has_represented_object {
            return self.select_option(popup_kind, index, backend);
        }

        if is_hidden || !backend.has_anchor_window() {
            return Ok(());
        }

        self.popover_visible = false;
        backend.show_custom_video_geometry(kind.variable_name())
    }

    /// Closes the popover and triggers a video snapshot (`takeSnapshot:`).
    pub fn take_snapshot(&mut self, backend: &mut dyn VideoPopoverBackend) -> VlcResult<()> {
        self.popover_visible = false;
        backend.take_snapshot()
    }
}

/// In-memory reference backend for driving and testing `VlcVideoPopoverController`.
#[derive(Debug, Clone, Default)]
pub struct InMemoryVideoPopoverBackend {
    pub bool_vars: HashMap<String, bool>,
    pub has_vout: bool,
    pub vout_string_vars: HashMap<String, String>,
    pub vout_float_vars: HashMap<String, f32>,
    pub current_media: bool,
    pub active_video: bool,
    pub tracks: Vec<VlcVideoTrackMetaData>,
    pub aspect_locked: bool,
    pub vout_choices: HashMap<String, Vec<PopUpMenuItem>>,
    pub postprocessing_items: Vec<PopUpMenuItem>,
    pub fullscreen_choices: Vec<PopUpMenuItem>,
    pub anchor_window: bool,
    pub zoom_performed_count: u32,
    pub snapshot_count: u32,
    pub unselected_categories: Vec<EsCategory>,
    pub selected_track_ids: Vec<String>,
    pub dispatched_actions: Vec<(String, String)>,
    pub custom_geometry_requests: Vec<String>,
}

impl VideoPopoverBackend for InMemoryVideoPopoverBackend {
    fn inherit_bool(&self, var_name: &str) -> bool {
        self.bool_vars.get(var_name).copied().unwrap_or(false)
    }

    fn has_video_output(&self) -> bool {
        self.has_vout
    }

    fn vout_get_non_empty_string(&self, var_name: &str) -> Option<String> {
        self.vout_string_vars
            .get(var_name)
            .filter(|s| !s.is_empty())
            .cloned()
    }

    fn vout_set_float(&mut self, var_name: &str, value: f32) -> VlcResult<()> {
        if !self.has_vout {
            return Err(VlcError::NoObj);
        }
        self.vout_float_vars.insert(var_name.to_string(), value);
        Ok(())
    }

    fn has_current_media(&self) -> bool {
        self.current_media
    }

    fn active_video_playback(&self) -> bool {
        self.active_video
    }

    fn video_tracks(&self) -> Vec<VlcVideoTrackMetaData> {
        self.tracks.clone()
    }

    fn select_track_exclusively(&mut self, track: &VlcVideoTrackMetaData) -> VlcResult<()> {
        for item in &mut self.tracks {
            item.selected = item.id == track.id;
        }
        self.selected_track_ids.push(track.id.clone());
        Ok(())
    }

    fn unselect_tracks_from_category(&mut self, category: EsCategory) -> VlcResult<()> {
        for item in &mut self.tracks {
            if item.category == category {
                item.selected = false;
            }
        }
        self.unselected_categories.push(category);
        Ok(())
    }

    fn aspect_ratio_is_locked(&self) -> bool {
        self.aspect_locked
    }

    fn set_aspect_ratio_locked(&mut self, locked: bool) -> VlcResult<()> {
        self.aspect_locked = locked;
        Ok(())
    }

    fn choices_for_video_output(&self, variable: &str) -> Vec<PopUpMenuItem> {
        self.vout_choices.get(variable).cloned().unwrap_or_default()
    }

    fn postprocessing_menu_items(&self) -> Vec<PopUpMenuItem> {
        self.postprocessing_items.clone()
    }

    fn fullscreen_display_choices(&self) -> Vec<PopUpMenuItem> {
        self.fullscreen_choices.clone()
    }

    fn has_anchor_window(&self) -> bool {
        self.anchor_window
    }

    fn perform_window_zoom(&mut self) -> VlcResult<()> {
        self.zoom_performed_count = self.zoom_performed_count.saturating_add(1);
        Ok(())
    }

    fn send_menu_action(&mut self, action: &str, title: &str) -> VlcResult<()> {
        self.dispatched_actions
            .push((action.to_string(), title.to_string()));
        Ok(())
    }

    fn show_custom_video_geometry(&mut self, variable: &str) -> VlcResult<()> {
        self.custom_geometry_requests.push(variable.to_string());
        Ok(())
    }

    fn take_snapshot(&mut self) -> VlcResult<()> {
        self.snapshot_count = self.snapshot_count.saturating_add(1);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_backend() -> InMemoryVideoPopoverBackend {
        let mut backend = InMemoryVideoPopoverBackend {
            has_vout: true,
            current_media: true,
            active_video: true,
            anchor_window: true,
            aspect_locked: true,
            ..Default::default()
        };
        backend.tracks = vec![
            VlcVideoTrackMetaData::new(
                "v1",
                "Track 1",
                VlcFourcc::from_bytes(*b"h264"),
                "H264 - MPEG-4 AVC",
                false,
            ),
            VlcVideoTrackMetaData::new(
                "v2",
                "Track 2",
                VlcFourcc::from_bytes(*b"hevc"),
                "MPEG-H Part2/HEVC",
                true,
            ),
        ];
        backend.vout_choices.insert(
            VAR_ASPECT_RATIO.to_string(),
            vec![
                PopUpMenuItem::option("Default", "setAspectRatio:", true, false),
                PopUpMenuItem::option("16:9", "setAspectRatio:", true, true),
            ],
        );
        backend.vout_choices.insert(
            VAR_CROP.to_string(),
            vec![PopUpMenuItem::option("Default", "setCrop:", true, false)],
        );
        backend
            .vout_string_vars
            .insert(VAR_CROP.to_string(), "16:10".to_string());
        backend.vout_choices.insert(
            VAR_DEINTERLACE.to_string(),
            vec![PopUpMenuItem::option("Off", "setDeinterlace:", true, true)],
        );
        backend.vout_choices.insert(
            VAR_DEINTERLACE_MODE.to_string(),
            vec![PopUpMenuItem::option("Yadif", "setDeinterlaceMode:", true, true)],
        );
        backend.postprocessing_items = vec![PopUpMenuItem::option("Level 3", "setPostProc:", true, false)];
        backend.fullscreen_choices = vec![PopUpMenuItem::option("Main Display", "setScreen:", true, true)];
        backend
    }

    #[test]
    fn constants_and_initial_advanced_rows_state() {
        assert_eq!(WINDOW_SIZE_SCALES, [0.5, 1.0, 2.0]);
        assert_eq!(WINDOW_SIZE_FIT_SEGMENT, 3);

        let mut backend = sample_backend();
        let mut ctrl = VlcVideoPopoverController::load_view(false);
        assert_eq!(ctrl.grid_rows.len(), 10);
        assert_eq!(ctrl.advanced_row, 4);
        assert!(!ctrl.advanced.is_on);
        assert!(ctrl.grid_rows[5..].iter().all(|r| r.hidden));
        assert_eq!(
            ctrl.window_size.tooltips[WINDOW_SIZE_FIT_SEGMENT].as_deref(),
            Some(labels::SIZE_FIT_TOOLTIP)
        );

        ctrl.popover_visible = true;
        ctrl.toggle_advanced(&backend);
        assert!(ctrl.advanced.is_on);
        assert!(ctrl.advanced.accessibility_expanded);
        assert_eq!(ctrl.fitting_size_updates, 1);
        assert!(ctrl.grid_rows[5..].iter().all(|r| !r.hidden));

        backend
            .bool_vars
            .insert(VAR_MACOSX_NATIVE_FULLSCREEN_MODE.to_string(), true);
        ctrl.update_advanced_rows(&backend);
        assert!(!ctrl.grid_rows[5..9].iter().any(|r| r.hidden));
        assert!(ctrl.grid_rows[9].hidden);
    }

    #[test]
    fn refresh_and_view_did_disappear_behavior() {
        let backend = sample_backend();
        let mut ctrl = VlcVideoPopoverController::load_view(false);
        ctrl.refresh(&backend);

        assert!(ctrl.track_popup.enabled);
        assert_eq!(ctrl.track_popup.item_count(), 3);
        assert_eq!(
            ctrl.track_popup.selected_item().map(|i| i.title.as_str()),
            Some("Track 2")
        );
        assert!(ctrl.window_size.enabled);
        assert!(ctrl.lock_aspect_ratio.enabled);
        assert!(ctrl.lock_aspect_ratio.is_on);
        assert!(ctrl.snapshot.enabled);

        // Aspect ratio has 2 options + separator + "Custom…" = 4 items, with "16:9" selected.
        assert_eq!(ctrl.aspect_ratio.item_count(), 4);
        assert_eq!(
            ctrl.aspect_ratio.selected_item().map(|i| i.title.as_str()),
            Some("16:9")
        );

        // Crop has 1 unselected option + separator + "Custom…" + hidden "16:10" fallback.
        assert_eq!(ctrl.crop.item_count(), 4);
        let crop_sel = ctrl.crop.selected_item().expect("crop selected");
        assert_eq!(crop_sel.title, "16:10");
        assert!(crop_sel.hidden);

        ctrl.view_did_disappear();
        assert_eq!(ctrl.aspect_ratio.item_count(), 0);
        assert_eq!(ctrl.crop.item_count(), 0);
        assert_eq!(ctrl.deinterlace.item_count(), 0);
        assert_eq!(ctrl.deinterlace_mode.item_count(), 0);
        assert_eq!(ctrl.track_popup.item_count(), 3);
        assert_eq!(ctrl.post_processing.item_count(), 2);
    }

    #[test]
    fn track_selection_window_resize_and_geometry_actions() {
        let mut backend = sample_backend();
        let mut ctrl = VlcVideoPopoverController::load_view(false);
        ctrl.refresh(&backend);
        ctrl.popover_visible = true;

        // Select "Off" at index 0 -> unselects video tracks.
        ctrl.select_track(0, &mut backend).unwrap();
        assert_eq!(backend.unselected_categories, vec![EsCategory::Video]);

        // Select Track 1 at index 1 -> exclusive select.
        ctrl.select_track(1, &mut backend).unwrap();
        assert_eq!(backend.selected_track_ids, vec!["v1"]);

        // Resize to Double (index 2 -> 2.0) sets zoom and closes popover.
        ctrl.resize_window(2, &mut backend).unwrap();
        assert!(!ctrl.popover_visible);
        assert_eq!(backend.vout_float_vars.get(VAR_ZOOM).copied(), Some(2.0));

        // Resize to Fit performs window zoom instead of setting zoom var.
        ctrl.resize_window(WINDOW_SIZE_FIT_SEGMENT, &mut backend).unwrap();
        assert_eq!(backend.zoom_performed_count, 1);

        // Geometry selection on "16:9" (index 1) dispatches menu action.
        ctrl.select_geometry(GeometryPopUp::AspectRatio, 1, &mut backend)
            .unwrap();
        assert_eq!(
            backend.dispatched_actions,
            vec![("setAspectRatio:".to_string(), "16:9".to_string())]
        );

        // Geometry selection on "Custom…" (index 3) opens custom geometry dialog.
        ctrl.popover_visible = true;
        ctrl.select_geometry(GeometryPopUp::AspectRatio, 3, &mut backend)
            .unwrap();
        assert!(!ctrl.popover_visible);
        assert_eq!(backend.custom_geometry_requests, vec![VAR_ASPECT_RATIO]);

        // Selecting hidden fallback "16:10" (index 3 on crop) is a no-op.
        ctrl.select_geometry(GeometryPopUp::Crop, 3, &mut backend)
            .unwrap();
        assert_eq!(backend.custom_geometry_requests, vec![VAR_ASPECT_RATIO]);

        // Snapshot closes popover and invokes take_snapshot.
        ctrl.popover_visible = true;
        ctrl.take_snapshot(&mut backend).unwrap();
        assert!(!ctrl.popover_visible);
        assert_eq!(backend.snapshot_count, 1);
    }

    #[test]
    fn inactive_playback_disables_controls_and_populates_unavailable() {
        let mut backend = sample_backend();
        backend.active_video = false;

        let mut ctrl = VlcVideoPopoverController::load_view(false);
        ctrl.refresh(&backend);

        assert!(!ctrl.track_popup.enabled);
        assert!(!ctrl.window_size.enabled);
        assert!(!ctrl.lock_aspect_ratio.enabled);
        assert!(!ctrl.snapshot.enabled);
        assert!(!ctrl.aspect_ratio.enabled);
        assert_eq!(
            ctrl.aspect_ratio.selected_item().map(|i| i.title.as_str()),
            Some(labels::UNAVAILABLE)
        );
        assert!(
            !ctrl
                .aspect_ratio
                .selected_item()
                .expect("unavailable item")
                .hidden
        );
    }
}
