//! Pure-Rust port of `modules/gui/macosx/panels/dialogs/VLCTextfieldPanelController.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/panels/dialogs/VLCTextfieldPanelController.h`
//! - Copyright (C) 2012 Felix Paul Kühne
//! - Authors: Felix Paul Kühne <fkuehne -at- videolan -dot- org>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)

use std::fmt;

use crate::prelude::{VlcError, VlcResult};

/// Default Interface Builder nib name used by `VLCTextfieldPanelController`.
pub const TEXTFIELD_PANEL_NIB_NAME: &str = "TextfieldPanel";

/// AppKit `NSModalResponseOK` numeric value.
pub const NS_MODAL_RESPONSE_OK: isize = 1;

/// AppKit `NSModalResponseCancel` numeric value.
pub const NS_MODAL_RESPONSE_CANCEL: isize = 0;

/// Result code returned by the textfield panel completion handler.
///
/// Mirrors `NSModalResponseOK` and `NSModalResponseCancel` from AppKit.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(isize)]
pub enum ModalResponse {
    /// User dismissed the panel by confirming (`NSModalResponseOK`).
    Ok = NS_MODAL_RESPONSE_OK,
    /// User dismissed the panel by cancelling (`NSModalResponseCancel`).
    Cancel = NS_MODAL_RESPONSE_CANCEL,
}

impl ModalResponse {
    /// Returns the underlying AppKit `NSInteger` response code.
    pub const fn as_raw(self) -> isize {
        self as isize
    }

    /// Converts an AppKit `NSInteger` response code into `ModalResponse`.
    pub const fn from_raw(code: isize) -> Option<Self> {
        match code {
            NS_MODAL_RESPONSE_OK => Some(Self::Ok),
            NS_MODAL_RESPONSE_CANCEL => Some(Self::Cancel),
            _ => None,
        }
    }
}

impl From<ModalResponse> for isize {
    fn from(value: ModalResponse) -> Self {
        value.as_raw()
    }
}

/// Pure-Rust representation of an `NSTextField` outlet.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TextFieldOutlet {
    string_value: String,
}

impl TextFieldOutlet {
    /// Creates an empty text field outlet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the current text value (`-[NSTextField stringValue]`).
    pub fn string_value(&self) -> &str {
        &self.string_value
    }

    /// Updates the text value (`-[NSTextField setStringValue:]`).
    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }
}

/// Pure-Rust representation of an `NSButton` outlet.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ButtonOutlet {
    title: String,
}

impl ButtonOutlet {
    /// Creates a button outlet with an empty title.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the button title (`-[NSButton title]`).
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Sets the button title (`-[NSButton setTitle:]`).
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }
}

/// Pure-Rust representation of an `NSWindow` used as a panel or sheet owner.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WindowHandle {
    title: String,
    nib_name: Option<String>,
    visible: bool,
    sheet_active: bool,
}

impl Default for WindowHandle {
    fn default() -> Self {
        Self::new("")
    }
}

impl WindowHandle {
    /// Creates a window handle with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            nib_name: None,
            visible: false,
            sheet_active: false,
        }
    }

    /// Creates a window handle associated with an Interface Builder nib name.
    pub fn with_nib_name(nib_name: impl Into<String>) -> Self {
        Self {
            title: String::new(),
            nib_name: Some(nib_name.into()),
            visible: false,
            sheet_active: false,
        }
    }

    /// Returns the window title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the associated nib name, if any.
    pub fn nib_name(&self) -> Option<&str> {
        self.nib_name.as_deref()
    }

    /// Returns whether the window is currently ordered front / visible.
    pub const fn is_visible(&self) -> bool {
        self.visible
    }

    /// Returns whether a modal sheet is currently attached to this window.
    pub const fn is_sheet_active(&self) -> bool {
        self.sheet_active
    }

    /// Orders the window front (`makeKeyAndOrderFront:`).
    pub fn order_front(&mut self) {
        self.visible = true;
    }

    /// Orders the window out (`orderOut:`).
    pub fn order_out(&mut self) {
        self.visible = false;
    }

    /// Begins presenting a sheet on this window (`beginSheet:completionHandler:`).
    pub fn begin_sheet(&mut self, sheet: &mut WindowHandle) {
        self.sheet_active = true;
        sheet.order_front();
    }

    /// Ends the active sheet on this window (`endSheet:`).
    pub fn end_sheet(&mut self, sheet: &mut WindowHandle) {
        sheet.order_out();
        self.sheet_active = false;
    }
}

/// Identifies the sender passed to `windowElementAction:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowElementSender {
    /// The panel's OK / confirm button (`_okButton`).
    OkButton,
    /// The panel's Cancel button (`_cancelButton`).
    CancelButton,
    /// Any other UI element sender.
    Other,
}

/// Completion handler for the textfield panel (`TextfieldPanelCompletionBlock`).
///
/// Parameters:
/// - `return_code`: Result from panel (`ModalResponse::Ok` or `ModalResponse::Cancel`).
/// - `resulting_text`: Resulting text string entered in the panel.
pub type TextfieldPanelCompletionBlock = Box<dyn FnOnce(ModalResponse, String)>;

/// Controller for VLC's macOS modal textfield prompt panel (`VLCTextfieldPanelController`).
///
/// Mirrors the outlets, readwrite configuration properties, modal sheet presentation,
/// and `IBAction` dismissal behavior declared in `VLCTextfieldPanelController.h`.
pub struct VlcTextfieldPanelController {
    /// Outlet for the panel's primary title label (`titleLabel`).
    pub title_label: TextFieldOutlet,
    /// Outlet for the panel's descriptive subtitle label (`subtitleLabel`).
    pub subtitle_label: TextFieldOutlet,
    /// Outlet for the user-editable text input field (`textField`).
    pub text_field: TextFieldOutlet,
    /// Outlet for the cancel button (`cancelButton`).
    pub cancel_button: ButtonOutlet,
    /// Outlet for the confirm / OK button (`okButton`).
    pub ok_button: ButtonOutlet,

    /// Title string applied when presenting the panel (`titleString`).
    pub title_string: String,
    /// Subtitle string applied when presenting the panel (`subTitleString`).
    pub sub_title_string: String,
    /// OK button title applied when presenting the panel (`okButtonString`).
    pub ok_button_string: String,
    /// Cancel button title applied when presenting the panel (`cancelButtonString`).
    pub cancel_button_string: String,

    /// Backing window controller window loaded from `TextfieldPanel`.
    pub panel_window: WindowHandle,

    completion_block: Option<TextfieldPanelCompletionBlock>,
}

impl Default for VlcTextfieldPanelController {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VlcTextfieldPanelController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcTextfieldPanelController")
            .field("title_label", &self.title_label)
            .field("subtitle_label", &self.subtitle_label)
            .field("text_field", &self.text_field)
            .field("cancel_button", &self.cancel_button)
            .field("ok_button", &self.ok_button)
            .field("title_string", &self.title_string)
            .field("sub_title_string", &self.sub_title_string)
            .field("ok_button_string", &self.ok_button_string)
            .field("cancel_button_string", &self.cancel_button_string)
            .field("panel_window", &self.panel_window)
            .field("has_completion_block", &self.completion_block.is_some())
            .finish()
    }
}

impl VlcTextfieldPanelController {
    /// Initializes a new controller associated with the `"TextfieldPanel"` nib.
    pub fn new() -> Self {
        Self {
            title_label: TextFieldOutlet::new(),
            subtitle_label: TextFieldOutlet::new(),
            text_field: TextFieldOutlet::new(),
            cancel_button: ButtonOutlet::new(),
            ok_button: ButtonOutlet::new(),
            title_string: String::new(),
            sub_title_string: String::new(),
            ok_button_string: String::new(),
            cancel_button_string: String::new(),
            panel_window: WindowHandle::with_nib_name(TEXTFIELD_PANEL_NIB_NAME),
            completion_block: None,
        }
    }

    /// Shows the panel as a modal sheet with `window` as its owner
    /// (`- (void)runModalForWindow:(NSWindow *)window completionHandler:(TextfieldPanelCompletionBlock)handler`).
    pub fn run_modal_for_window(
        &mut self,
        window: &mut WindowHandle,
        handler: impl FnOnce(ModalResponse, String) + 'static,
    ) {
        self.prepare_outlets();
        self.completion_block = Some(Box::new(handler));
        window.begin_sheet(&mut self.panel_window);
    }

    /// Validated variant of [`Self::run_modal_for_window`] that rejects re-entrant
    /// sheet presentations on a parent window that already has an active sheet.
    pub fn try_run_modal_for_window(
        &mut self,
        window: &mut WindowHandle,
        handler: impl FnOnce(ModalResponse, String) + 'static,
    ) -> VlcResult<()> {
        if window.is_sheet_active() {
            return Err(VlcError::Generic(
                "parent window already has an active modal sheet".to_owned(),
            ));
        }
        self.run_modal_for_window(window, handler);
        Ok(())
    }

    /// Handles an OK/Cancel button press (`- (IBAction)windowElementAction:(id)sender`).
    ///
    /// Orders out the panel window and invokes the stored completion block with
    /// [`ModalResponse::Ok`] when `sender` is [`WindowElementSender::OkButton`] or
    /// [`ModalResponse::Cancel`] otherwise, along with the current text field value.
    pub fn window_element_action(&mut self, sender: WindowElementSender) {
        self.panel_window.order_out();
        let response = match sender {
            WindowElementSender::OkButton => ModalResponse::Ok,
            WindowElementSender::CancelButton | WindowElementSender::Other => ModalResponse::Cancel,
        };
        if let Some(handler) = self.completion_block.take() {
            handler(response, self.text_field.string_value().to_owned());
        }
    }

    /// Ends the modal sheet on `window` and dispatches [`Self::window_element_action`].
    pub fn window_element_action_for_window(
        &mut self,
        window: &mut WindowHandle,
        sender: WindowElementSender,
    ) {
        window.end_sheet(&mut self.panel_window);
        self.window_element_action(sender);
    }

    /// Returns `true` if a completion handler is currently pending.
    pub fn has_pending_completion(&self) -> bool {
        self.completion_block.is_some()
    }

    fn prepare_outlets(&mut self) {
        self.title_label.set_string_value(self.title_string.clone());
        self.subtitle_label
            .set_string_value(self.sub_title_string.clone());
        self.cancel_button
            .set_title(self.cancel_button_string.clone());
        self.ok_button.set_title(self.ok_button_string.clone());
        self.text_field.set_string_value("");
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[test]
    fn test_default_initialization_and_modal_response_codes() {
        let controller = VlcTextfieldPanelController::default();
        assert_eq!(
            controller.panel_window.nib_name(),
            Some(TEXTFIELD_PANEL_NIB_NAME)
        );
        assert!(!controller.panel_window.is_visible());
        assert!(!controller.has_pending_completion());

        assert_eq!(ModalResponse::Ok.as_raw(), NS_MODAL_RESPONSE_OK);
        assert_eq!(ModalResponse::Cancel.as_raw(), NS_MODAL_RESPONSE_CANCEL);
        assert_eq!(
            ModalResponse::from_raw(NS_MODAL_RESPONSE_OK),
            Some(ModalResponse::Ok)
        );
        assert_eq!(
            ModalResponse::from_raw(NS_MODAL_RESPONSE_CANCEL),
            Some(ModalResponse::Cancel)
        );
        assert_eq!(ModalResponse::from_raw(42), None);
    }

    #[test]
    fn test_run_modal_populates_outlets_and_clears_textfield() {
        let mut controller = VlcTextfieldPanelController::new();
        controller.title_string = "Open Network".to_owned();
        controller.sub_title_string = "Please enter a URL:".to_owned();
        controller.ok_button_string = "Open".to_owned();
        controller.cancel_button_string = "Cancel".to_owned();
        controller.text_field.set_string_value("stale-input");

        let mut parent = WindowHandle::new("Main Window");
        controller.run_modal_for_window(&mut parent, |_, _| {});

        assert_eq!(controller.title_label.string_value(), "Open Network");
        assert_eq!(
            controller.subtitle_label.string_value(),
            "Please enter a URL:"
        );
        assert_eq!(controller.ok_button.title(), "Open");
        assert_eq!(controller.cancel_button.title(), "Cancel");
        assert_eq!(controller.text_field.string_value(), "");
        assert!(parent.is_sheet_active());
        assert!(controller.panel_window.is_visible());
        assert!(controller.has_pending_completion());
    }

    #[test]
    fn test_window_element_action_ok_and_cancel_callbacks() {
        let result = Rc::new(RefCell::new(None));

        let mut controller = VlcTextfieldPanelController::new();
        let mut parent = WindowHandle::new("Playlist");

        let result_ok = Rc::clone(&result);
        controller.run_modal_for_window(&mut parent, move |code, text| {
            *result_ok.borrow_mut() = Some((code, text));
        });
        controller.text_field.set_string_value("https://example.org/stream.mkv");
        controller.window_element_action_for_window(&mut parent, WindowElementSender::OkButton);

        assert!(!parent.is_sheet_active());
        assert!(!controller.panel_window.is_visible());
        assert!(!controller.has_pending_completion());
        assert_eq!(
            *result.borrow(),
            Some((ModalResponse::Ok, "https://example.org/stream.mkv".to_owned()))
        );

        let result_cancel = Rc::clone(&result);
        controller.run_modal_for_window(&mut parent, move |code, text| {
            *result_cancel.borrow_mut() = Some((code, text));
        });
        controller.text_field.set_string_value("partial");
        controller.window_element_action(WindowElementSender::CancelButton);

        assert_eq!(
            *result.borrow(),
            Some((ModalResponse::Cancel, "partial".to_owned()))
        );
    }

    #[test]
    fn test_try_run_modal_rejects_reentrant_sheet() {
        let mut controller = VlcTextfieldPanelController::new();
        let mut parent = WindowHandle::new("Main");

        assert!(controller.try_run_modal_for_window(&mut parent, |_, _| {}).is_ok());
        let err = controller
            .try_run_modal_for_window(&mut parent, |_, _| {})
            .expect_err("second sheet on active parent must fail");
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
