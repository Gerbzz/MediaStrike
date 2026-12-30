//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/panels/dialogs/VLCPopupPanelController.h`.
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2012 Felix Paul Kühne (`fkuehne -at- videolan -dot- org`)
//! - Licensed under the GNU General Public License as published by the Free
//!   Software Foundation; either version 2 of the License, or (at your option)
//!   any later version (`GPL-2.0-or-later`), compatible with MediaStrike's
//!   VLC port (`LGPL-2.1-or-later` / `GPL-2.0-or-later`).
//!
//! Models the macOS modal popup selection sheet (`VLCPopupPanelController`)
//! in platform-independent, safe pure Rust: outlets, configurable labels and
//! popup items, modal sheet presentation state, element action dispatch, and
//! completion callback invocation.

use std::fmt;

use crate::prelude::*;

/// Nib/XIB resource name used by `VLCPopupPanelController`.
pub const POPUP_PANEL_NIB_NAME: &str = "PopupPanel";

/// AppKit `NSModalResponseOK` equivalent returned when the user confirms.
pub const NS_MODAL_RESPONSE_OK: isize = 1;

/// AppKit `NSModalResponseCancel` equivalent returned when the user cancels.
pub const NS_MODAL_RESPONSE_CANCEL: isize = 0;

/// Sentinel index returned by `NSPopUpButton::indexOfSelectedItem` when empty
/// or no item is selected.
pub const POPUP_NO_SELECTION_INDEX: isize = -1;

/// Typed representation of the modal return code passed to
/// `PopupPanelCompletionBlock`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(isize)]
pub enum PopupModalResponse {
    /// User dismissed the panel via the cancel button or non-OK element.
    Cancel = NS_MODAL_RESPONSE_CANCEL,
    /// User confirmed the panel via the OK button.
    Ok = NS_MODAL_RESPONSE_OK,
}

impl PopupModalResponse {
    /// Converts the response into its raw `NSInteger` (`isize`) code.
    pub const fn to_raw(self) -> isize {
        self as isize
    }

    /// Converts a raw `NSInteger` (`isize`) modal response code if recognized.
    pub const fn from_raw(code: isize) -> Option<Self> {
        match code {
            NS_MODAL_RESPONSE_OK => Some(Self::Ok),
            NS_MODAL_RESPONSE_CANCEL => Some(Self::Cancel),
            _ => None,
        }
    }
}

/// Completion handler signature equivalent to:
/// `typedef void(^PopupPanelCompletionBlock)(NSInteger returnCode, NSInteger selectedIndex);`
pub type PopupPanelCompletionBlock = Box<dyn FnOnce(isize, isize)>;

/// Identifies which UI element triggered `windowElementAction:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PopupPanelSender {
    /// The primary confirmation button (`okButton`).
    OkButton,
    /// The cancellation button (`cancelButton`).
    CancelButton,
    /// Any other control in the panel.
    Other,
}

/// Pure-Rust model of an AppKit `NSTextField` outlet (`titleLabel`,
/// `subtitleLabel`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PopupTextField {
    pub string_value: String,
}

impl PopupTextField {
    /// Creates an empty text field.
    pub fn new() -> Self {
        Self::default()
    }

    /// Equivalent to `-[NSTextField setStringValue:]`.
    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }

    /// Equivalent to `-[NSTextField stringValue]`.
    pub fn string_value(&self) -> &str {
        &self.string_value
    }
}

/// Pure-Rust model of an AppKit `NSButton` outlet (`okButton`, `cancelButton`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PopupButtonControl {
    pub title: String,
}

impl PopupButtonControl {
    /// Creates a button with an empty title.
    pub fn new() -> Self {
        Self::default()
    }

    /// Equivalent to `-[NSButton setTitle:]`.
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    /// Equivalent to `-[NSButton title]`.
    pub fn title(&self) -> &str {
        &self.title
    }
}

/// Pure-Rust model of an AppKit `NSPopUpButton` outlet (`popupButton`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PopupMenuButton {
    items: Vec<String>,
    selected_index: Option<usize>,
}

impl PopupMenuButton {
    /// Creates an empty popup button with no selection.
    pub fn new() -> Self {
        Self::default()
    }

    /// Equivalent to `-[NSPopUpButton removeAllItems]`.
    pub fn remove_all_items(&mut self) {
        self.items.clear();
        self.selected_index = None;
    }

    /// Equivalent to `[[popupButton menu] addItemWithTitle:action:keyEquivalent:]`.
    /// AppKit automatically selects the first item when added to an empty popup.
    pub fn add_item_with_title(&mut self, title: impl Into<String>) {
        self.items.push(title.into());
        if self.selected_index.is_none() {
            self.selected_index = Some(0);
        }
    }

    /// Equivalent to `-[NSPopUpButton selectItemAtIndex:]`.
    pub fn select_item_at_index(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.items.len() {
            return Err(VlcError::InvalidArg(format!(
                "popup item index {index} out of bounds (len={})",
                self.items.len()
            )));
        }
        self.selected_index = Some(index);
        Ok(())
    }

    /// Equivalent to `-[NSPopUpButton indexOfSelectedItem]`.
    /// Returns `POPUP_NO_SELECTION_INDEX` (`-1`) if no item is selected.
    pub fn index_of_selected_item(&self) -> isize {
        match self.selected_index {
            Some(idx) => isize::try_from(idx).unwrap_or(POPUP_NO_SELECTION_INDEX),
            None => POPUP_NO_SELECTION_INDEX,
        }
    }

    /// Returns the currently selected item title, if any.
    pub fn selected_title(&self) -> Option<&str> {
        self.selected_index
            .and_then(|idx| self.items.get(idx))
            .map(String::as_str)
    }

    /// Returns all item titles in menu order.
    pub fn items(&self) -> &[String] {
        &self.items
    }
}

/// Pure-Rust model of a parent `NSWindow` hosting the modal popup sheet.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PopupParentWindow {
    pub title: String,
    pub sheet_open: bool,
    pub active_sheet_nib: Option<String>,
}

impl PopupParentWindow {
    /// Creates a new parent window handle with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            sheet_open: false,
            active_sheet_nib: None,
        }
    }

    /// Begins a sheet on this window (`-[NSWindow beginSheet:completionHandler:]`).
    pub fn begin_sheet(&mut self, sheet_nib: impl Into<String>) -> VlcResult<()> {
        if self.sheet_open {
            return Err(VlcError::InvalidArg(
                "parent window already has an active modal sheet".to_owned(),
            ));
        }
        self.sheet_open = true;
        self.active_sheet_nib = Some(sheet_nib.into());
        Ok(())
    }

    /// Ends the active sheet on this window (`-[NSApplication endSheet:]`).
    pub fn end_sheet(&mut self) {
        self.sheet_open = false;
        self.active_sheet_nib = None;
    }
}

/// Pure-Rust port of `VLCPopupPanelController : NSWindowController`.
pub struct VlcPopupPanelController {
    /// Equivalent to `@property (weak) IBOutlet NSTextField *titleLabel`.
    pub title_label: PopupTextField,
    /// Equivalent to `@property (weak) IBOutlet NSTextField *subtitleLabel`.
    pub subtitle_label: PopupTextField,
    /// Equivalent to `@property (weak) IBOutlet NSPopUpButton *popupButton`.
    pub popup_button: PopupMenuButton,
    /// Equivalent to `@property (weak) IBOutlet NSButton *cancelButton`.
    pub cancel_button: PopupButtonControl,
    /// Equivalent to `@property (weak) IBOutlet NSButton *okButton`.
    pub ok_button: PopupButtonControl,

    /// Equivalent to `@property (readwrite) NSString *titleString`.
    pub title_string: String,
    /// Equivalent to `@property (readwrite) NSString *subTitleString`.
    pub sub_title_string: String,
    /// Equivalent to `@property (readwrite) NSString *okButtonString`.
    pub ok_button_string: String,
    /// Equivalent to `@property (readwrite) NSString *cancelButtonString`.
    pub cancel_button_string: String,
    /// Equivalent to `@property (readwrite) NSArray<NSString *> *popupButtonContent`.
    pub popup_button_content: Vec<String>,

    /// Tracks whether the panel window is currently ordered on screen as a modal sheet.
    panel_visible: bool,
    /// Stored completion block from `runModalForWindow:completionHandler:`.
    completion_block: Option<PopupPanelCompletionBlock>,
}

impl Default for VlcPopupPanelController {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VlcPopupPanelController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcPopupPanelController")
            .field("title_label", &self.title_label)
            .field("subtitle_label", &self.subtitle_label)
            .field("popup_button", &self.popup_button)
            .field("cancel_button", &self.cancel_button)
            .field("ok_button", &self.ok_button)
            .field("title_string", &self.title_string)
            .field("sub_title_string", &self.sub_title_string)
            .field("ok_button_string", &self.ok_button_string)
            .field("cancel_button_string", &self.cancel_button_string)
            .field("popup_button_content", &self.popup_button_content)
            .field("panel_visible", &self.panel_visible)
            .field("has_completion_block", &self.completion_block.is_some())
            .finish()
    }
}

impl VlcPopupPanelController {
    /// Initializes a new popup panel controller (`-[VLCPopupPanelController init]`).
    pub fn new() -> Self {
        Self {
            title_label: PopupTextField::new(),
            subtitle_label: PopupTextField::new(),
            popup_button: PopupMenuButton::new(),
            cancel_button: PopupButtonControl::new(),
            ok_button: PopupButtonControl::new(),
            title_string: String::new(),
            sub_title_string: String::new(),
            ok_button_string: String::new(),
            cancel_button_string: String::new(),
            popup_button_content: Vec::new(),
            panel_visible: false,
            completion_block: None,
        }
    }

    /// Returns the nib name (`"PopupPanel"`).
    pub const fn window_nib_name(&self) -> &'static str {
        POPUP_PANEL_NIB_NAME
    }

    /// Returns whether the panel sheet is currently visible.
    pub const fn is_panel_visible(&self) -> bool {
        self.panel_visible
    }

    /// Shows the panel as a modal sheet attached to `window`, synchronizing all
    /// configured string properties into the UI outlets and storing `handler`.
    ///
    /// Equivalent to `-[VLCPopupPanelController runModalForWindow:completionHandler:]`.
    pub fn run_modal_for_window(
        &mut self,
        window: &mut PopupParentWindow,
        handler: Option<PopupPanelCompletionBlock>,
    ) -> VlcResult<()> {
        if self.panel_visible {
            return Err(VlcError::InvalidArg(
                "popup panel is already running modally".to_owned(),
            ));
        }

        self.title_label.set_string_value(self.title_string.clone());
        self.subtitle_label
            .set_string_value(self.sub_title_string.clone());
        self.cancel_button.set_title(self.cancel_button_string.clone());
        self.ok_button.set_title(self.ok_button_string.clone());

        self.popup_button.remove_all_items();
        for value in &self.popup_button_content {
            self.popup_button.add_item_with_title(value.clone());
        }

        window.begin_sheet(POPUP_PANEL_NIB_NAME)?;
        self.panel_visible = true;
        self.completion_block = handler;
        Ok(())
    }

    /// Handles an action from a panel button or element, ordering out the panel,
    /// ending the modal sheet on `window`, and invoking the stored completion
    /// handler with `(returnCode, selectedIndex)`.
    ///
    /// Equivalent to `-[VLCPopupPanelController windowElementAction:]`.
    pub fn window_element_action(
        &mut self,
        sender: PopupPanelSender,
        window: Option<&mut PopupParentWindow>,
    ) -> (PopupModalResponse, isize) {
        self.panel_visible = false;
        if let Some(parent) = window {
            parent.end_sheet();
        }

        let response = match sender {
            PopupPanelSender::OkButton => PopupModalResponse::Ok,
            PopupPanelSender::CancelButton | PopupPanelSender::Other => PopupModalResponse::Cancel,
        };
        let selected_index = self.popup_button.index_of_selected_item();

        if let Some(handler) = self.completion_block.take() {
            handler(response.to_raw(), selected_index);
        }

        (response, selected_index)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    #[test]
    fn modal_response_constants_and_roundtrip() {
        assert_eq!(NS_MODAL_RESPONSE_OK, 1);
        assert_eq!(NS_MODAL_RESPONSE_CANCEL, 0);
        assert_eq!(PopupModalResponse::from_raw(1), Some(PopupModalResponse::Ok));
        assert_eq!(
            PopupModalResponse::from_raw(0),
            Some(PopupModalResponse::Cancel)
        );
        assert_eq!(PopupModalResponse::from_raw(-1), None);
        assert_eq!(PopupModalResponse::Ok.to_raw(), NS_MODAL_RESPONSE_OK);
        assert_eq!(PopupModalResponse::Cancel.to_raw(), NS_MODAL_RESPONSE_CANCEL);
    }

    #[test]
    fn run_modal_populates_outlets_and_invokes_ok_completion() {
        let mut controller = VlcPopupPanelController::new();
        controller.title_string = "Select Audio Device".to_owned();
        controller.sub_title_string = "Choose an output endpoint:".to_owned();
        controller.ok_button_string = "Select".to_owned();
        controller.cancel_button_string = "Cancel".to_owned();
        controller.popup_button_content = vec![
            "Built-in Output".to_owned(),
            "HDMI".to_owned(),
            "AirPlay".to_owned(),
        ];

        let mut parent = PopupParentWindow::new("Main Window");
        let captured = Rc::new(Cell::new(None::<(isize, isize)>));
        let captured_clone = Rc::clone(&captured);

        controller
            .run_modal_for_window(
                &mut parent,
                Some(Box::new(move |code, idx| {
                    captured_clone.set(Some((code, idx)));
                })),
            )
            .expect("modal sheet should start");

        assert_eq!(controller.window_nib_name(), "PopupPanel");
        assert!(controller.is_panel_visible());
        assert!(parent.sheet_open);
        assert_eq!(parent.active_sheet_nib.as_deref(), Some("PopupPanel"));
        assert_eq!(controller.title_label.string_value(), "Select Audio Device");
        assert_eq!(
            controller.subtitle_label.string_value(),
            "Choose an output endpoint:"
        );
        assert_eq!(controller.ok_button.title(), "Select");
        assert_eq!(controller.cancel_button.title(), "Cancel");
        assert_eq!(controller.popup_button.items().len(), 3);
        assert_eq!(controller.popup_button.index_of_selected_item(), 0);

        controller
            .popup_button
            .select_item_at_index(2)
            .expect("index 2 should be valid");

        let (resp, idx) =
            controller.window_element_action(PopupPanelSender::OkButton, Some(&mut parent));

        assert_eq!(resp, PopupModalResponse::Ok);
        assert_eq!(idx, 2);
        assert_eq!(captured.get(), Some((NS_MODAL_RESPONSE_OK, 2)));
        assert!(!controller.is_panel_visible());
        assert!(!parent.sheet_open);
        assert!(parent.active_sheet_nib.is_none());
    }

    #[test]
    fn cancel_action_and_empty_popup_report_minus_one() {
        let mut controller = VlcPopupPanelController::new();
        let mut parent = PopupParentWindow::new("Main Window");

        let captured = Rc::new(Cell::new(None::<(isize, isize)>));
        let captured_clone = Rc::clone(&captured);

        controller
            .run_modal_for_window(
                &mut parent,
                Some(Box::new(move |code, idx| {
                    captured_clone.set(Some((code, idx)));
                })),
            )
            .expect("modal sheet with empty content should start");

        assert_eq!(
            controller.popup_button.index_of_selected_item(),
            POPUP_NO_SELECTION_INDEX
        );
        assert!(controller.popup_button.selected_title().is_none());

        let (resp, idx) =
            controller.window_element_action(PopupPanelSender::CancelButton, Some(&mut parent));

        assert_eq!(resp, PopupModalResponse::Cancel);
        assert_eq!(idx, -1);
        assert_eq!(captured.get(), Some((NS_MODAL_RESPONSE_CANCEL, -1)));
    }

    #[test]
    fn guards_against_out_of_bounds_selection_and_reentrant_modal() {
        let mut controller = VlcPopupPanelController::new();
        controller.popup_button_content = vec!["Only Item".to_owned()];
        let mut parent = PopupParentWindow::new("Main Window");

        controller
            .run_modal_for_window(&mut parent, None)
            .expect("initial modal run succeeds");

        let reentrant = controller.run_modal_for_window(&mut parent, None);
        assert!(matches!(reentrant, Err(VlcError::InvalidArg(_))));

        let oob = controller.popup_button.select_item_at_index(5);
        assert!(matches!(oob, Err(VlcError::InvalidArg(_))));

        let (resp, idx) =
            controller.window_element_action(PopupPanelSender::Other, Some(&mut parent));
        assert_eq!(resp, PopupModalResponse::Cancel);
        assert_eq!(idx, 0);
    }
}
