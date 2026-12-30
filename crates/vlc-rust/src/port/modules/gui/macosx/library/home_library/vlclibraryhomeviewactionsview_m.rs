//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewActionsView.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/home-library/VLCLibraryHomeViewActionsView.m`
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per VideoLAN VLC upstream headers)
//!
//! This module preserves the layout constraints, typography responsiveness,
//! dashed drop-target drawing specification, drag-and-drop highlight state
//! machine, pasteboard dispatch, accessibility metadata, and main-menu action
//! routing of `VLCLibraryHomeViewActionsView` in 100% safe, self-contained Rust.

use crate::prelude::*;

/// Upstream `VLCUIUnits` constants referenced by `VLCLibraryHomeViewActionsView.m`.
pub mod ui_units {
    pub const SMALL_SPACING: f64 = 4.0;
    pub const MEDIUM_SPACING: f64 = 8.0;
    pub const LARGE_SPACING: f64 = 16.0;
    pub const EXTRA_LARGE_SPACING: f64 = LARGE_SPACING + MEDIUM_SPACING; // 24.0
    pub const EXTRA_SMALL_SPACING: f64 = SMALL_SPACING / 2.0; // 2.0
    pub const BORDER_THICKNESS: f64 = 1.0;
    pub const DASHED_BORDER_DASH_LENGTH: f64 = SMALL_SPACING + EXTRA_SMALL_SPACING; // 6.0
    pub const DASHED_BORDER_DASH_SPACING: f64 = SMALL_SPACING + BORDER_THICKNESS; // 5.0
    pub const LARGE_ILLUSTRATION_SIZE: f64 = LARGE_SPACING * 4.0; // 64.0
    pub const LARGE_ACTION_BUTTON_HEIGHT: f64 = 56.0;
    pub const ACTION_GRID_ROW_SPACING: f64 = MEDIUM_SPACING + SMALL_SPACING; // 12.0
    pub const LIBRARY_HOME_ACTIONS_MINIMUM_HEIGHT: f64 =
        LARGE_ACTION_BUTTON_HEIGHT * 2.0 + MEDIUM_SPACING + LARGE_SPACING * 2.0; // 152.0
    pub const LIBRARY_HOME_ACTIONS_NARROW_WIDTH_THRESHOLD: f64 = 600.0;
    pub const LIBRARY_HOME_ACTIONS_GRID_WIDTH_MULTIPLIER: f64 = 0.52;
    pub const LIBRARY_HOME_ACTIONS_LOGO_WIDTH_MULTIPLIER: f64 = 0.22;
}

/// Upstream localized string literals (English source strings passed to `_NS(...)`).
pub mod strings {
    pub const DROP_TITLE_TEXT: &str = "Drop anything here";
    pub const DROP_DETAIL_TEXT: &str = "Files, folders, discs and links.";
    pub const DROP_HINT_TEXT: &str = "Your content will be added to the play queue.";
    pub const OPEN_FILE_BUTTON_TITLE: &str = "Open file";
    pub const OPEN_DISC_BUTTON_TITLE: &str = "Open disc";
    pub const OPEN_URL_BUTTON_TITLE: &str = "Open stream";
    pub const OPEN_CAPTURE_DEVICE_BUTTON_TITLE: &str = "Open capture device";
}

/// 2D rectangle matching AppKit `NSRect` (`origin` + `size`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self { x, y, width, height }
    }

    /// Mirrors `NSWidth(rect)`.
    pub const fn width(self) -> f64 {
        self.width
    }

    /// Mirrors `NSInsetRect(rect, dx, dy)`.
    pub fn inset(self, dx: f64, dy: f64) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            width: (self.width - 2.0 * dx).max(0.0),
            height: (self.height - 2.0 * dy).max(0.0),
        }
    }
}

/// AppKit `NSLayoutPriority` values used in `setupLayout`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LayoutPriority {
    DefaultLow = 250,
    DragThatCannotResizeWindow = 490,
    Required = 1000,
}

/// AppKit `NSLayoutConstraintOrientation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutOrientation {
    Horizontal,
    Vertical,
}

/// Semantic font tokens used in `awakeFromNib` and `updateDropTitleFont`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontToken {
    LibraryCompactSectionHeader,
    LibrarySectionHeader,
    SystemRegular,
}

/// Semantic color tokens used in `awakeFromNib` and `drawRect:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorToken {
    SecondaryLabel,
    DropTargetHighlight,
    DropTargetBackground,
    Accent,
    DropTargetBorder,
}

/// Identifies the three drop-area text fields observed for frame changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DropTextFieldId {
    Title,
    Detail,
    Hint,
}

/// State of a text field configured in `awakeFromNib` and updated in `dropTextFieldFrameChanged:`.
#[derive(Debug, Clone, PartialEq)]
pub struct TextFieldState {
    pub id: DropTextFieldId,
    pub string_value: String,
    pub font: FontToken,
    pub text_color: Option<ColorToken>,
    pub maximum_number_of_lines: usize,
    pub posts_frame_changed_notifications: bool,
    pub frame: Rect,
    pub alignment_inset_x: f64,
    pub preferred_max_layout_width: Option<f64>,
    pub intrinsic_content_size_invalidated: bool,
}

impl TextFieldState {
    fn new(id: DropTextFieldId) -> Self {
        Self {
            id,
            string_value: String::new(),
            font: FontToken::SystemRegular,
            text_color: None,
            maximum_number_of_lines: 1,
            posts_frame_changed_notifications: false,
            frame: Rect::default(),
            alignment_inset_x: 0.0,
            preferred_max_layout_width: None,
            intrinsic_content_size_invalidated: false,
        }
    }

    /// Computes `[textField alignmentRectForFrame:textField.frame]` width.
    pub fn alignment_rect_width(&self) -> f64 {
        self.frame.inset(self.alignment_inset_x, 0.0).width()
    }
}

/// Action buttons hosted in `actionGridStackView`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionButtonKind {
    OpenFile,
    OpenDisc,
    OpenUrl,
    OpenCaptureDevice,
}

/// State of an action button configured in `awakeFromNib` and `setupLayout`.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionButtonState {
    pub kind: ActionButtonKind,
    pub title: String,
    pub accessibility_label: String,
    pub tool_tip: String,
    pub fixed_height: Option<f64>,
}

impl ActionButtonState {
    fn new(kind: ActionButtonKind) -> Self {
        Self {
            kind,
            title: String::new(),
            accessibility_label: String::new(),
            tool_tip: String::new(),
            fixed_height: None,
        }
    }
}

/// Mirrors `NSImageView` logo constraints and image assignment.
#[derive(Debug, Clone, PartialEq)]
pub struct LogoImageViewState {
    pub image_name: Option<String>,
    pub compression_resistance_horizontal: LayoutPriority,
    pub compression_resistance_vertical: LayoutPriority,
    pub max_width: Option<f64>,
    pub max_width_relative_to_intro_multiplier: Option<f64>,
}

impl Default for LogoImageViewState {
    fn default() -> Self {
        Self {
            image_name: None,
            compression_resistance_horizontal: LayoutPriority::Required,
            compression_resistance_vertical: LayoutPriority::Required,
            max_width: None,
            max_width_relative_to_intro_multiplier: None,
        }
    }
}

/// Layout anchors for the two primary stack views (`introductionStackView`, `actionGridStackView`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StackViewLayoutState {
    pub vertical_hugging: Option<LayoutPriority>,
    pub leading_constant: Option<f64>,
    pub trailing_constant: Option<f64>,
    pub leading_from_intro_constant: Option<f64>,
    pub width_multiplier: Option<f64>,
    pub width_constant: Option<f64>,
    pub centered_vertically: bool,
    pub min_top_inset: Option<f64>,
    pub min_bottom_inset: Option<f64>,
}

/// Row configuration inside `actionGridStackView`.
#[derive(Debug, Clone, PartialEq)]
pub struct ActionGridRowState {
    pub spacing: f64,
    pub buttons: Vec<ActionButtonKind>,
}

/// Declarative summary of the Auto Layout constraints installed by `setupLayout`.
#[derive(Debug, Clone, PartialEq)]
pub struct HomeViewLayoutSpec {
    pub min_height: f64,
    pub preferred_height: f64,
    pub preferred_height_priority: LayoutPriority,
    pub horizontal_inset: f64,
    pub vertical_inset: f64,
    pub introduction_stack: StackViewLayoutState,
    pub action_grid_stack: StackViewLayoutState,
    pub action_grid_rows: Vec<ActionGridRowState>,
    pub active_constraint_count: usize,
}

impl Default for HomeViewLayoutSpec {
    fn default() -> Self {
        Self {
            min_height: 0.0,
            preferred_height: 0.0,
            preferred_height_priority: LayoutPriority::Required,
            horizontal_inset: 0.0,
            vertical_inset: 0.0,
            introduction_stack: StackViewLayoutState::default(),
            action_grid_stack: StackViewLayoutState::default(),
            action_grid_rows: vec![
                ActionGridRowState {
                    spacing: 0.0,
                    buttons: vec![ActionButtonKind::OpenFile, ActionButtonKind::OpenDisc],
                },
                ActionGridRowState {
                    spacing: 0.0,
                    buttons: vec![
                        ActionButtonKind::OpenUrl,
                        ActionButtonKind::OpenCaptureDevice,
                    ],
                },
            ],
            active_constraint_count: 0,
        }
    }
}

/// Render command output produced by `drawRect:`.
#[derive(Debug, Clone, PartialEq)]
pub struct DropBorderDrawSpec {
    pub dirty_rect: Rect,
    pub rounded_rect: Rect,
    pub corner_radius_x: f64,
    pub corner_radius_y: f64,
    pub fill_color: ColorToken,
    pub stroke_color: ColorToken,
    pub line_width: f64,
    pub dash_pattern: [f64; 2],
    pub dash_phase: f64,
}

/// Subset of AppKit `NSDragOperation` bitflags used by drag-and-drop handlers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragOperation {
    None,
    Copy,
    Link,
    Generic,
}

/// Pasteboard items dropped onto the view.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PasteboardData {
    pub items: Vec<String>,
}

impl PasteboardData {
    pub fn new(items: Vec<String>) -> Self {
        Self { items }
    }

    /// Validates and extracts non-empty play-queue candidates from a drag pasteboard.
    pub fn valid_play_queue_items(&self) -> VlcResult<Vec<&str>> {
        let valid: Vec<&str> = self
            .items
            .iter()
            .map(String::as_str)
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .collect();
        if valid.is_empty() {
            return Err(VlcError::InvalidArg(
                "drag pasteboard contains no valid play queue items".to_string(),
            ));
        }
        Ok(valid)
    }
}

/// Main-menu actions triggered by the four action buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainMenuCommand {
    IntfOpenFile,
    IntfOpenDisc,
    IntfOpenNet,
    IntfOpenCapture,
}

/// Trait abstracting `VLCMainMenu` dispatch and `VLCFileDragRecognisingView` pasteboard handling.
pub trait HomeViewActionsDelegate {
    fn handle_pasteboard_as_play_queue_items(&mut self, pasteboard: &PasteboardData) -> bool;
    fn dispatch_main_menu_command(&mut self, command: MainMenuCommand);
}

/// Default in-memory delegate recording dispatched commands and queued drop items.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecordingHomeViewActionsDelegate {
    pub queued_items: Vec<String>,
    pub dispatched_commands: Vec<MainMenuCommand>,
}

impl HomeViewActionsDelegate for RecordingHomeViewActionsDelegate {
    fn handle_pasteboard_as_play_queue_items(&mut self, pasteboard: &PasteboardData) -> bool {
        match pasteboard.valid_play_queue_items() {
            Ok(items) => {
                self.queued_items.extend(items.into_iter().map(str::to_owned));
                true
            }
            Err(_) => false,
        }
    }

    fn dispatch_main_menu_command(&mut self, command: MainMenuCommand) {
        self.dispatched_commands.push(command);
    }
}

/// Pure-Rust representation of `VLCLibraryHomeViewActionsView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewActionsView {
    pub bounds: Rect,
    pub drag_highlighted: bool,
    pub needs_display: bool,
    pub drop_target_attached: bool,
    pub observing_text_field_frames: bool,
    pub logo_image_view: LogoImageViewState,
    pub drop_title_text_field: TextFieldState,
    pub drop_detail_text_field: TextFieldState,
    pub drop_hint_text_field: TextFieldState,
    pub open_file_button: ActionButtonState,
    pub open_disc_button: ActionButtonState,
    pub open_url_button: ActionButtonState,
    pub open_capture_device_button: ActionButtonState,
    pub layout: HomeViewLayoutSpec,
    pub accessibility_label: String,
    pub accessibility_help: String,
    /// Superclass drag acceptance behavior (`[super draggingEntered:]` / `[super performDragOperation:]`).
    pub accepts_drag_operation: DragOperation,
    pub last_drawn_spec: Option<DropBorderDrawSpec>,
}

/// Upstream Objective-C symbol alias.
pub type VLCLibraryHomeViewActionsView = VlcLibraryHomeViewActionsView;

impl Default for VlcLibraryHomeViewActionsView {
    fn default() -> Self {
        Self::new(Rect::new(
            0.0,
            0.0,
            800.0,
            ui_units::LIBRARY_HOME_ACTIONS_MINIMUM_HEIGHT,
        ))
    }
}

impl VlcLibraryHomeViewActionsView {
    /// Creates a new un-nib-awakened view with the given initial bounds.
    pub fn new(bounds: Rect) -> Self {
        Self {
            bounds,
            drag_highlighted: false,
            needs_display: false,
            drop_target_attached: false,
            observing_text_field_frames: false,
            logo_image_view: LogoImageViewState::default(),
            drop_title_text_field: TextFieldState::new(DropTextFieldId::Title),
            drop_detail_text_field: TextFieldState::new(DropTextFieldId::Detail),
            drop_hint_text_field: TextFieldState::new(DropTextFieldId::Hint),
            open_file_button: ActionButtonState::new(ActionButtonKind::OpenFile),
            open_disc_button: ActionButtonState::new(ActionButtonKind::OpenDisc),
            open_url_button: ActionButtonState::new(ActionButtonKind::OpenUrl),
            open_capture_device_button: ActionButtonState::new(
                ActionButtonKind::OpenCaptureDevice,
            ),
            layout: HomeViewLayoutSpec::default(),
            accessibility_label: String::new(),
            accessibility_help: String::new(),
            accepts_drag_operation: DragOperation::Copy,
            last_drawn_spec: None,
        }
    }

    /// Mirrors `- (void)dealloc` (`[NSNotificationCenter.defaultCenter removeObserver:self]`).
    pub fn dealloc_view(&mut self) {
        self.observing_text_field_frames = false;
    }

    /// Mirrors `- (void)awakeFromNib`.
    pub fn awake_from_nib(&mut self) {
        self.setup_layout();

        self.drop_target_attached = true;
        self.logo_image_view.image_name = Some("VLCAppIconImage".to_string());
        self.drop_title_text_field.string_value = strings::DROP_TITLE_TEXT.to_string();
        self.update_drop_title_font();

        self.drop_detail_text_field.string_value = strings::DROP_DETAIL_TEXT.to_string();
        self.drop_hint_text_field.string_value = strings::DROP_HINT_TEXT.to_string();
        self.drop_detail_text_field.font = FontToken::SystemRegular;
        self.drop_hint_text_field.font = FontToken::SystemRegular;
        self.drop_detail_text_field.text_color = Some(ColorToken::SecondaryLabel);
        self.drop_hint_text_field.text_color = Some(ColorToken::SecondaryLabel);

        for text_field in [
            &mut self.drop_title_text_field,
            &mut self.drop_detail_text_field,
            &mut self.drop_hint_text_field,
        ] {
            text_field.maximum_number_of_lines = 0;
            text_field.posts_frame_changed_notifications = true;
        }
        self.observing_text_field_frames = true;

        self.open_file_button.title = strings::OPEN_FILE_BUTTON_TITLE.to_string();
        self.open_disc_button.title = strings::OPEN_DISC_BUTTON_TITLE.to_string();
        self.open_url_button.title = strings::OPEN_URL_BUTTON_TITLE.to_string();
        self.open_capture_device_button.title =
            strings::OPEN_CAPTURE_DEVICE_BUTTON_TITLE.to_string();

        for button in [
            &mut self.open_file_button,
            &mut self.open_disc_button,
            &mut self.open_url_button,
            &mut self.open_capture_device_button,
        ] {
            button.accessibility_label = button.title.clone();
            button.tool_tip = button.title.clone();
        }

        self.accessibility_label = self.drop_title_text_field.string_value.clone();
        self.accessibility_help = self.drop_detail_text_field.string_value.clone();
    }

    /// Mirrors `- (void)setupLayout`.
    pub fn setup_layout(&mut self) {
        let horizontal_inset = ui_units::EXTRA_LARGE_SPACING;
        let vertical_inset = ui_units::LARGE_SPACING;
        let minimum_height = ui_units::LIBRARY_HOME_ACTIONS_MINIMUM_HEIGHT;

        self.logo_image_view.compression_resistance_horizontal =
            LayoutPriority::DragThatCannotResizeWindow;
        self.logo_image_view.compression_resistance_vertical =
            LayoutPriority::DragThatCannotResizeWindow;
        self.logo_image_view.max_width = Some(ui_units::LARGE_ILLUSTRATION_SIZE);
        self.logo_image_view.max_width_relative_to_intro_multiplier =
            Some(ui_units::LIBRARY_HOME_ACTIONS_LOGO_WIDTH_MULTIPLIER);

        self.layout.min_height = minimum_height;
        self.layout.preferred_height = minimum_height;
        self.layout.preferred_height_priority = LayoutPriority::DefaultLow;
        self.layout.horizontal_inset = horizontal_inset;
        self.layout.vertical_inset = vertical_inset;

        self.layout.introduction_stack = StackViewLayoutState {
            vertical_hugging: Some(LayoutPriority::DefaultLow),
            leading_constant: Some(horizontal_inset),
            trailing_constant: None,
            leading_from_intro_constant: None,
            width_multiplier: None,
            width_constant: None,
            centered_vertically: true,
            min_top_inset: Some(vertical_inset),
            min_bottom_inset: Some(vertical_inset),
        };

        self.layout.action_grid_stack = StackViewLayoutState {
            vertical_hugging: None,
            leading_constant: None,
            trailing_constant: Some(-horizontal_inset),
            leading_from_intro_constant: Some(horizontal_inset),
            width_multiplier: Some(ui_units::LIBRARY_HOME_ACTIONS_GRID_WIDTH_MULTIPLIER),
            width_constant: Some(-horizontal_inset),
            centered_vertically: true,
            min_top_inset: Some(vertical_inset),
            min_bottom_inset: Some(vertical_inset),
        };

        for row in &mut self.layout.action_grid_rows {
            row.spacing = ui_units::ACTION_GRID_ROW_SPACING;
        }
        for button in [
            &mut self.open_file_button,
            &mut self.open_disc_button,
            &mut self.open_url_button,
            &mut self.open_capture_device_button,
        ] {
            button.fixed_height = Some(ui_units::LARGE_ACTION_BUTTON_HEIGHT);
        }

        // 8 top-level constraints + 2*(3 stack constraints) + 4 button height constraints = 18.
        self.layout.active_constraint_count = 8 + 6 + 4;
    }

    /// Mirrors `- (void)updateDropTitleFont`.
    pub fn update_drop_title_font(&mut self) {
        let title_font =
            if self.bounds.width() < ui_units::LIBRARY_HOME_ACTIONS_NARROW_WIDTH_THRESHOLD {
                FontToken::LibraryCompactSectionHeader
            } else {
                FontToken::LibrarySectionHeader
            };

        if self.drop_title_text_field.font != title_font {
            self.drop_title_text_field.font = title_font;
        }
    }

    /// Mirrors `- (void)dropTextFieldFrameChanged:(NSNotification *)notification`.
    pub fn drop_text_field_frame_changed(
        &mut self,
        target: DropTextFieldId,
        new_frame: Rect,
    ) {
        if !self.observing_text_field_frames {
            return;
        }
        self.update_drop_title_font();

        let text_field = match target {
            DropTextFieldId::Title => &mut self.drop_title_text_field,
            DropTextFieldId::Detail => &mut self.drop_detail_text_field,
            DropTextFieldId::Hint => &mut self.drop_hint_text_field,
        };
        text_field.frame = new_frame;
        let width = text_field.alignment_rect_width();
        if width > 0.0 && text_field.preferred_max_layout_width != Some(width) {
            text_field.preferred_max_layout_width = Some(width);
            text_field.intrinsic_content_size_invalidated = true;
        }
    }

    /// Mirrors `- (void)drawRect:(NSRect)dirtyRect`.
    pub fn draw_rect(&mut self, dirty_rect: Rect) -> DropBorderDrawSpec {
        let border_thickness = ui_units::BORDER_THICKNESS;
        let rounded_rect = self.bounds.inset(border_thickness, border_thickness);
        let fill_color = if self.drag_highlighted {
            ColorToken::DropTargetHighlight
        } else {
            ColorToken::DropTargetBackground
        };
        let stroke_color = if self.drag_highlighted {
            ColorToken::Accent
        } else {
            ColorToken::DropTargetBorder
        };
        let line_width = if self.drag_highlighted {
            border_thickness * 2.0
        } else {
            border_thickness
        };

        let spec = DropBorderDrawSpec {
            dirty_rect,
            rounded_rect,
            corner_radius_x: ui_units::LARGE_SPACING,
            corner_radius_y: ui_units::LARGE_SPACING,
            fill_color,
            stroke_color,
            line_width,
            dash_pattern: [
                ui_units::DASHED_BORDER_DASH_LENGTH,
                ui_units::DASHED_BORDER_DASH_SPACING,
            ],
            dash_phase: 0.0,
        };
        self.needs_display = false;
        self.last_drawn_spec = Some(spec.clone());
        spec
    }

    /// Mirrors `- (void)setDragHighlighted:(BOOL)dragHighlighted`.
    pub fn set_drag_highlighted(&mut self, drag_highlighted: bool) {
        if self.drag_highlighted == drag_highlighted {
            return;
        }
        self.drag_highlighted = drag_highlighted;
        self.needs_display = true;
    }

    /// Mirrors `- (NSDragOperation)draggingEntered:(id<NSDraggingInfo>)sender`.
    pub fn dragging_entered(&mut self, pasteboard: &PasteboardData) -> DragOperation {
        let operation = if pasteboard.valid_play_queue_items().is_ok() {
            self.accepts_drag_operation
        } else {
            DragOperation::None
        };
        self.set_drag_highlighted(operation != DragOperation::None);
        operation
    }

    /// Mirrors `- (NSDragOperation)draggingUpdated:(id<NSDraggingInfo>)sender`.
    pub fn dragging_updated(&mut self, pasteboard: &PasteboardData) -> DragOperation {
        self.dragging_entered(pasteboard)
    }

    /// Mirrors `- (void)draggingExited:(id<NSDraggingInfo>)sender`.
    pub fn dragging_exited(&mut self) {
        self.set_drag_highlighted(false);
    }

    /// Mirrors `- (void)draggingEnded:(id<NSDraggingInfo>)sender`.
    pub fn dragging_ended(&mut self) {
        self.set_drag_highlighted(false);
    }

    /// Mirrors `- (void)concludeDragOperation:(id<NSDraggingInfo>)sender`.
    pub fn conclude_drag_operation(&mut self) {
        self.set_drag_highlighted(false);
    }

    /// Mirrors `- (BOOL)performDragOperation:(id<NSDraggingInfo>)sender`.
    pub fn perform_drag_operation<D: HomeViewActionsDelegate>(
        &mut self,
        pasteboard: &PasteboardData,
        delegate: &mut D,
    ) -> bool {
        self.set_drag_highlighted(false);
        if !self.drop_target_attached {
            return false;
        }
        self.handle_pasteboard_from_drag_session(pasteboard, delegate)
    }

    /// Mirrors `- (BOOL)handlePasteBoardFromDragSession:(NSPasteboard *)pasteboard`.
    pub fn handle_pasteboard_from_drag_session<D: HomeViewActionsDelegate>(
        &self,
        pasteboard: &PasteboardData,
        delegate: &mut D,
    ) -> bool {
        delegate.handle_pasteboard_as_play_queue_items(pasteboard)
    }

    /// Mirrors `- (void)viewDidChangeEffectiveAppearance`.
    pub fn view_did_change_effective_appearance(&mut self) {
        self.needs_display = true;
    }

    /// Mirrors `- (IBAction)openFileAction:(id)sender`.
    pub fn open_file_action<D: HomeViewActionsDelegate>(&self, delegate: &mut D) {
        delegate.dispatch_main_menu_command(MainMenuCommand::IntfOpenFile);
    }

    /// Mirrors `- (IBAction)openDiscAction:(id)sender`.
    pub fn open_disc_action<D: HomeViewActionsDelegate>(&self, delegate: &mut D) {
        delegate.dispatch_main_menu_command(MainMenuCommand::IntfOpenDisc);
    }

    /// Mirrors `- (IBAction)openUrlAction:(id)sender`.
    pub fn open_url_action<D: HomeViewActionsDelegate>(&self, delegate: &mut D) {
        delegate.dispatch_main_menu_command(MainMenuCommand::IntfOpenNet);
    }

    /// Mirrors `- (IBAction)openCaptureDeviceAction:(id)sender`.
    pub fn open_capture_device_action<D: HomeViewActionsDelegate>(&self, delegate: &mut D) {
        delegate.dispatch_main_menu_command(MainMenuCommand::IntfOpenCapture);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn awake_from_nib_populates_strings_accessibility_and_layout() {
        let mut view = VlcLibraryHomeViewActionsView::new(Rect::new(0.0, 0.0, 720.0, 200.0));
        view.awake_from_nib();

        assert!(view.drop_target_attached);
        assert!(view.observing_text_field_frames);
        assert_eq!(
            view.logo_image_view.image_name.as_deref(),
            Some("VLCAppIconImage")
        );
        assert_eq!(
            view.drop_title_text_field.string_value,
            strings::DROP_TITLE_TEXT
        );
        assert_eq!(view.drop_title_text_field.font, FontToken::LibrarySectionHeader);
        assert_eq!(
            view.drop_detail_text_field.text_color,
            Some(ColorToken::SecondaryLabel)
        );
        assert_eq!(
            view.drop_hint_text_field.text_color,
            Some(ColorToken::SecondaryLabel)
        );
        assert_eq!(view.drop_title_text_field.maximum_number_of_lines, 0);
        assert!(view.drop_hint_text_field.posts_frame_changed_notifications);

        assert_eq!(view.open_file_button.title, "Open file");
        assert_eq!(view.open_disc_button.accessibility_label, "Open disc");
        assert_eq!(view.open_url_button.tool_tip, "Open stream");
        assert_eq!(
            view.open_capture_device_button.fixed_height,
            Some(56.0)
        );
        assert_eq!(view.accessibility_label, "Drop anything here");
        assert_eq!(view.accessibility_help, "Files, folders, discs and links.");
        assert_eq!(view.layout.min_height, 152.0);
        assert_eq!(view.layout.active_constraint_count, 18);
        assert_eq!(view.layout.action_grid_rows[0].spacing, 12.0);
    }

    #[test]
    fn narrow_width_switches_title_font_and_updates_preferred_max_layout_width() {
        let mut view = VlcLibraryHomeViewActionsView::new(Rect::new(0.0, 0.0, 500.0, 180.0));
        view.awake_from_nib();
        assert_eq!(
            view.drop_title_text_field.font,
            FontToken::LibraryCompactSectionHeader
        );

        view.bounds.width = 650.0;
        view.drop_text_field_frame_changed(
            DropTextFieldId::Detail,
            Rect::new(0.0, 0.0, 280.0, 32.0),
        );
        assert_eq!(view.drop_title_text_field.font, FontToken::LibrarySectionHeader);
        assert_eq!(
            view.drop_detail_text_field.preferred_max_layout_width,
            Some(280.0)
        );
        assert!(view.drop_detail_text_field.intrinsic_content_size_invalidated);

        view.dealloc_view();
        assert!(!view.observing_text_field_frames);
        view.drop_text_field_frame_changed(
            DropTextFieldId::Detail,
            Rect::new(0.0, 0.0, 100.0, 32.0),
        );
        assert_eq!(
            view.drop_detail_text_field.preferred_max_layout_width,
            Some(280.0)
        );
    }

    #[test]
    fn drag_lifecycle_and_draw_rect_highlight_state_machine() {
        let mut view = VlcLibraryHomeViewActionsView::new(Rect::new(0.0, 0.0, 640.0, 160.0));
        view.awake_from_nib();

        let idle_spec = view.draw_rect(view.bounds);
        assert_eq!(idle_spec.fill_color, ColorToken::DropTargetBackground);
        assert_eq!(idle_spec.stroke_color, ColorToken::DropTargetBorder);
        assert_eq!(idle_spec.line_width, 1.0);
        assert_eq!(idle_spec.dash_pattern, [6.0, 5.0]);
        assert_eq!(idle_spec.rounded_rect, Rect::new(1.0, 1.0, 638.0, 158.0));

        let empty_pb = PasteboardData::new(vec!["   ".to_string()]);
        assert_eq!(view.dragging_entered(&empty_pb), DragOperation::None);
        assert!(!view.drag_highlighted);

        let valid_pb = PasteboardData::new(vec!["file:///tmp/movie.mkv".to_string()]);
        assert_eq!(view.dragging_updated(&valid_pb), DragOperation::Copy);
        assert!(view.drag_highlighted);
        assert!(view.needs_display);

        let active_spec = view.draw_rect(view.bounds);
        assert_eq!(active_spec.fill_color, ColorToken::DropTargetHighlight);
        assert_eq!(active_spec.stroke_color, ColorToken::Accent);
        assert_eq!(active_spec.line_width, 2.0);
        assert!(!view.needs_display);

        let mut delegate = RecordingHomeViewActionsDelegate::default();
        assert!(view.perform_drag_operation(&valid_pb, &mut delegate));
        assert!(!view.drag_highlighted);
        assert!(view.needs_display);
        assert_eq!(
            delegate.queued_items,
            vec!["file:///tmp/movie.mkv".to_string()]
        );

        view.dragging_exited();
        assert!(!view.drag_highlighted);
        view.view_did_change_effective_appearance();
        assert!(view.needs_display);
    }

    #[test]
    fn action_buttons_dispatch_expected_main_menu_commands() {
        let mut view = VlcLibraryHomeViewActionsView::default();
        view.awake_from_nib();
        let mut delegate = RecordingHomeViewActionsDelegate::default();

        view.open_file_action(&mut delegate);
        view.open_disc_action(&mut delegate);
        view.open_url_action(&mut delegate);
        view.open_capture_device_action(&mut delegate);

        assert_eq!(
            delegate.dispatched_commands,
            vec![
                MainMenuCommand::IntfOpenFile,
                MainMenuCommand::IntfOpenDisc,
                MainMenuCommand::IntfOpenNet,
                MainMenuCommand::IntfOpenCapture,
            ]
        );
    }
}
