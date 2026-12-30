//! Pure-Rust port of `modules/gui/macosx/panels/dialogs/VLCPopupPanelController.m`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2012 Felix Paul Kühne (upstream `VLCPopupPanelController.m`)
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.

use std::fmt;

use crate::prelude::*;

/// Nib resource name passed to `initWithWindowNibName:@"PopupPanel"`.
pub const POPUP_PANEL_NIB_NAME: &str = "PopupPanel";

/// AppKit `NSModalResponseOK` numeric equivalent.
pub const NS_MODAL_RESPONSE_OK: isize = 1;

/// AppKit `NSModalResponseCancel` numeric equivalent.
pub const NS_MODAL_RESPONSE_CANCEL: isize = 0;

/// Modal dialog response returned to the popup panel completion handler.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ModalResponse {
    /// User confirmed the dialog (`NSModalResponseOK`).
    Ok,
    /// User cancelled or dismissed the dialog (`NSModalResponseCancel`).
    Cancel,
}

impl ModalResponse {
    /// Returns the numeric AppKit `NSModalResponse` value (`1` for OK, `0` for Cancel).
    pub const fn as_raw(self) -> isize {
        match self {
            Self::Ok => NS_MODAL_RESPONSE_OK,
            Self::Cancel => NS_MODAL_RESPONSE_CANCEL,
        }
    }
}

/// Identifies which control triggered `windowElementAction:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PopupPanelActionSender {
    /// The primary confirmation button (`_okButton`).
    OkButton,
    /// The cancel button (`_cancelButton`).
    CancelButton,
    /// Any other UI element in the sheet.
    Other,
}

/// Completion callback mirroring `PopupPanelCompletionBlock`:
/// `(returnCode, selectedIndex)`.
pub type PopupPanelCompletionBlock = Box<dyn FnOnce(ModalResponse, isize)>;

/// State of the underlying AppKit panel window / sheet outlets.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PopupPanelOutlets {
    /// Value displayed in `_titleLabel`.
    pub title_label: String,
    /// Value displayed in `_subtitleLabel`.
    pub subtitle_label: String,
    /// Title displayed on `_okButton`.
    pub ok_button_title: String,
    /// Title displayed on `_cancelButton`.
    pub cancel_button_title: String,
    /// Menu item titles populated in `_popupButton`.
    pub popup_items: Vec<String>,
    /// Currently selected item index in `_popupButton`, if any.
    pub selected_index: Option<usize>,
    /// Whether the panel window has been ordered on-screen (`isVisible`).
    pub window_visible: bool,
    /// Whether the modal sheet is currently attached to a parent window.
    pub sheet_active: bool,
    /// Optional identifier of the parent window hosting the sheet.
    pub parent_window: Option<String>,
}

impl PopupPanelOutlets {
    /// Mirrors `[_popupButton removeAllItems]`.
    pub fn remove_all_items(&mut self) {
        self.popup_items.clear();
        self.selected_index = None;
    }

    /// Mirrors `[[_popupButton menu] addItemWithTitle:value action:nil keyEquivalent:@""]`.
    ///
    /// When the popup button was previously empty, AppKit selects index `0` automatically.
    pub fn add_item_with_title(&mut self, title: impl Into<String>) {
        let was_empty = self.popup_items.is_empty();
        self.popup_items.push(title.into());
        if was_empty {
            self.selected_index = Some(0);
        }
    }

    /// Mirrors `[_popupButton indexOfSelectedItem]`, returning `-1` when no item is selected.
    pub fn index_of_selected_item(&self) -> isize {
        match self.selected_index {
            Some(idx) if idx < self.popup_items.len() => idx as isize,
            _ => -1,
        }
    }

    /// Selects an item in `_popupButton` by zero-based index.
    pub fn select_item_at(&mut self, index: usize) -> VlcResult<()> {
        if index >= self.popup_items.len() {
            return Err(VlcError::InvalidArg(format!(
                "popup item index {index} out of bounds (count = {})",
                self.popup_items.len()
            )));
        }
        self.selected_index = Some(index);
        Ok(())
    }
}

/// Pure-Rust controller corresponding to `VLCPopupPanelController`.
pub struct VLCPopupPanelController {
    window_nib_name: &'static str,
    window_loaded: bool,
    pub title_string: String,
    pub sub_title_string: String,
    pub ok_button_string: String,
    pub cancel_button_string: String,
    pub popup_button_content: Vec<String>,
    outlets: PopupPanelOutlets,
    completion_block: Option<PopupPanelCompletionBlock>,
}

impl Default for VLCPopupPanelController {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VLCPopupPanelController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VLCPopupPanelController")
            .field("window_nib_name", &self.window_nib_name)
            .field("window_loaded", &self.window_loaded)
            .field("title_string", &self.title_string)
            .field("sub_title_string", &self.sub_title_string)
            .field("ok_button_string", &self.ok_button_string)
            .field("cancel_button_string", &self.cancel_button_string)
            .field("popup_button_content", &self.popup_button_content)
            .field("outlets", &self.outlets)
            .field("has_completion_block", &self.completion_block.is_some())
            .finish()
    }
}

impl VLCPopupPanelController {
    /// Mirrors `- (id)init`, initializing the controller with nib `"PopupPanel"`.
    pub fn new() -> Self {
        Self {
            window_nib_name: POPUP_PANEL_NIB_NAME,
            window_loaded: false,
            title_string: String::new(),
            sub_title_string: String::new(),
            ok_button_string: String::new(),
            cancel_button_string: String::new(),
            popup_button_content: Vec::new(),
            outlets: PopupPanelOutlets::default(),
            completion_block: None,
        }
    }

    /// Returns the window nib name (`"PopupPanel"`).
    pub const fn window_nib_name(&self) -> &'static str {
        self.window_nib_name
    }

    /// Returns whether `[self window]` has been loaded.
    pub const fn is_window_loaded(&self) -> bool {
        self.window_loaded
    }

    /// Returns a read-only view of the panel's outlets and window state.
    pub const fn outlets(&self) -> &PopupPanelOutlets {
        &self.outlets
    }

    /// Returns a mutable view of the panel's outlets (for simulating user selection).
    pub fn outlets_mut(&mut self) -> &mut PopupPanelOutlets {
        &mut self.outlets
    }

    /// Mirrors `[self window]` lazy nib loading.
    pub fn load_window(&mut self) {
        self.window_loaded = true;
    }

    /// Mirrors `- (void)runModalForWindow:(NSWindow *)window completionHandler:(PopupPanelCompletionBlock)handler`.
    ///
    /// Loads the panel window if needed, copies string properties into the UI outlets,
    /// repopulates `_popupButton` items from `popup_button_content`, stores `handler`,
    /// and presents the panel as a sheet attached to `parent_window`.
    pub fn run_modal_for_window(
        &mut self,
        parent_window: impl Into<String>,
        handler: Option<PopupPanelCompletionBlock>,
    ) {
        self.load_window();

        self.outlets.title_label = self.title_string.clone();
        self.outlets.subtitle_label = self.sub_title_string.clone();
        self.outlets.cancel_button_title = self.cancel_button_string.clone();
        self.outlets.ok_button_title = self.ok_button_string.clone();

        self.outlets.remove_all_items();
        for value in &self.popup_button_content {
            self.outlets.add_item_with_title(value.clone());
        }

        self.completion_block = handler;
        self.outlets.parent_window = Some(parent_window.into());
        self.outlets.sheet_active = true;
        self.outlets.window_visible = true;
    }

    /// Mirrors `- (IBAction)windowElementAction:(id)sender`.
    ///
    /// Orders the panel window out, ends the modal sheet, and invokes the stored
    /// completion handler with `ModalResponse::Ok` when `sender == OkButton`
    /// (or `ModalResponse::Cancel` otherwise) and the selected popup index.
    pub fn window_element_action(&mut self, sender: PopupPanelActionSender) {
        self.outlets.window_visible = false;
        self.outlets.sheet_active = false;
        self.outlets.parent_window = None;

        let response = match sender {
            PopupPanelActionSender::OkButton => ModalResponse::Ok,
            PopupPanelActionSender::CancelButton | PopupPanelActionSender::Other => {
                ModalResponse::Cancel
            }
        };
        let selected_index = self.outlets.index_of_selected_item();

        if let Some(handler) = self.completion_block.take() {
            handler(response, selected_index);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[test]
    fn init_sets_popup_panel_nib_and_defaults() {
        let controller = VLCPopupPanelController::new();
        assert_eq!(controller.window_nib_name(), "PopupPanel");
        assert!(!controller.is_window_loaded());
        assert_eq!(controller.outlets().index_of_selected_item(), -1);
        assert!(!controller.outlets().sheet_active);
        assert!(!controller.outlets().window_visible);
    }

    #[test]
    fn run_modal_populates_outlets_and_ok_invokes_completion() {
        let mut controller = VLCPopupPanelController::new();
        controller.title_string = "Select Subtitle Track".to_string();
        controller.sub_title_string = "Choose a track from the list.".to_string();
        controller.ok_button_string = "Select".to_string();
        controller.cancel_button_string = "Cancel".to_string();
        controller.popup_button_content = vec![
            "English".to_string(),
            "French".to_string(),
            "Japanese".to_string(),
        ];

        let captured: Rc<RefCell<Option<(ModalResponse, isize)>>> = Rc::new(RefCell::new(None));
        let captured_clone = Rc::clone(&captured);

        controller.run_modal_for_window(
            "MainWindow",
            Some(Box::new(move |code, idx| {
                *captured_clone.borrow_mut() = Some((code, idx));
            })),
        );

        assert!(controller.is_window_loaded());
        assert!(controller.outlets().sheet_active);
        assert!(controller.outlets().window_visible);
        assert_eq!(controller.outlets().parent_window.as_deref(), Some("MainWindow"));
        assert_eq!(controller.outlets().title_label, "Select Subtitle Track");
        assert_eq!(
            controller.outlets().subtitle_label,
            "Choose a track from the list."
        );
        assert_eq!(controller.outlets().ok_button_title, "Select");
        assert_eq!(controller.outlets().cancel_button_title, "Cancel");
        assert_eq!(controller.outlets().popup_items, vec!["English", "French", "Japanese"]);
        assert_eq!(controller.outlets().index_of_selected_item(), 0);

        controller.outlets_mut().select_item_at(2).expect("valid index");
        controller.window_element_action(PopupPanelActionSender::OkButton);

        assert!(!controller.outlets().sheet_active);
        assert!(!controller.outlets().window_visible);
        assert_eq!(controller.outlets().parent_window, None);
        assert_eq!(*captured.borrow(), Some((ModalResponse::Ok, 2)));
        assert_eq!(ModalResponse::Ok.as_raw(), NS_MODAL_RESPONSE_OK);
    }

    #[test]
    fn cancel_action_and_empty_popup_behavior() {
        let mut controller = VLCPopupPanelController::new();
        let captured: Rc<RefCell<Option<(ModalResponse, isize)>>> = Rc::new(RefCell::new(None));
        let captured_clone = Rc::clone(&captured);

        controller.run_modal_for_window(
            "PrefsWindow",
            Some(Box::new(move |code, idx| {
                *captured_clone.borrow_mut() = Some((code, idx));
            })),
        );

        assert!(controller.outlets_mut().select_item_at(0).is_err());
        controller.window_element_action(PopupPanelActionSender::CancelButton);

        assert_eq!(*captured.borrow(), Some((ModalResponse::Cancel, -1)));
        assert_eq!(ModalResponse::Cancel.as_raw(), NS_MODAL_RESPONSE_CANCEL);
    }
}
