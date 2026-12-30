//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/windows/controlsbar/VLCPlaybackSettingsPopoverController.h`.
//!
//! Upstream source: `modules/gui/macosx/windows/controlsbar/VLCPlaybackSettingsPopoverController.h`
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!          MediaStrike pure-Rust port under LGPL-2.1-or-later / GPL-2.0-or-later provenance.

use crate::prelude::*;

/// Step increment in milliseconds used by the playback delay adjustment control.
pub const PLAYBACK_DELAY_STEP_MILLISECONDS: f64 = 50.0;

/// Number of fractional digits displayed by the playback delay adjustment control.
pub const PLAYBACK_DELAY_FRACTION_DIGITS: usize = 3;

/// Default popover control column width matching `VLCUIUnits.playbackSettingsPopoverControlColumnWidth`.
pub const PLAYBACK_SETTINGS_POPOVER_CONTROL_COLUMN_WIDTH: f64 = 200.0;

/// Default medium spacing between stacked popover sections (`VLCUIUnits.mediumSpacing`).
pub const PLAYBACK_SETTINGS_MEDIUM_SPACING: f64 = 8.0;

/// Default large inset spacing around popover content (`VLCUIUnits.largeSpacing`).
pub const PLAYBACK_SETTINGS_LARGE_SPACING: f64 = 12.0;

/// Player notification names observed by `VLCPlaybackSettingsPopoverController`.
pub const NOTIF_PLAYER_TRACK_LIST_CHANGED: &str = "VLCPlayerTrackListChanged";
pub const NOTIF_PLAYER_TRACK_SELECTION_CHANGED: &str = "VLCPlayerTrackSelectionChanged";
pub const NOTIF_PLAYER_STATE_CHANGED: &str = "VLCPlayerStateChanged";
pub const NOTIF_PLAYER_CURRENT_MEDIA_ITEM_CHANGED: &str = "VLCPlayerCurrentMediaItemChanged";
pub const NOTIF_PLAYER_AUDIO_OUTPUT_DEVICE_CHANGED: &str = "VLCPlayerAudioOutputDeviceChanged";
pub const NOTIF_PLAYER_LIST_OF_VIDEO_OUTPUT_THREADS_CHANGED: &str =
    "VLCPlayerListOfVideoOutputThreadsChanged";
pub const NOTIF_PLAYER_AUDIO_DELAY_CHANGED: &str = "VLCPlayerAudioDelayChanged";
pub const NOTIF_PLAYER_SUBTITLES_DELAY_CHANGED: &str = "VLCPlayerSubtitlesDelayChanged";

/// Maximum delay magnitude in milliseconds representable in `VlcTick` without overflow.
pub fn playback_delay_limit_ms() -> f64 {
    (ms_from_vlc_tick(i64::MAX) - 1) as f64
}

/// Safe pure-Rust representation of `vout_thread_t *`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VoutThreadHandle {
    pub id: u64,
    pub name: String,
}

impl VoutThreadHandle {
    /// Creates a new video output thread handle with an identifier and label.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

/// Safe pure-Rust representation of `@class VLCTrackMetaData`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcTrackMetaData {
    pub es_id: String,
    pub name: String,
    pub codec: VlcFourcc,
    pub codec_description: Option<String>,
    pub selected: bool,
}

/// Exact-case upstream type alias for `VLCTrackMetaData`.
#[allow(non_camel_case_types)]
pub type VLCTrackMetaData = VlcTrackMetaData;

impl VlcTrackMetaData {
    /// Creates a new track metadata descriptor.
    pub fn new(es_id: impl Into<String>, name: impl Into<String>, codec: VlcFourcc) -> Self {
        Self {
            es_id: es_id.into(),
            name: name.into(),
            codec,
            codec_description: None,
            selected: false,
        }
    }

    /// Attaches an explicit human-readable codec description override.
    pub fn with_codec_description(mut self, description: impl Into<String>) -> Self {
        self.codec_description = Some(description.into());
        self
    }
}

/// Safe pure-Rust representation of `@class VLCPlayerController` state relevant to
/// playback settings popovers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcPlayerController {
    pub has_current_media: bool,
    pub active_video_playback: bool,
    pub audio_delay: VlcTick,
    pub subtitles_delay: VlcTick,
    pub main_video_output_thread: Option<VoutThreadHandle>,
    pub audio_tracks: Vec<VlcTrackMetaData>,
    pub video_tracks: Vec<VlcTrackMetaData>,
    pub spu_tracks: Vec<VlcTrackMetaData>,
}

/// Exact-case upstream type alias for `VLCPlayerController`.
#[allow(non_camel_case_types)]
pub type VLCPlayerController = VlcPlayerController;

impl VlcPlayerController {
    /// Creates an idle player controller with no active media.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Cocoa `NSNotification` representation dispatched to popover controllers.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlaybackNotification {
    pub name: String,
}

impl PlaybackNotification {
    /// Creates a new notification with the given name.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

/// Cocoa `NSRectEdge` subset used when positioning a popover relative to its anchor view.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RectEdge {
    MinX,
    MinY,
    MaxX,
    MaxY,
}

/// 2D size matching `NSSize` / `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ViewSize {
    pub width: f64,
    pub height: f64,
}

impl ViewSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// 2D rectangle matching `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct ViewRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl ViewRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Layout edge insets matching the `NSLayoutConstraint` margins in `installPopoverContent:`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct EdgeInsets {
    pub top: f64,
    pub bottom: f64,
    pub leading: f64,
    pub trailing: f64,
}

impl EdgeInsets {
    pub const fn uniform(inset: f64) -> Self {
        Self {
            top: inset,
            bottom: inset,
            leading: inset,
            trailing: inset,
        }
    }
}

/// Pure-Rust representation of `NSView` (with optional attached `VLCVideoWindowCommon` vout).
#[derive(Debug, Clone, PartialEq)]
pub struct NsView {
    pub id: u64,
    pub bounds: ViewRect,
    pub fitting_size: ViewSize,
    pub is_flipped: bool,
    pub window_vout_thread: Option<VoutThreadHandle>,
}

impl NsView {
    /// Creates a new anchor or content view descriptor.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            bounds: ViewRect::default(),
            fitting_size: ViewSize::new(320.0, 160.0),
            is_flipped: false,
            window_vout_thread: None,
        }
    }
}

/// Pure-Rust representation of `NSPopover`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsPopover {
    pub id: u64,
    pub shown: bool,
    pub content_size: ViewSize,
    pub content_view_controller_id: Option<u64>,
    pub anchor_view_id: Option<u64>,
    pub anchor_bounds: ViewRect,
    pub preferred_edge: Option<RectEdge>,
}

impl NsPopover {
    /// Creates a new closed popover descriptor.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }

    /// Presents the popover relative to `anchor_bounds` on `anchor_view_id`.
    pub fn show_relative_to(
        &mut self,
        anchor_bounds: ViewRect,
        anchor_view_id: u64,
        preferred_edge: RectEdge,
        controller_id: u64,
    ) {
        self.anchor_bounds = anchor_bounds;
        self.anchor_view_id = Some(anchor_view_id);
        self.preferred_edge = Some(preferred_edge);
        self.content_view_controller_id = Some(controller_id);
        self.shown = true;
    }

    /// Closes the popover.
    pub fn close(&mut self) {
        self.shown = false;
    }
}

/// Pure-Rust representation of `NSTextField` label metadata.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NsTextField {
    pub string_value: String,
}

impl NsTextField {
    pub fn label(text: impl Into<String>) -> Self {
        Self {
            string_value: text.into(),
        }
    }
}

/// Pure-Rust representation of `NSButton` used as an optional popover footer button.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PopoverButton {
    pub title: String,
    pub action: Option<String>,
    pub enabled: bool,
}

impl PopoverButton {
    pub fn new(title: impl Into<String>, action: Option<&str>) -> Self {
        Self {
            title: title.into(),
            action: action.map(str::to_owned),
            enabled: true,
        }
    }
}

/// Payload associated with an `NSMenuItem` (`representedObject`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MenuRepresentedObject {
    None,
    Track(VlcTrackMetaData),
    Tag(i64),
    Text(String),
}

/// Pure-Rust representation of `NSMenuItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NsMenuItem {
    pub title: String,
    pub subtitle: Option<String>,
    pub represented_object: MenuRepresentedObject,
}

impl NsMenuItem {
    /// Returns a combined display title (`"title (subtitle)"`) matching the pre-macOS 14.4
    /// fallback formatting when `subtitle` is present.
    pub fn display_title(&self) -> String {
        match &self.subtitle {
            Some(sub) if !sub.is_empty() => format!("{} ({})", self.title, sub),
            _ => self.title.clone(),
        }
    }
}

/// Pure-Rust representation of `NSPopUpButton`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NsPopUpButton {
    pub action: String,
    pub accessibility_label: String,
    pub items: Vec<NsMenuItem>,
    pub selected_index: Option<usize>,
}

impl NsPopUpButton {
    /// Adds a menu item and returns a mutable reference to the inserted item.
    pub fn add_item(&mut self, item: NsMenuItem) -> usize {
        self.items.push(item);
        self.items.len() - 1
    }
}

/// State of the embedded delay adjustment control (`VLCPlaybackAdjustmentControl`).
#[derive(Debug, Clone, PartialEq)]
pub struct DelayControlState {
    pub label: String,
    pub unit: String,
    pub reset_label: String,
    pub limit_ms: f64,
    pub fraction_digits: usize,
    pub increment_ms: f64,
    pub value_ms: f64,
    pub enabled: bool,
    pub preserving_edit: bool,
}

/// Placement policy for an `NSGridView` column (`NSGridCellPlacement`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum GridCellPlacement {
    Inherited,
    None,
    Leading,
    Center,
    Trailing,
    Fill,
}

/// Configuration for a column in `NSGridView`.
#[derive(Debug, Clone, PartialEq)]
pub struct GridColumn {
    pub x_placement: GridCellPlacement,
    pub width: Option<f64>,
}

impl Default for GridColumn {
    fn default() -> Self {
        Self {
            x_placement: GridCellPlacement::Inherited,
            width: None,
        }
    }
}

/// Pure-Rust representation of `NSGridView`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsGridView {
    pub columns: Vec<GridColumn>,
    pub rows: Vec<Vec<PopoverView>>,
}

/// Orientation for `NSStackView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LayoutOrientation {
    Horizontal,
    Vertical,
}

/// Pure-Rust representation of `NSStackView`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsStackView {
    pub orientation: LayoutOrientation,
    pub spacing: f64,
    pub arranged_subviews: Vec<PopoverView>,
}

/// UI element tree node built by `VLCPlaybackSettingsPopoverController` helpers.
#[derive(Debug, Clone, PartialEq)]
pub enum PopoverView {
    Label(NsTextField),
    PopUp(NsPopUpButton),
    DelayControl(DelayControlState),
    Button(PopoverButton),
    Separator,
    Grid(NsGridView),
    Stack(NsStackView),
}

/// Installed root container view created by `installPopoverContent:`.
#[derive(Debug, Clone, PartialEq)]
pub struct InstalledPopoverContent {
    pub insets: EdgeInsets,
    pub content: Box<PopoverView>,
}

/// Subclass customization hook mirroring the subclass-overridable methods in
/// `VLCPlaybackSettingsPopoverController.h`.
pub trait PlaybackSettingsPopoverSubclass {
    /// Returns the elementary stream category controlled by this popover's delay control.
    fn delay_category(&self) -> EsCategory {
        EsCategory::Unknown
    }

    /// Refreshes popover controls from the underlying player controller state.
    fn refresh(&mut self);
}

/// Pure-Rust port of `@interface VLCPlaybackSettingsPopoverController : NSViewController`
/// declared in `modules/gui/macosx/windows/controlsbar/VLCPlaybackSettingsPopoverController.h`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcPlaybackSettingsPopoverController {
    id: u64,
    player_controller: VlcPlayerController,
    popover_id: Option<u64>,
    popover_shown: bool,
    popover_controller_matches: bool,
    anchor: Option<NsView>,
    view: NsView,
    delay_category: EsCategory,
    delay_control: Option<DelayControlState>,
    installed_content: Option<InstalledPopoverContent>,
    observed_notifications: Vec<&'static str>,
    refresh_count: usize,
}

/// Exact-case upstream type alias for `VLCPlaybackSettingsPopoverController`.
#[allow(non_camel_case_types)]
pub type VLCPlaybackSettingsPopoverController = VlcPlaybackSettingsPopoverController;

impl VlcPlaybackSettingsPopoverController {
    /// Port of `- (instancetype)initWithPlayerController:(VLCPlayerController *)playerController;`.
    ///
    /// Uses `EsCategory::Unknown` by default (matching the base class `-delayCategory` return).
    pub fn init_with_player_controller(player_controller: VlcPlayerController) -> Self {
        Self::init_with_player_controller_and_category(player_controller, EsCategory::Unknown)
    }

    /// Initializes a controller configured with a specific subclass `delay_category`
    /// (`EsCategory::Audio`, `EsCategory::Spu`, or `EsCategory::Unknown`).
    pub fn init_with_player_controller_and_category(
        player_controller: VlcPlayerController,
        delay_category: EsCategory,
    ) -> Self {
        let audio = delay_category == EsCategory::Audio;
        let mut observed_notifications = vec![
            NOTIF_PLAYER_TRACK_LIST_CHANGED,
            NOTIF_PLAYER_TRACK_SELECTION_CHANGED,
            NOTIF_PLAYER_STATE_CHANGED,
            NOTIF_PLAYER_CURRENT_MEDIA_ITEM_CHANGED,
            if audio {
                NOTIF_PLAYER_AUDIO_OUTPUT_DEVICE_CHANGED
            } else {
                NOTIF_PLAYER_LIST_OF_VIDEO_OUTPUT_THREADS_CHANGED
            },
        ];

        if delay_category != EsCategory::Unknown {
            observed_notifications.push(if audio {
                NOTIF_PLAYER_AUDIO_DELAY_CHANGED
            } else {
                NOTIF_PLAYER_SUBTITLES_DELAY_CHANGED
            });
        }

        Self {
            id: 1,
            player_controller,
            popover_id: None,
            popover_shown: false,
            popover_controller_matches: false,
            anchor: None,
            view: NsView::new(1),
            delay_category,
            delay_control: None,
            installed_content: None,
            observed_notifications,
            refresh_count: 0,
        }
    }

    /// Returns the unique controller instance identifier.
    pub fn controller_id(&self) -> u64 {
        self.id
    }

    /// Returns the list of player notification names registered during initialization.
    pub fn observed_notifications(&self) -> &[&'static str] {
        &self.observed_notifications
    }

    /// Port of `@property (nonatomic, readonly) VLCPlayerController *playerController;`.
    pub fn player_controller(&self) -> &VlcPlayerController {
        &self.player_controller
    }

    /// Mutable accessor for the underlying `VLCPlayerController` state.
    pub fn player_controller_mut(&mut self) -> &mut VlcPlayerController {
        &mut self.player_controller
    }

    /// Port of `@property (nonatomic, weak, readonly, nullable) NSPopover *popover;`.
    pub fn popover_id(&self) -> Option<u64> {
        self.popover_id
    }

    /// Port of `@property (nonatomic, weak, readonly, nullable) NSView *anchor;`.
    pub fn anchor(&self) -> Option<&NsView> {
        self.anchor.as_ref()
    }

    /// Returns the controller's root view (`self.view`).
    pub fn view(&self) -> &NsView {
        &self.view
    }

    /// Mutable accessor for the controller's root view (`self.view`).
    pub fn view_mut(&mut self) -> &mut NsView {
        &mut self.view
    }

    /// Port of `- (void)prepareForPopover:(NSPopover *)popover relativeToView:(NSView *)anchor;`.
    pub fn prepare_for_popover(&mut self, popover: &NsPopover, anchor: &NsView) {
        self.popover_id = Some(popover.id);
        self.popover_shown = popover.shown;
        self.popover_controller_matches = popover.content_view_controller_id == Some(self.id);
        self.anchor = Some(anchor.clone());
        self.refresh();
    }

    /// Port of `- (void)showPopover:(NSPopover *)popover relativeToView:(NSView *)anchor;`.
    pub fn show_popover(&mut self, popover: &mut NsPopover, anchor: &NsView) {
        let fitting_size = self.view.fitting_size;
        self.prepare_for_popover(popover, anchor);
        popover.content_size = fitting_size;
        let edge = if anchor.is_flipped {
            RectEdge::MinY
        } else {
            RectEdge::MaxY
        };
        popover.show_relative_to(anchor.bounds, anchor.id, edge, self.id);
        self.popover_shown = popover.shown;
        self.popover_controller_matches = popover.content_view_controller_id == Some(self.id);
    }

    /// Port of `- (BOOL)isPopoverVisible;`.
    ///
    /// Checks whether the bound popover is currently shown and owned by this controller.
    pub fn is_popover_visible(&self, popover: Option<&NsPopover>) -> bool {
        match popover {
            Some(p) => {
                self.popover_id == Some(p.id)
                    && p.shown
                    && p.content_view_controller_id == Some(self.id)
            }
            None => self.popover_id.is_some() && self.popover_shown && self.popover_controller_matches,
        }
    }

    /// Port of `- (void)refresh;`.
    pub fn refresh(&mut self) {
        self.refresh_count += 1;
        self.delay_changed(None);
    }

    /// Returns how many times `refresh` has executed.
    pub fn refresh_count(&self) -> usize {
        self.refresh_count
    }

    /// Port of `- (void)playbackChanged:(NSNotification *)notification;`.
    ///
    /// Refreshes UI controls only when the popover is currently visible.
    pub fn playback_changed(
        &mut self,
        _notification: Option<&PlaybackNotification>,
        popover: Option<&NsPopover>,
    ) {
        if self.is_popover_visible(popover) {
            self.refresh();
        }
    }

    /// Port of `- (vout_thread_t * _Nullable)videoOutput;`.
    ///
    /// Resolves the anchor window's video output thread if present, falling back to
    /// `playerController.mainVideoOutputThread`.
    pub fn video_output(&self) -> Option<VoutThreadHandle> {
        if let Some(anchor) = &self.anchor {
            if let Some(vout) = &anchor.window_vout_thread {
                return Some(vout.clone());
            }
        }
        self.player_controller.main_video_output_thread.clone()
    }

    /// Port of `- (enum es_format_category_e)delayCategory;`.
    pub fn delay_category(&self) -> EsCategory {
        self.delay_category
    }

    /// Port of `- (NSView *)delayControlWithLabel:(NSString *)label resetLabel:(NSString *)resetLabel;`.
    pub fn delay_control_with_label(
        &mut self,
        label: impl Into<String>,
        reset_label: impl Into<String>,
    ) -> DelayControlState {
        let control = DelayControlState {
            label: label.into(),
            unit: "ms".to_owned(),
            reset_label: reset_label.into(),
            limit_ms: playback_delay_limit_ms(),
            fraction_digits: PLAYBACK_DELAY_FRACTION_DIGITS,
            increment_ms: PLAYBACK_DELAY_STEP_MILLISECONDS,
            value_ms: 0.0,
            enabled: false,
            preserving_edit: true,
        };
        self.delay_control = Some(control.clone());
        control
    }

    /// Returns the active delay control state, if created via `delay_control_with_label`.
    pub fn delay_control(&self) -> Option<&DelayControlState> {
        self.delay_control.as_ref()
    }

    /// Applies a new delay (in `VlcTick`) to either `audio_delay` or `subtitles_delay`
    /// according to `delay_category`.
    pub fn apply_delay(&mut self, delay: VlcTick) {
        if self.delay_category == EsCategory::Audio {
            if delay != self.player_controller.audio_delay {
                self.player_controller.audio_delay = delay;
            }
        } else if delay != self.player_controller.subtitles_delay {
            self.player_controller.subtitles_delay = delay;
        }
    }

    /// Converts a millisecond UI delay into `VlcTick` (`llround(VLC_TICK_FROM_MS(value))`)
    /// and applies it to the player controller.
    pub fn apply_delay_ms(&mut self, value_ms: f64) {
        let ticks_per_ms = vlc_tick_from_ms(1) as f64;
        let rounded = (value_ms * ticks_per_ms).round();
        let clamped = rounded.clamp(i64::MIN as f64, i64::MAX as f64) as VlcTick;
        self.apply_delay(clamped);
    }

    /// Synchronizes the delay control value and enabled state with the player controller.
    pub fn delay_changed(&mut self, notification: Option<&PlaybackNotification>) {
        let Some(control) = self.delay_control.as_mut() else {
            return;
        };
        let audio = self.delay_category == EsCategory::Audio;
        let delay = if audio {
            self.player_controller.audio_delay
        } else {
            self.player_controller.subtitles_delay
        };
        let enabled = self.player_controller.has_current_media
            && (audio || self.player_controller.active_video_playback);
        let ticks_per_ms = vlc_tick_from_ms(1) as f64;
        control.value_ms = (delay as f64) / ticks_per_ms;
        control.enabled = enabled;
        control.preserving_edit = notification.is_none();
    }

    /// Port of `- (NSPopUpButton *)popUpWithLabel:(NSTextField *)label action:(SEL)action;`.
    pub fn pop_up_with_label(&self, label: &NsTextField, action: impl Into<String>) -> NsPopUpButton {
        NsPopUpButton {
            action: action.into(),
            accessibility_label: label.string_value.clone(),
            items: Vec::new(),
            selected_index: None,
        }
    }

    /// Port of `- (NSMenuItem *)addItemToPopUp:(NSPopUpButton *)popup title:(NSString *)title representedObject:(nullable id)representedObject;`.
    pub fn add_item_to_pop_up(
        &self,
        popup: &mut NsPopUpButton,
        title: impl Into<String>,
        represented_object: MenuRepresentedObject,
    ) -> NsMenuItem {
        let item = NsMenuItem {
            title: title.into(),
            subtitle: None,
            represented_object,
        };
        popup.add_item(item.clone());
        item
    }

    /// Port of `- (NSMenuItem *)addTrack:(VLCTrackMetaData *)track category:(enum es_format_category_e)category toPopUp:(NSPopUpButton *)popup;`.
    pub fn add_track(
        &self,
        track: &VlcTrackMetaData,
        category: EsCategory,
        popup: &mut NsPopUpButton,
    ) -> NsMenuItem {
        let codec_desc = track
            .codec_description
            .as_deref()
            .filter(|s| !s.is_empty())
            .or_else(|| fourcc_codec_description(category, track.codec))
            .map(str::to_owned);

        let item = NsMenuItem {
            title: track.name.clone(),
            subtitle: codec_desc,
            represented_object: MenuRepresentedObject::Track(track.clone()),
        };
        popup.add_item(item.clone());
        item
    }

    /// Port of `- (NSGridView *)setUpRows:(NSArray<NSArray<NSView *> *> *)rows footerButton:(nullable NSButton *)footerButton;`.
    ///
    /// Configures column 0 as trailing-aligned, column 1 as fill with the standard popover
    /// control column width, optionally appends a separator + footer button stack, and installs
    /// the resulting hierarchy into `self.view`.
    pub fn set_up_rows(
        &mut self,
        rows: Vec<Vec<PopoverView>>,
        footer_button: Option<PopoverButton>,
    ) -> VlcResult<NsGridView> {
        if rows.is_empty() {
            return Err(VlcError::InvalidArg(
                "popover grid requires at least one row".to_owned(),
            ));
        }
        let col_count = rows[0].len();
        if col_count < 2 {
            return Err(VlcError::InvalidArg(
                "popover grid requires at least two columns (label and control)".to_owned(),
            ));
        }
        if rows.iter().any(|row| row.len() != col_count) {
            return Err(VlcError::InvalidArg(
                "all popover grid rows must have the same column count".to_owned(),
            ));
        }

        let mut columns = vec![GridColumn::default(); col_count];
        columns[0].x_placement = GridCellPlacement::Trailing;
        columns[1].x_placement = GridCellPlacement::Fill;
        columns[1].width = Some(PLAYBACK_SETTINGS_POPOVER_CONTROL_COLUMN_WIDTH);

        let grid = NsGridView { columns, rows };

        let content = match footer_button {
            Some(button) => PopoverView::Stack(NsStackView {
                orientation: LayoutOrientation::Vertical,
                spacing: PLAYBACK_SETTINGS_MEDIUM_SPACING,
                arranged_subviews: vec![
                    PopoverView::Grid(grid.clone()),
                    PopoverView::Separator,
                    PopoverView::Button(button),
                ],
            }),
            None => PopoverView::Grid(grid.clone()),
        };

        self.install_popover_content(content);
        Ok(grid)
    }

    /// Port of `- (void)installPopoverContent:(NSView *)content;`.
    pub fn install_popover_content(&mut self, content: PopoverView) {
        self.installed_content = Some(InstalledPopoverContent {
            insets: EdgeInsets::uniform(PLAYBACK_SETTINGS_LARGE_SPACING),
            content: Box::new(content),
        });
    }

    /// Returns the currently installed popover content tree, if `install_popover_content`
    /// or `set_up_rows` has been called.
    pub fn installed_content(&self) -> Option<&InstalledPopoverContent> {
        self.installed_content.as_ref()
    }
}

impl PlaybackSettingsPopoverSubclass for VlcPlaybackSettingsPopoverController {
    fn delay_category(&self) -> EsCategory {
        self.delay_category
    }

    fn refresh(&mut self) {
        Self::refresh(self);
    }
}

/// Maps common VLC FourCC codec identifiers to human-readable descriptions
/// (subset corresponding to `vlc_fourcc_GetDescription(cat, fourcc)`).
pub fn fourcc_codec_description(category: EsCategory, codec: VlcFourcc) -> Option<&'static str> {
    let bytes = codec.to_bytes();
    match (category, &bytes) {
        (EsCategory::Audio, b"mp4a") => Some("MPEG AAC Audio"),
        (EsCategory::Audio, b"mpga") | (EsCategory::Audio, b"mp3 ") => Some("MPEG Audio layer 1/2/3"),
        (EsCategory::Audio, b"a52 ") | (EsCategory::Audio, b"ac-3") => Some("A/52 B Audio (aka AC3)"),
        (EsCategory::Audio, b"eac3") => Some("A/52 E Audio (aka E-AC3)"),
        (EsCategory::Audio, b"dts ") => Some("DTS Audio"),
        (EsCategory::Audio, b"opus") => Some("Opus Audio"),
        (EsCategory::Audio, b"vorb") => Some("Vorbis Audio"),
        (EsCategory::Audio, b"flac") => Some("FLAC (Free Lossless Audio Codec)"),
        (EsCategory::Video, b"h264") | (EsCategory::Video, b"avc1") => Some("H264 - MPEG-4 AVC (part 10)"),
        (EsCategory::Video, b"hevc") | (EsCategory::Video, b"hvc1") => Some("MPEG-H Part2/HEVC (H.265)"),
        (EsCategory::Video, b"av01") => Some("AOMedia's AV1 Video"),
        (EsCategory::Video, b"vp90") => Some("Google/On2's VP9 Video"),
        (EsCategory::Spu, b"subt") | (EsCategory::Spu, b"tx3g") => Some("Text subtitles"),
        (EsCategory::Spu, b"ssa ") | (EsCategory::Spu, b"ass ") => Some("SubStation Alpha subtitles"),
        (EsCategory::Spu, b"spu ") => Some("DVD Subtitles"),
        (EsCategory::Spu, b"bdpg") => Some("BD PGS Subtitles"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init_notification_subscription_by_category() {
        let base = VlcPlaybackSettingsPopoverController::init_with_player_controller(
            VlcPlayerController::new(),
        );
        assert_eq!(base.delay_category(), EsCategory::Unknown);
        assert_eq!(
            base.observed_notifications(),
            &[
                NOTIF_PLAYER_TRACK_LIST_CHANGED,
                NOTIF_PLAYER_TRACK_SELECTION_CHANGED,
                NOTIF_PLAYER_STATE_CHANGED,
                NOTIF_PLAYER_CURRENT_MEDIA_ITEM_CHANGED,
                NOTIF_PLAYER_LIST_OF_VIDEO_OUTPUT_THREADS_CHANGED,
            ]
        );

        let audio = VlcPlaybackSettingsPopoverController::init_with_player_controller_and_category(
            VlcPlayerController::new(),
            EsCategory::Audio,
        );
        assert_eq!(audio.delay_category(), EsCategory::Audio);
        assert!(audio
            .observed_notifications()
            .contains(&NOTIF_PLAYER_AUDIO_OUTPUT_DEVICE_CHANGED));
        assert!(audio
            .observed_notifications()
            .contains(&NOTIF_PLAYER_AUDIO_DELAY_CHANGED));

        let spu = VlcPlaybackSettingsPopoverController::init_with_player_controller_and_category(
            VlcPlayerController::new(),
            EsCategory::Spu,
        );
        assert!(spu
            .observed_notifications()
            .contains(&NOTIF_PLAYER_SUBTITLES_DELAY_CHANGED));
    }

    #[test]
    fn test_show_popover_visibility_and_playback_changed() {
        let mut controller = VlcPlaybackSettingsPopoverController::init_with_player_controller(
            VlcPlayerController::new(),
        );
        let mut popover = NsPopover::new(10);
        let mut anchor = NsView::new(20);
        anchor.bounds = ViewRect::new(0.0, 0.0, 28.0, 24.0);
        anchor.is_flipped = true;
        controller.view_mut().fitting_size = ViewSize::new(340.0, 190.0);

        controller.playback_changed(
            Some(&PlaybackNotification::new(NOTIF_PLAYER_STATE_CHANGED)),
            Some(&popover),
        );
        assert_eq!(controller.refresh_count(), 0);
        assert!(!controller.is_popover_visible(Some(&popover)));

        controller.show_popover(&mut popover, &anchor);
        assert!(popover.shown);
        assert_eq!(popover.content_size, ViewSize::new(340.0, 190.0));
        assert_eq!(popover.preferred_edge, Some(RectEdge::MinY));
        assert!(controller.is_popover_visible(Some(&popover)));
        assert_eq!(controller.refresh_count(), 1);

        controller.playback_changed(
            Some(&PlaybackNotification::new(NOTIF_PLAYER_STATE_CHANGED)),
            Some(&popover),
        );
        assert_eq!(controller.refresh_count(), 2);
    }

    #[test]
    fn test_video_output_resolution_and_delay_control_sync() {
        let mut player = VlcPlayerController::new();
        player.has_current_media = true;
        player.audio_delay = vlc_tick_from_ms(150);
        player.main_video_output_thread = Some(VoutThreadHandle::new(1, "main-vout"));

        let mut controller =
            VlcPlaybackSettingsPopoverController::init_with_player_controller_and_category(
                player,
                EsCategory::Audio,
            );
        controller.delay_control_with_label("Audio delay", "Reset");

        let mut anchor = NsView::new(99);
        let popover = NsPopover::new(42);
        controller.prepare_for_popover(&popover, &anchor);
        assert_eq!(
            controller.video_output().map(|v| v.id),
            Some(1),
            "falls back to player main vout when anchor window has none"
        );

        anchor.window_vout_thread = Some(VoutThreadHandle::new(7, "window-vout"));
        controller.prepare_for_popover(&popover, &anchor);
        assert_eq!(controller.video_output().map(|v| v.id), Some(7));

        let control = controller.delay_control().expect("delay control initialized");
        assert!(control.enabled);
        assert!((control.value_ms - 150.0).abs() < 1e-6);
        assert!(control.preserving_edit);

        controller.apply_delay_ms(-250.0);
        assert_eq!(controller.player_controller().audio_delay, vlc_tick_from_ms(-250));
    }

    #[test]
    fn test_popup_track_items_and_grid_setup() {
        let mut controller = VlcPlaybackSettingsPopoverController::init_with_player_controller(
            VlcPlayerController::new(),
        );
        let label = NsTextField::label("Audio Track");
        let mut popup = controller.pop_up_with_label(&label, "audioTrackChanged:");
        assert_eq!(popup.accessibility_label, "Audio Track");

        let track = VlcTrackMetaData::new("audio/1", "English", VlcFourcc::from_bytes(*b"mp4a"));
        let item = controller.add_track(&track, EsCategory::Audio, &mut popup);
        assert_eq!(item.title, "English");
        assert_eq!(item.subtitle.as_deref(), Some("MPEG AAC Audio"));
        assert_eq!(item.display_title(), "English (MPEG AAC Audio)");
        assert_eq!(popup.items.len(), 1);

        let footer = PopoverButton::new("Audio Settings...", Some("openAudioSettings:"));
        let grid = controller
            .set_up_rows(
                vec![vec![PopoverView::Label(label), PopoverView::PopUp(popup)]],
                Some(footer),
            )
            .expect("valid 2-column grid");
        assert_eq!(grid.columns[0].x_placement, GridCellPlacement::Trailing);
        assert_eq!(grid.columns[1].x_placement, GridCellPlacement::Fill);
        assert_eq!(
            grid.columns[1].width,
            Some(PLAYBACK_SETTINGS_POPOVER_CONTROL_COLUMN_WIDTH)
        );
        let installed = controller
            .installed_content()
            .expect("popover content installed");
        assert_eq!(
            installed.insets,
            EdgeInsets::uniform(PLAYBACK_SETTINGS_LARGE_SPACING)
        );
        assert!(matches!(&*installed.content, PopoverView::Stack(_)));
    }
}
