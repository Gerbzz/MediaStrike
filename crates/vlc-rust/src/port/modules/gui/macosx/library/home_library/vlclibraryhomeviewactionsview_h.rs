//! Pure-Rust port of `videolan/vlc` upstream header:
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewActionsView.h`.
//!
//! Copyright (C) 2024 VLC authors and VideoLAN.
//! Upstream provenance: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//! originally authored by Claudio Cambra.
//!
//! Declares `VlcLibraryHomeViewActionsView` (Objective-C `VLCLibraryHomeViewActionsView`),
//! its eight `IBOutlet` view properties (`logoImageView`, `dropTitleTextField`,
//! `dropDetailTextField`, `dropHintTextField`, `openFileButton`, `openDiscButton`,
//! `openUrlButton`, `openCaptureDeviceButton`), its `<VLCDragDropTarget>` drag-and-drop
//! contract, and its four `IBAction` triggers (`openFileAction:`, `openDiscAction:`,
//! `openUrlAction:`, `openCaptureDeviceAction:`).

use std::fmt;

use crate::prelude::*;

/// Default localized/English label for `dropTitleTextField`.
pub const DEFAULT_DROP_TITLE: &str = "Drop anything here";
/// Default localized/English label for `dropDetailTextField`.
pub const DEFAULT_DROP_DETAIL: &str = "Files, folders, discs and links.";
/// Default localized/English label for `dropHintTextField`.
pub const DEFAULT_DROP_HINT: &str = "Your content will be added to the play queue.";

/// Default title and accessibility label for `openFileButton`.
pub const DEFAULT_OPEN_FILE_TITLE: &str = "Open file";
/// Default title and accessibility label for `openDiscButton`.
pub const DEFAULT_OPEN_DISC_TITLE: &str = "Open disc";
/// Default title and accessibility label for `openUrlButton`.
pub const DEFAULT_OPEN_URL_TITLE: &str = "Open stream";
/// Default title and accessibility label for `openCaptureDeviceButton`.
pub const DEFAULT_OPEN_CAPTURE_DEVICE_TITLE: &str = "Open capture device";

/// Pure-Rust representation of `NSImageView` outlet properties referenced by
/// `VLCLibraryHomeViewActionsView.h`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ImageViewOutlet {
    /// Logical image asset identifier (e.g. `"VLCAppIconImage"`).
    pub image_name: Option<String>,
    /// Accessibility label attached to the image view.
    pub accessibility_label: Option<String>,
}

impl ImageViewOutlet {
    /// Creates an image view outlet with an optional image identifier.
    pub fn new(image_name: Option<impl Into<String>>) -> Self {
        Self {
            image_name: image_name.map(Into::into),
            accessibility_label: None,
        }
    }
}

/// Pure-Rust representation of `NSTextField` outlet properties referenced by
/// `VLCLibraryHomeViewActionsView.h`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextFieldOutlet {
    /// Current text value (`stringValue`).
    pub string_value: String,
    /// Font identifier token (`font`).
    pub font_name: Option<String>,
    /// Semantic text color token (`textColor`).
    pub text_color_name: Option<String>,
    /// Maximum number of lines (`0` means unlimited wrapping).
    pub maximum_number_of_lines: usize,
    /// Whether frame-change notifications are posted.
    pub posts_frame_changed_notifications: bool,
    /// Preferred maximum layout width for multiline wrapping.
    pub preferred_max_layout_width: Option<f64>,
}

impl TextFieldOutlet {
    /// Creates a new text field outlet with the given text content.
    pub fn new(string_value: impl Into<String>) -> Self {
        Self {
            string_value: string_value.into(),
            font_name: None,
            text_color_name: None,
            maximum_number_of_lines: 0,
            posts_frame_changed_notifications: true,
            preferred_max_layout_width: None,
        }
    }
}

/// Pure-Rust representation of `NSButton` outlet properties referenced by
/// `VLCLibraryHomeViewActionsView.h`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ButtonOutlet {
    /// Visible button title (`title`).
    pub title: String,
    /// VoiceOver accessibility label (`accessibilityLabel`).
    pub accessibility_label: String,
    /// Hover tooltip (`toolTip`).
    pub tool_tip: String,
    /// Whether the button is enabled for user interaction.
    pub enabled: bool,
}

impl ButtonOutlet {
    /// Creates an enabled button outlet whose accessibility label and tooltip match `title`.
    pub fn new(title: impl Into<String>) -> Self {
        let title = title.into();
        Self {
            accessibility_label: title.clone(),
            tool_tip: title.clone(),
            title,
            enabled: true,
        }
    }
}

/// Actions exposed via `IBAction` selectors on `VLCLibraryHomeViewActionsView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HomeViewAction {
    /// `- (IBAction)openFileAction:(id)sender;`
    OpenFile,
    /// `- (IBAction)openDiscAction:(id)sender;`
    OpenDisc,
    /// `- (IBAction)openUrlAction:(id)sender;`
    OpenUrl,
    /// `- (IBAction)openCaptureDeviceAction:(id)sender;`
    OpenCaptureDevice,
}

impl HomeViewAction {
    /// Returns the upstream Objective-C selector name for this action.
    pub const fn selector_name(self) -> &'static str {
        match self {
            Self::OpenFile => "openFileAction:",
            Self::OpenDisc => "openDiscAction:",
            Self::OpenUrl => "openUrlAction:",
            Self::OpenCaptureDevice => "openCaptureDeviceAction:",
        }
    }

    /// Returns the corresponding `VLCMainMenu` dispatch selector name.
    pub const fn main_menu_selector(self) -> &'static str {
        match self {
            Self::OpenFile => "intfOpenFile:",
            Self::OpenDisc => "intfOpenDisc:",
            Self::OpenUrl => "intfOpenNet:",
            Self::OpenCaptureDevice => "intfOpenCapture:",
        }
    }
}

impl fmt::Display for HomeViewAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.selector_name())
    }
}

/// Recorded invocation of an `IBAction` on `VlcLibraryHomeViewActionsView`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HomeViewActionEvent {
    /// The triggered action kind.
    pub action: HomeViewAction,
    /// Optional identifier describing the sender (`id sender`).
    pub sender: Option<String>,
}

/// Pure-Rust representation of an `NSPasteboard` drag payload.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DragPasteboard {
    /// Raw file paths, URLs, or MRL strings carried by the pasteboard.
    pub items: Vec<String>,
}

impl DragPasteboard {
    /// Creates a pasteboard containing the provided string items.
    pub fn new(items: Vec<String>) -> Self {
        Self { items }
    }

    /// Returns non-empty trimmed items suitable for play-queue insertion.
    pub fn normalized_items(&self) -> Vec<String> {
        self.items
            .iter()
            .map(|item| item.trim())
            .filter(|item| !item.is_empty())
            .map(str::to_owned)
            .collect()
    }
}

/// Protocol counterpart of `@protocol VLCDragDropTarget` inherited by
/// `VLCLibraryHomeViewActionsView` from `VLCFileDragRecognisingView.h`.
pub trait VlcDragDropTarget {
    /// Handles a pasteboard delivered by a drag-and-drop session.
    ///
    /// Returns `Ok(true)` if at least one valid play-queue item was accepted,
    /// `Ok(false)` if no items were accepted, or an error on invalid input.
    fn handle_pasteboard_from_drag_session(
        &mut self,
        pasteboard: &DragPasteboard,
    ) -> VlcResult<bool>;
}

/// Pure-Rust port of `@interface VLCLibraryHomeViewActionsView : VLCFileDragRecognisingView <VLCDragDropTarget>`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHomeViewActionsView {
    /// `@property (readwrite, weak) IBOutlet NSImageView *logoImageView;`
    pub logo_image_view: Option<ImageViewOutlet>,
    /// `@property (readwrite, weak) IBOutlet NSTextField *dropTitleTextField;`
    pub drop_title_text_field: Option<TextFieldOutlet>,
    /// `@property (readwrite, weak) IBOutlet NSTextField *dropDetailTextField;`
    pub drop_detail_text_field: Option<TextFieldOutlet>,
    /// `@property (readwrite, weak) IBOutlet NSTextField *dropHintTextField;`
    pub drop_hint_text_field: Option<TextFieldOutlet>,

    /// `@property (readwrite, weak) IBOutlet NSButton *openFileButton;`
    pub open_file_button: Option<ButtonOutlet>,
    /// `@property (readwrite, weak) IBOutlet NSButton *openDiscButton;`
    pub open_disc_button: Option<ButtonOutlet>,
    /// `@property (readwrite, weak) IBOutlet NSButton *openUrlButton;`
    pub open_url_button: Option<ButtonOutlet>,
    /// `@property (readwrite, weak) IBOutlet NSButton *openCaptureDeviceButton;`
    pub open_capture_device_button: Option<ButtonOutlet>,

    /// Whether the view is currently highlighted as an active drag target.
    drag_highlighted: bool,
    /// Whether `self.dropTarget = self` has been wired up (`VLCFileDragRecognisingView`).
    drop_target_self_bound: bool,
    /// View accessibility label (`self.accessibilityLabel`).
    pub accessibility_label: Option<String>,
    /// View accessibility help (`self.accessibilityHelp`).
    pub accessibility_help: Option<String>,
    /// Dispatched `IBAction` events for deterministic inspection/routing.
    dispatched_actions: Vec<HomeViewActionEvent>,
    /// Play-queue items accepted via `handle_pasteboard_from_drag_session`.
    accepted_drop_items: Vec<String>,
}

/// Alias matching the exact upstream Objective-C class identifier.
pub type VLCLibraryHomeViewActionsView = VlcLibraryHomeViewActionsView;

impl Default for VlcLibraryHomeViewActionsView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryHomeViewActionsView {
    /// Creates a new `VlcLibraryHomeViewActionsView` with populated default outlets,
    /// matching `NS_ASSUME_NONNULL_BEGIN` / `awakeFromNib` expectations.
    pub fn new() -> Self {
        let mut view = Self {
            logo_image_view: Some(ImageViewOutlet::new(Some("VLCAppIconImage"))),
            drop_title_text_field: Some(TextFieldOutlet::new(DEFAULT_DROP_TITLE)),
            drop_detail_text_field: Some(TextFieldOutlet::new(DEFAULT_DROP_DETAIL)),
            drop_hint_text_field: Some(TextFieldOutlet::new(DEFAULT_DROP_HINT)),
            open_file_button: Some(ButtonOutlet::new(DEFAULT_OPEN_FILE_TITLE)),
            open_disc_button: Some(ButtonOutlet::new(DEFAULT_OPEN_DISC_TITLE)),
            open_url_button: Some(ButtonOutlet::new(DEFAULT_OPEN_URL_TITLE)),
            open_capture_device_button: Some(ButtonOutlet::new(DEFAULT_OPEN_CAPTURE_DEVICE_TITLE)),
            drag_highlighted: false,
            drop_target_self_bound: true,
            accessibility_label: Some(DEFAULT_DROP_TITLE.to_owned()),
            accessibility_help: Some(DEFAULT_DROP_DETAIL.to_owned()),
            dispatched_actions: Vec::new(),
            accepted_drop_items: Vec::new(),
        };
        view.configure_accessibility_from_outlets();
        view
    }

    /// Creates an unattached view where all weak `IBOutlet` references start as `None`.
    pub fn unattached() -> Self {
        Self {
            logo_image_view: None,
            drop_title_text_field: None,
            drop_detail_text_field: None,
            drop_hint_text_field: None,
            open_file_button: None,
            open_disc_button: None,
            open_url_button: None,
            open_capture_device_button: None,
            drag_highlighted: false,
            drop_target_self_bound: false,
            accessibility_label: None,
            accessibility_help: None,
            dispatched_actions: Vec::new(),
            accepted_drop_items: Vec::new(),
        }
    }

    /// Synchronizes view-level accessibility strings from the title/detail outlets.
    pub fn configure_accessibility_from_outlets(&mut self) {
        self.accessibility_label = self
            .drop_title_text_field
            .as_ref()
            .map(|tf| tf.string_value.clone());
        self.accessibility_help = self
            .drop_detail_text_field
            .as_ref()
            .map(|tf| tf.string_value.clone());
    }

    /// Returns whether the view is currently highlighted for an active drag operation.
    pub fn is_drag_highlighted(&self) -> bool {
        self.drag_highlighted
    }

    /// Updates the drag highlight state (`setDragHighlighted:`).
    pub fn set_drag_highlighted(&mut self, highlighted: bool) {
        self.drag_highlighted = highlighted;
    }

    /// Returns whether `dropTarget` is bound to `self`.
    pub fn is_drop_target_bound(&self) -> bool {
        self.drop_target_self_bound
    }

    /// Binds or unbinds `self.dropTarget = self`.
    pub fn set_drop_target_bound(&mut self, bound: bool) {
        self.drop_target_self_bound = bound;
    }

    /// Notifies the view that a drag entered with valid items (`draggingEntered:`).
    pub fn dragging_entered(&mut self, pasteboard: &DragPasteboard) -> bool {
        let has_items = !pasteboard.normalized_items().is_empty();
        self.drag_highlighted = has_items;
        has_items
    }

    /// Notifies the view that a drag exited or ended (`draggingExited:` / `draggingEnded:`).
    pub fn dragging_exited(&mut self) {
        self.drag_highlighted = false;
    }

    /// Performs a drag operation (`performDragOperation:`) when `dropTarget` is bound.
    pub fn perform_drag_operation(&mut self, pasteboard: &DragPasteboard) -> VlcResult<bool> {
        self.drag_highlighted = false;
        if !self.drop_target_self_bound {
            return Err(VlcError::NoObj);
        }
        self.handle_pasteboard_from_drag_session(pasteboard)
    }

    /// Returns a slice of all dispatched `IBAction` events in invocation order.
    pub fn dispatched_actions(&self) -> &[HomeViewActionEvent] {
        &self.dispatched_actions
    }

    /// Returns all accepted play-queue items received via drag-and-drop.
    pub fn accepted_drop_items(&self) -> &[String] {
        &self.accepted_drop_items
    }

    /// Clears recorded action events and accepted drop items.
    pub fn clear_recorded_events(&mut self) {
        self.dispatched_actions.clear();
        self.accepted_drop_items.clear();
    }

    /// Setter for `logoImageView`.
    pub fn set_logo_image_view(&mut self, outlet: Option<ImageViewOutlet>) {
        self.logo_image_view = outlet;
    }

    /// Setter for `dropTitleTextField`.
    pub fn set_drop_title_text_field(&mut self, outlet: Option<TextFieldOutlet>) {
        self.drop_title_text_field = outlet;
        self.configure_accessibility_from_outlets();
    }

    /// Setter for `dropDetailTextField`.
    pub fn set_drop_detail_text_field(&mut self, outlet: Option<TextFieldOutlet>) {
        self.drop_detail_text_field = outlet;
        self.configure_accessibility_from_outlets();
    }

    /// Setter for `dropHintTextField`.
    pub fn set_drop_hint_text_field(&mut self, outlet: Option<TextFieldOutlet>) {
        self.drop_hint_text_field = outlet;
    }

    /// Setter for `openFileButton`.
    pub fn set_open_file_button(&mut self, outlet: Option<ButtonOutlet>) {
        self.open_file_button = outlet;
    }

    /// Setter for `openDiscButton`.
    pub fn set_open_disc_button(&mut self, outlet: Option<ButtonOutlet>) {
        self.open_disc_button = outlet;
    }

    /// Setter for `openUrlButton`.
    pub fn set_open_url_button(&mut self, outlet: Option<ButtonOutlet>) {
        self.open_url_button = outlet;
    }

    /// Setter for `openCaptureDeviceButton`.
    pub fn set_open_capture_device_button(&mut self, outlet: Option<ButtonOutlet>) {
        self.open_capture_device_button = outlet;
    }

    /// Ports `- (IBAction)openFileAction:(id)sender;`.
    pub fn open_file_action(&mut self, sender: Option<&str>) -> VlcResult<HomeViewAction> {
        self.dispatch_button_action(HomeViewAction::OpenFile, sender)
    }

    /// Ports `- (IBAction)openDiscAction:(id)sender;`.
    pub fn open_disc_action(&mut self, sender: Option<&str>) -> VlcResult<HomeViewAction> {
        self.dispatch_button_action(HomeViewAction::OpenDisc, sender)
    }

    /// Ports `- (IBAction)openUrlAction:(id)sender;`.
    pub fn open_url_action(&mut self, sender: Option<&str>) -> VlcResult<HomeViewAction> {
        self.dispatch_button_action(HomeViewAction::OpenUrl, sender)
    }

    /// Ports `- (IBAction)openCaptureDeviceAction:(id)sender;`.
    pub fn open_capture_device_action(
        &mut self,
        sender: Option<&str>,
    ) -> VlcResult<HomeViewAction> {
        self.dispatch_button_action(HomeViewAction::OpenCaptureDevice, sender)
    }

    /// Exports the view's current outlet state into a `VlcMeta` snapshot.
    pub fn to_vlc_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        if let Some(title) = &self.drop_title_text_field {
            meta.set("drop_title", &title.string_value);
        }
        if let Some(detail) = &self.drop_detail_text_field {
            meta.set("drop_detail", &detail.string_value);
        }
        if let Some(hint) = &self.drop_hint_text_field {
            meta.set("drop_hint", &hint.string_value);
        }
        if let Some(name) = self
            .logo_image_view
            .as_ref()
            .and_then(|logo| logo.image_name.as_deref())
        {
            meta.set("logo_image", name);
        }
        meta
    }

    fn dispatch_button_action(
        &mut self,
        action: HomeViewAction,
        sender: Option<&str>,
    ) -> VlcResult<HomeViewAction> {
        let button = match action {
            HomeViewAction::OpenFile => self.open_file_button.as_ref(),
            HomeViewAction::OpenDisc => self.open_disc_button.as_ref(),
            HomeViewAction::OpenUrl => self.open_url_button.as_ref(),
            HomeViewAction::OpenCaptureDevice => self.open_capture_device_button.as_ref(),
        };
        if let Some(btn) = button {
            if !btn.enabled {
                return Err(VlcError::Unsupported(format!(
                    "button '{}' is disabled for {}",
                    btn.title,
                    action.selector_name()
                )));
            }
        }
        self.dispatched_actions.push(HomeViewActionEvent {
            action,
            sender: sender.map(str::to_owned),
        });
        Ok(action)
    }
}

impl VlcDragDropTarget for VlcLibraryHomeViewActionsView {
    fn handle_pasteboard_from_drag_session(
        &mut self,
        pasteboard: &DragPasteboard,
    ) -> VlcResult<bool> {
        let items = pasteboard.normalized_items();
        if items.is_empty() {
            return Ok(false);
        }
        self.accepted_drop_items.extend(items);
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_outlets_and_accessibility_match_contract() {
        let view = VLCLibraryHomeViewActionsView::new();
        assert!(view.is_drop_target_bound());
        assert!(!view.is_drag_highlighted());
        assert_eq!(
            view.drop_title_text_field
                .as_ref()
                .map(|t| t.string_value.as_str()),
            Some(DEFAULT_DROP_TITLE)
        );
        assert_eq!(
            view.open_file_button.as_ref().map(|b| b.title.as_str()),
            Some(DEFAULT_OPEN_FILE_TITLE)
        );
        assert_eq!(
            view.open_disc_button.as_ref().map(|b| b.title.as_str()),
            Some(DEFAULT_OPEN_DISC_TITLE)
        );
        assert_eq!(
            view.open_url_button.as_ref().map(|b| b.title.as_str()),
            Some(DEFAULT_OPEN_URL_TITLE)
        );
        assert_eq!(
            view.open_capture_device_button
                .as_ref()
                .map(|b| b.title.as_str()),
            Some(DEFAULT_OPEN_CAPTURE_DEVICE_TITLE)
        );
        assert_eq!(view.accessibility_label.as_deref(), Some(DEFAULT_DROP_TITLE));
        assert_eq!(view.accessibility_help.as_deref(), Some(DEFAULT_DROP_DETAIL));
    }

    #[test]
    fn ibactions_dispatch_and_respect_disabled_button_state() {
        let mut view = VlcLibraryHomeViewActionsView::new();

        assert_eq!(
            view.open_file_action(Some("openFileButton")),
            Ok(HomeViewAction::OpenFile)
        );
        assert_eq!(
            view.open_disc_action(Some("openDiscButton")),
            Ok(HomeViewAction::OpenDisc)
        );
        assert_eq!(
            view.open_url_action(Some("openUrlButton")),
            Ok(HomeViewAction::OpenUrl)
        );
        assert_eq!(
            view.open_capture_device_action(None),
            Ok(HomeViewAction::OpenCaptureDevice)
        );
        assert_eq!(view.dispatched_actions().len(), 4);
        assert_eq!(
            view.dispatched_actions()[2].action.main_menu_selector(),
            "intfOpenNet:"
        );

        let mut disabled_btn = ButtonOutlet::new(DEFAULT_OPEN_DISC_TITLE);
        disabled_btn.enabled = false;
        view.set_open_disc_button(Some(disabled_btn));
        assert!(matches!(
            view.open_disc_action(None),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn drag_drop_lifecycle_handles_highlight_and_pasteboard_items() {
        let mut view = VlcLibraryHomeViewActionsView::new();
        let empty = DragPasteboard::new(vec!["   ".to_owned()]);
        assert!(!view.dragging_entered(&empty));
        assert!(!view.is_drag_highlighted());

        let valid = DragPasteboard::new(vec![
            " /Users/demo/Movies/clip.mkv ".to_owned(),
            "https://example.org/stream.m3u8".to_owned(),
        ]);
        assert!(view.dragging_entered(&valid));
        assert!(view.is_drag_highlighted());

        let accepted = view
            .perform_drag_operation(&valid)
            .expect("drop target bound");
        assert!(accepted);
        assert!(!view.is_drag_highlighted());
        assert_eq!(
            view.accepted_drop_items(),
            &[
                "/Users/demo/Movies/clip.mkv".to_owned(),
                "https://example.org/stream.m3u8".to_owned(),
            ]
        );
    }

    #[test]
    fn unattached_view_rejects_drop_and_exports_empty_meta() {
        let mut view = VlcLibraryHomeViewActionsView::unattached();
        assert!(!view.is_drop_target_bound());
        assert!(view.to_vlc_meta().fields.is_empty());

        let payload = DragPasteboard::new(vec!["file:///tmp/test.mp4".to_owned()]);
        assert_eq!(view.perform_drag_operation(&payload), Err(VlcError::NoObj));
    }
}
