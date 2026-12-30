//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryWindowPlayQueueSidebarViewController.m`
//! (and its companion header `modules/gui/macosx/library/VLCLibraryWindowPlayQueueSidebarViewController.h`).
//!
//! Upstream copyright & license:
//! Copyright (C) 2024 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//! Licensed under GPL-2.0-or-later (GNU General Public License, version 2 or later).

use crate::prelude::*;

/// Nib / XIB resource name passed to `-[NSViewController initWithNibName:bundle:]`.
pub const PLAY_QUEUE_VIEW_NIB_NAME: &str = "VLCLibraryWindowPlayQueueView";

/// Notification name posted when `playbackOrder` changes in `VLCPlayQueueController`.
pub const VLC_PLAYBACK_ORDER_CHANGED_NOTIFICATION: &str = "VLCPlaybackOrderChanged";

/// Notification name posted when `playbackRepeat` changes in `VLCPlayQueueController`.
pub const VLC_PLAYBACK_REPEAT_CHANGED_NOTIFICATION: &str = "VLCPlaybackRepeatChanged";

/// UI spacing constants matching `VLCUIUnits` (`modules/gui/macosx/views/VLCUIUnits.m`).
pub const SMALL_SPACING: f64 = 4.0;
pub const MEDIUM_SPACING: f64 = 8.0;
pub const LARGE_SPACING: f64 = 16.0;

/// Maximum corner radius sentinel matching Cocoa's `CGFLOAT_MAX` for pill/capsule glass footers.
pub const CGFLOAT_MAX_RADIUS: f64 = f64::MAX;

/// Core playlist playback order (`enum vlc_playlist_playback_order` in `include/vlc_playlist.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistPlaybackOrder {
    #[default]
    Normal,
    Random,
}

/// Core playlist repeat mode (`enum vlc_playlist_playback_repeat` in `include/vlc_playlist.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistPlaybackRepeat {
    #[default]
    None,
    Current,
    All,
}

/// Sort keys mirrored from `enum vlc_playlist_sort_key`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistSortKey {
    #[default]
    Title,
    Duration,
    Artist,
    Album,
    AlbumArtist,
    Genre,
    Date,
    TrackNumber,
    DiscNumber,
    Url,
    Rating,
    FileSize,
    FileModified,
}

/// Sort direction mirrored from `enum vlc_playlist_sort_order`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistSortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Semantic color tokens used by `VLCLibraryWindowPlayQueueSidebarViewController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ColorToken {
    Clear,
    White,
    VlcAccent,
}

/// Semantic font roles (`NSFont+VLCAdditions`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum FontRole {
    #[default]
    SystemDefault,
    LibrarySubsectionHeader,
}

/// Visual effect material (`NSVisualEffectMaterial`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VisualEffectMaterial {
    HeaderView,
}

/// Axis-aligned rectangle matching `NSRect` / `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Edge insets matching `NSEdgeInsets`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct EdgeInsets {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl EdgeInsets {
    pub const fn new(top: f64, left: f64, bottom: f64, right: f64) -> Self {
        Self {
            top,
            left,
            bottom,
            right,
        }
    }
}

/// Auto Layout constraint state (`NSLayoutConstraint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct LayoutConstraint {
    pub constant: f64,
}

/// Image representation covering macOS 11+ SF Symbols and legacy tinted `NSImage` assets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageSpec {
    SystemSymbol {
        name: String,
        accessibility_description: String,
    },
    Named {
        name: String,
    },
    NamedTinted {
        name: String,
        tint: ColorToken,
    },
}

/// Text field outlet state (`NSTextField`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextFieldState {
    pub string_value: String,
    pub font: FontRole,
}

/// Button outlet state (`NSButton`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ButtonState {
    pub title: String,
    pub tool_tip: String,
    pub image: Option<ImageSpec>,
    pub content_tint_color: Option<ColorToken>,
}

/// Separator outlet state (`NSBox`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct BoxSeparatorState {
    pub hidden: bool,
}

/// Stack view outlet state (`NSStackView`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct StackViewState {
    pub edge_insets: EdgeInsets,
    pub attached_to_footer: bool,
    pub fills_superview: bool,
}

/// Visual effect footer state (`VLCVisualEffectView`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VisualEffectViewState {
    pub uses_glass_effect: bool,
    pub corner_radius: Option<f64>,
    pub material: Option<VisualEffectMaterial>,
    pub frame: Rect,
}

/// Core Animation gradient mask layer state (`CAGradientLayer`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GradientLayerState {
    pub colors: Vec<ColorToken>,
    pub frame: Rect,
    pub locations: Vec<f64>,
}

/// Scroll view outlet state (`NSScrollView`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScrollViewState {
    pub automatically_adjusts_content_insets: bool,
    pub content_insets: EdgeInsets,
    pub bounds: Rect,
    pub wants_layer: bool,
    pub gradient_mask: Option<GradientLayerState>,
}

/// Drag-and-drop overlay state (`VLCDragDropView`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DragDropViewState {
    pub drop_target_id: Option<String>,
}

/// Play queue data source state (`VLCPlayQueueDataSource`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlayQueueDataSourceState {
    pub connected_controller_id: Option<String>,
}

/// Lazy sorting menu controller state (`VLCPlayQueueSortingMenuController`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlayQueueSortingMenuController {
    pub menu_items: Vec<PlaylistSortKey>,
    pub last_popup_anchor: Option<String>,
    pub popup_count: usize,
}

impl PlayQueueSortingMenuController {
    pub fn new() -> Self {
        Self {
            menu_items: vec![
                PlaylistSortKey::Title,
                PlaylistSortKey::Duration,
                PlaylistSortKey::Artist,
                PlaylistSortKey::Album,
                PlaylistSortKey::AlbumArtist,
                PlaylistSortKey::Genre,
                PlaylistSortKey::Date,
                PlaylistSortKey::TrackNumber,
                PlaylistSortKey::DiscNumber,
                PlaylistSortKey::Url,
                PlaylistSortKey::Rating,
                PlaylistSortKey::FileSize,
                PlaylistSortKey::FileModified,
            ],
            last_popup_anchor: None,
            popup_count: 0,
        }
    }

    pub fn pop_up_context_menu(&mut self, anchor_view: Option<&str>) {
        self.last_popup_anchor = anchor_view.map(ToOwned::to_owned);
        self.popup_count += 1;
    }
}

/// Observer registration record for `NSNotificationCenter`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationObserver {
    pub notification_name: String,
    pub object_id: String,
}

/// Dispatched controller/window side effects produced by user actions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidebarActionEvent {
    PlayItemAtIndex(usize),
    OpenFileGeneric,
    ToggleShuffle,
    CycleRepeatMode,
    ShowSortingMenu { anchor_view: Option<String> },
    ClearPlayQueue,
}

/// Play queue controller model backing the sidebar actions and playback mode state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayQueueControllerState {
    pub controller_id: String,
    pub item_count: usize,
    pub current_index: Option<usize>,
    pub playback_order: PlaylistPlaybackOrder,
    pub playback_repeat: PlaylistPlaybackRepeat,
    pub open_file_requests: usize,
    pub action_log: Vec<SidebarActionEvent>,
}

impl Default for PlayQueueControllerState {
    fn default() -> Self {
        Self {
            controller_id: "VLCPlayQueueController.shared".to_string(),
            item_count: 0,
            current_index: None,
            playback_order: PlaylistPlaybackOrder::Normal,
            playback_repeat: PlaylistPlaybackRepeat::None,
            open_file_requests: 0,
            action_log: Vec::new(),
        }
    }
}

impl PlayQueueControllerState {
    pub fn play_item_at_index(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.item_count {
            return Err(VlcError::InvalidArg(format!(
                "play queue index {index} out of bounds (len={})",
                self.item_count
            )));
        }
        self.current_index = Some(index);
        self.action_log
            .push(SidebarActionEvent::PlayItemAtIndex(index));
        Ok(())
    }

    pub fn toggle_shuffle(&mut self) {
        self.playback_order = match self.playback_order {
            PlaylistPlaybackOrder::Normal => PlaylistPlaybackOrder::Random,
            PlaylistPlaybackOrder::Random => PlaylistPlaybackOrder::Normal,
        };
        self.action_log.push(SidebarActionEvent::ToggleShuffle);
    }

    pub fn cycle_repeat_mode(&mut self) {
        self.playback_repeat = match self.playback_repeat {
            PlaylistPlaybackRepeat::None => PlaylistPlaybackRepeat::Current,
            PlaylistPlaybackRepeat::Current => PlaylistPlaybackRepeat::All,
            PlaylistPlaybackRepeat::All => PlaylistPlaybackRepeat::None,
        };
        self.action_log.push(SidebarActionEvent::CycleRepeatMode);
    }

    pub fn clear_play_queue(&mut self) {
        self.item_count = 0;
        self.current_index = None;
        self.action_log.push(SidebarActionEvent::ClearPlayQueue);
    }
}

/// Pure-Rust representation of `VLCLibraryWindowPlayQueueSidebarViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryWindowPlayQueueSidebarViewController {
    pub nib_name: String,
    pub library_window_id: Option<String>,
    pub main_video_mode_enabled: bool,
    pub library_window_content_safe_top_inset: f64,
    pub use_system_symbols: bool,
    pub is_view_loaded: bool,

    pub play_queue_controller: PlayQueueControllerState,
    pub data_source: PlayQueueDataSourceState,
    pub title_label: TextFieldState,
    pub header_top_constraint: LayoutConstraint,
    pub scroll_view: ScrollViewState,
    pub drag_drop_view: DragDropViewState,
    pub open_media_button: ButtonState,
    pub footer_view: VisualEffectViewState,
    pub footer_separator: BoxSeparatorState,
    pub footer_leading_constraint: LayoutConstraint,
    pub footer_bottom_constraint: LayoutConstraint,
    pub button_stack: StackViewState,
    pub repeat_button: ButtonState,
    pub shuffle_button: ButtonState,
    pub sort_button: ButtonState,
    pub clear_button: ButtonState,

    pub sorting_menu_controller: Option<PlayQueueSortingMenuController>,
    pub observers: Vec<NotificationObserver>,
}

impl Default for LibraryWindowPlayQueueSidebarViewController {
    fn default() -> Self {
        Self {
            nib_name: PLAY_QUEUE_VIEW_NIB_NAME.to_string(),
            library_window_id: None,
            main_video_mode_enabled: false,
            library_window_content_safe_top_inset: 0.0,
            use_system_symbols: true,
            is_view_loaded: false,
            play_queue_controller: PlayQueueControllerState::default(),
            data_source: PlayQueueDataSourceState::default(),
            title_label: TextFieldState::default(),
            header_top_constraint: LayoutConstraint::default(),
            scroll_view: ScrollViewState {
                automatically_adjusts_content_insets: true,
                ..ScrollViewState::default()
            },
            drag_drop_view: DragDropViewState::default(),
            open_media_button: ButtonState::default(),
            footer_view: VisualEffectViewState::default(),
            footer_separator: BoxSeparatorState::default(),
            footer_leading_constraint: LayoutConstraint::default(),
            footer_bottom_constraint: LayoutConstraint::default(),
            button_stack: StackViewState::default(),
            repeat_button: ButtonState::default(),
            shuffle_button: ButtonState::default(),
            sort_button: ButtonState::default(),
            clear_button: ButtonState::default(),
            sorting_menu_controller: None,
            observers: Vec::new(),
        }
    }
}

impl LibraryWindowPlayQueueSidebarViewController {
    /// Mirrors `-[VLCLibraryWindowPlayQueueSidebarViewController initWithLibraryWindow:]`.
    pub fn init_with_library_window(library_window_id: impl Into<String>) -> Self {
        Self {
            library_window_id: Some(library_window_id.into()),
            ..Self::default()
        }
    }

    /// Mirrors `-[VLCLibraryWindowPlayQueueSidebarViewController viewDidLoad]`.
    pub fn view_did_load(&mut self) {
        self.is_view_loaded = true;
        self.data_source.connected_controller_id =
            Some(self.play_queue_controller.controller_id.clone());
        self.drag_drop_view.drop_target_id = self.library_window_id.clone();

        self.title_label.string_value = "Play Queue".to_string();
        self.title_label.font = FontRole::LibrarySubsectionHeader;
        self.open_media_button.title = "Open media...".to_string();

        self.update_header_inset();
        self.setup_footer();
        self.setup_scroll_view_gradient_mask();

        self.shuffle_button.tool_tip = "Shuffle".to_string();
        self.repeat_button.tool_tip = "Repeat".to_string();
        self.sort_button.tool_tip = "Sort Play Queue".to_string();
        self.clear_button.tool_tip = "Clear Play Queue".to_string();

        self.update_playback_mode_buttons();

        self.observers.clear();
        for name in [
            VLC_PLAYBACK_ORDER_CHANGED_NOTIFICATION,
            VLC_PLAYBACK_REPEAT_CHANGED_NOTIFICATION,
        ] {
            self.observers.push(NotificationObserver {
                notification_name: name.to_string(),
                object_id: self.play_queue_controller.controller_id.clone(),
            });
        }
    }

    /// Mirrors `-[VLCLibraryWindowPlayQueueSidebarViewController setMainVideoModeEnabled:]`.
    pub fn set_main_video_mode_enabled(&mut self, main_video_mode_enabled: bool) {
        self.main_video_mode_enabled = main_video_mode_enabled;
        self.update_header_inset();
    }

    /// Mirrors `-[VLCLibraryWindowPlayQueueSidebarViewController updateHeaderInset]`.
    pub fn update_header_inset(&mut self) {
        let inset = if self.main_video_mode_enabled {
            0.0
        } else {
            self.library_window_content_safe_top_inset
        };
        self.header_top_constraint.constant = inset + SMALL_SPACING;
    }

    /// Mirrors `-[VLCLibraryWindowPlayQueueSidebarViewController setupFooter]`.
    pub fn setup_footer(&mut self) {
        let glass = self.footer_view.uses_glass_effect;
        let margin = if glass { LARGE_SPACING } else { 0.0 };
        self.footer_leading_constraint.constant = margin;
        self.footer_bottom_constraint.constant = margin;
        self.footer_separator.hidden = glass;

        if glass {
            self.footer_view.corner_radius = Some(CGFLOAT_MAX_RADIUS);
        } else {
            self.footer_view.material = Some(VisualEffectMaterial::HeaderView);
        }

        self.button_stack.attached_to_footer = true;
        self.button_stack.fills_superview = true;

        let vertical = MEDIUM_SPACING;
        let horizontal = LARGE_SPACING;
        self.button_stack.edge_insets =
            EdgeInsets::new(vertical, horizontal, vertical, horizontal);

        let inset =
            self.footer_view.frame.height + margin + if glass { SMALL_SPACING } else { 0.0 };
        self.scroll_view.automatically_adjusts_content_insets = false;
        self.scroll_view.content_insets = EdgeInsets::new(0.0, 0.0, inset, 0.0);
    }

    /// Mirrors `-[VLCLibraryWindowPlayQueueSidebarViewController setupScrollViewGradientMask]`.
    pub fn setup_scroll_view_gradient_mask(&mut self) {
        self.scroll_view.wants_layer = true;
        self.scroll_view.gradient_mask = Some(GradientLayerState {
            colors: vec![ColorToken::Clear, ColorToken::White],
            frame: Rect::default(),
            locations: Vec::new(),
        });
    }

    /// Mirrors `-[VLCLibraryWindowPlayQueueSidebarViewController viewDidLayout]`.
    pub fn view_did_layout(&mut self) {
        let bounds = self.scroll_view.bounds;
        if bounds.height > 0.0 {
            if let Some(mask) = self.scroll_view.gradient_mask.as_mut() {
                mask.frame = bounds;
                mask.locations = vec![0.0, MEDIUM_SPACING / bounds.height];
            }
        }
    }

    /// Mirrors `-[VLCLibraryWindowPlayQueueSidebarViewController tableDoubleClickAction:]`.
    pub fn table_double_click_action(&mut self, selected_row: isize) -> VlcResult<()> {
        if selected_row >= 0 {
            self.play_queue_controller
                .play_item_at_index(selected_row as usize)?;
        }
        Ok(())
    }

    /// Mirrors `-[VLCLibraryWindowPlayQueueSidebarViewController openMedia:]`.
    pub fn open_media(&mut self) {
        self.play_queue_controller.open_file_requests += 1;
        self.play_queue_controller
            .action_log
            .push(SidebarActionEvent::OpenFileGeneric);
    }

    /// Mirrors `-[VLCLibraryWindowPlayQueueSidebarViewController shuffleAction:]`.
    pub fn shuffle_action(&mut self) {
        self.play_queue_controller.toggle_shuffle();
        self.update_playback_mode_buttons();
    }

    /// Mirrors `-[VLCLibraryWindowPlayQueueSidebarViewController repeatAction:]`.
    pub fn repeat_action(&mut self) {
        self.play_queue_controller.cycle_repeat_mode();
        self.update_playback_mode_buttons();
    }

    /// Mirrors `-[VLCLibraryWindowPlayQueueSidebarViewController updatePlaybackModeButtons:]`.
    pub fn update_playback_mode_buttons(&mut self) {
        let shuffle =
            self.play_queue_controller.playback_order == PlaylistPlaybackOrder::Random;
        let repeat = self.play_queue_controller.playback_repeat;
        let repeat_one = repeat == PlaylistPlaybackRepeat::Current;
        let repeating = repeat != PlaylistPlaybackRepeat::None;

        if self.use_system_symbols {
            self.shuffle_button.image = Some(ImageSpec::SystemSymbol {
                name: "shuffle".to_string(),
                accessibility_description: self.shuffle_button.tool_tip.clone(),
            });
            self.shuffle_button.content_tint_color =
                if shuffle { Some(ColorToken::VlcAccent) } else { None };

            self.repeat_button.image = Some(ImageSpec::SystemSymbol {
                name: if repeat_one { "repeat.1" } else { "repeat" }.to_string(),
                accessibility_description: if repeat_one {
                    "Repeat One".to_string()
                } else {
                    self.repeat_button.tool_tip.clone()
                },
            });
            self.repeat_button.content_tint_color = if repeating {
                Some(ColorToken::VlcAccent)
            } else {
                None
            };
        } else {
            self.shuffle_button.image = Some(if shuffle {
                ImageSpec::NamedTinted {
                    name: "VLCShuffleOnImage".to_string(),
                    tint: ColorToken::VlcAccent,
                }
            } else {
                ImageSpec::Named {
                    name: "VLCShuffleOffImage".to_string(),
                }
            });
            self.shuffle_button.content_tint_color = None;

            let repeat_image_name = if repeat_one {
                "VLCRepeatOneImage"
            } else {
                "VLCRepeatAllImage"
            };
            self.repeat_button.image = Some(if repeating {
                ImageSpec::NamedTinted {
                    name: repeat_image_name.to_string(),
                    tint: ColorToken::VlcAccent,
                }
            } else {
                ImageSpec::Named {
                    name: "VLCRepeatOffImage".to_string(),
                }
            });
            self.repeat_button.content_tint_color = None;
        }
    }

    /// Mirrors `-[VLCLibraryWindowPlayQueueSidebarViewController sortPlayQueue:]`.
    pub fn sort_play_queue(&mut self, sender_view_id: Option<&str>) {
        let menu_controller = self
            .sorting_menu_controller
            .get_or_insert_with(PlayQueueSortingMenuController::new);
        menu_controller.pop_up_context_menu(sender_view_id);
        self.play_queue_controller
            .action_log
            .push(SidebarActionEvent::ShowSortingMenu {
                anchor_view: sender_view_id.map(ToOwned::to_owned),
            });
    }

    /// Mirrors `-[VLCLibraryWindowPlayQueueSidebarViewController clearPlayQueue:]`.
    pub fn clear_play_queue(&mut self) {
        self.play_queue_controller.clear_play_queue();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_view_did_load_initial_state_and_header_insets() {
        let mut vc = LibraryWindowPlayQueueSidebarViewController::init_with_library_window("win-1");
        vc.library_window_content_safe_top_inset = 32.0;
        vc.view_did_load();

        assert!(vc.is_view_loaded);
        assert_eq!(vc.nib_name, PLAY_QUEUE_VIEW_NIB_NAME);
        assert_eq!(
            vc.data_source.connected_controller_id.as_deref(),
            Some("VLCPlayQueueController.shared")
        );
        assert_eq!(vc.drag_drop_view.drop_target_id.as_deref(), Some("win-1"));
        assert_eq!(vc.title_label.string_value, "Play Queue");
        assert_eq!(vc.title_label.font, FontRole::LibrarySubsectionHeader);
        assert_eq!(vc.open_media_button.title, "Open media...");
        assert_eq!(vc.shuffle_button.tool_tip, "Shuffle");
        assert_eq!(vc.repeat_button.tool_tip, "Repeat");
        assert_eq!(vc.sort_button.tool_tip, "Sort Play Queue");
        assert_eq!(vc.clear_button.tool_tip, "Clear Play Queue");
        assert_eq!(vc.header_top_constraint.constant, 32.0 + SMALL_SPACING);
        assert_eq!(vc.observers.len(), 2);
        assert_eq!(
            vc.observers[0].notification_name,
            VLC_PLAYBACK_ORDER_CHANGED_NOTIFICATION
        );
        assert_eq!(
            vc.observers[1].notification_name,
            VLC_PLAYBACK_REPEAT_CHANGED_NOTIFICATION
        );

        vc.set_main_video_mode_enabled(true);
        assert_eq!(vc.header_top_constraint.constant, SMALL_SPACING);
        vc.set_main_video_mode_enabled(false);
        assert_eq!(vc.header_top_constraint.constant, 36.0);
    }

    #[test]
    fn test_setup_footer_glass_and_standard_modes() {
        let mut glass_vc = LibraryWindowPlayQueueSidebarViewController::default();
        glass_vc.footer_view.uses_glass_effect = true;
        glass_vc.footer_view.frame = Rect::new(0.0, 0.0, 300.0, 44.0);
        glass_vc.setup_footer();

        assert_eq!(glass_vc.footer_leading_constraint.constant, LARGE_SPACING);
        assert_eq!(glass_vc.footer_bottom_constraint.constant, LARGE_SPACING);
        assert!(glass_vc.footer_separator.hidden);
        assert_eq!(glass_vc.footer_view.corner_radius, Some(CGFLOAT_MAX_RADIUS));
        assert_eq!(glass_vc.footer_view.material, None);
        assert!(glass_vc.button_stack.attached_to_footer);
        assert!(glass_vc.button_stack.fills_superview);
        assert_eq!(
            glass_vc.button_stack.edge_insets,
            EdgeInsets::new(MEDIUM_SPACING, LARGE_SPACING, MEDIUM_SPACING, LARGE_SPACING)
        );
        assert!(!glass_vc.scroll_view.automatically_adjusts_content_insets);
        assert_eq!(
            glass_vc.scroll_view.content_insets,
            EdgeInsets::new(0.0, 0.0, 44.0 + LARGE_SPACING + SMALL_SPACING, 0.0)
        );

        let mut std_vc = LibraryWindowPlayQueueSidebarViewController::default();
        std_vc.footer_view.uses_glass_effect = false;
        std_vc.footer_view.frame = Rect::new(0.0, 0.0, 300.0, 40.0);
        std_vc.setup_footer();

        assert_eq!(std_vc.footer_leading_constraint.constant, 0.0);
        assert_eq!(std_vc.footer_bottom_constraint.constant, 0.0);
        assert!(!std_vc.footer_separator.hidden);
        assert_eq!(std_vc.footer_view.corner_radius, None);
        assert_eq!(
            std_vc.footer_view.material,
            Some(VisualEffectMaterial::HeaderView)
        );
        assert_eq!(
            std_vc.scroll_view.content_insets,
            EdgeInsets::new(0.0, 0.0, 40.0, 0.0)
        );
    }

    #[test]
    fn test_view_did_layout_scroll_gradient_mask() {
        let mut vc = LibraryWindowPlayQueueSidebarViewController::default();
        vc.setup_scroll_view_gradient_mask();
        assert!(vc.scroll_view.wants_layer);

        // Zero-height bounds should leave gradient frame/locations untouched.
        vc.scroll_view.bounds = Rect::new(0.0, 0.0, 280.0, 0.0);
        vc.view_did_layout();
        let mask = vc.scroll_view.gradient_mask.as_ref().unwrap();
        assert!(mask.locations.is_empty());

        vc.scroll_view.bounds = Rect::new(0.0, 0.0, 280.0, 400.0);
        vc.view_did_layout();
        let mask = vc.scroll_view.gradient_mask.as_ref().unwrap();
        assert_eq!(mask.colors, vec![ColorToken::Clear, ColorToken::White]);
        assert_eq!(mask.frame, Rect::new(0.0, 0.0, 280.0, 400.0));
        assert_eq!(mask.locations, vec![0.0, MEDIUM_SPACING / 400.0]);
    }

    #[test]
    fn test_playback_mode_buttons_sf_symbols_and_legacy() {
        let mut vc = LibraryWindowPlayQueueSidebarViewController::default();
        vc.view_did_load();

        // Default: Normal + Repeat::None -> no tint, "repeat"
        assert_eq!(vc.shuffle_button.content_tint_color, None);
        assert_eq!(vc.repeat_button.content_tint_color, None);
        assert_eq!(
            vc.repeat_button.image,
            Some(ImageSpec::SystemSymbol {
                name: "repeat".to_string(),
                accessibility_description: "Repeat".to_string(),
            })
        );

        // Toggle shuffle and cycle repeat -> Random + Repeat::Current
        vc.shuffle_action();
        vc.repeat_action();
        assert_eq!(
            vc.shuffle_button.content_tint_color,
            Some(ColorToken::VlcAccent)
        );
        assert_eq!(
            vc.repeat_button.content_tint_color,
            Some(ColorToken::VlcAccent)
        );
        assert_eq!(
            vc.repeat_button.image,
            Some(ImageSpec::SystemSymbol {
                name: "repeat.1".to_string(),
                accessibility_description: "Repeat One".to_string(),
            })
        );

        // Legacy macOS < 11 mode
        vc.use_system_symbols = false;
        vc.repeat_action(); // Current -> All
        assert_eq!(
            vc.shuffle_button.image,
            Some(ImageSpec::NamedTinted {
                name: "VLCShuffleOnImage".to_string(),
                tint: ColorToken::VlcAccent,
            })
        );
        assert_eq!(
            vc.repeat_button.image,
            Some(ImageSpec::NamedTinted {
                name: "VLCRepeatAllImage".to_string(),
                tint: ColorToken::VlcAccent,
            })
        );

        vc.shuffle_action(); // Random -> Normal
        vc.repeat_action(); // All -> None
        assert_eq!(
            vc.shuffle_button.image,
            Some(ImageSpec::Named {
                name: "VLCShuffleOffImage".to_string(),
            })
        );
        assert_eq!(
            vc.repeat_button.image,
            Some(ImageSpec::Named {
                name: "VLCRepeatOffImage".to_string(),
            })
        );
    }

    #[test]
    fn test_play_queue_actions_and_sorting_menu() {
        let mut vc = LibraryWindowPlayQueueSidebarViewController::default();
        vc.play_queue_controller.item_count = 3;
        vc.view_did_load();

        // Negative row is ignored cleanly
        assert!(vc.table_double_click_action(-1).is_ok());
        assert_eq!(vc.play_queue_controller.current_index, None);

        // Valid double click plays item
        assert!(vc.table_double_click_action(2).is_ok());
        assert_eq!(vc.play_queue_controller.current_index, Some(2));

        // Out-of-bounds positive row returns InvalidArg
        assert!(vc.table_double_click_action(5).is_err());

        vc.open_media();
        assert_eq!(vc.play_queue_controller.open_file_requests, 1);

        assert!(vc.sorting_menu_controller.is_none());
        vc.sort_play_queue(Some("sortButton"));
        let menu = vc.sorting_menu_controller.as_ref().unwrap();
        assert_eq!(menu.popup_count, 1);
        assert_eq!(menu.last_popup_anchor.as_deref(), Some("sortButton"));
        assert_eq!(menu.menu_items.len(), 13);

        vc.clear_play_queue();
        assert_eq!(vc.play_queue_controller.item_count, 0);
        assert_eq!(vc.play_queue_controller.current_index, None);
    }
}
