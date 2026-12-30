//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/panels/dialogs/VLCTextfieldPanelController.m`.
//!
//! Upstream file: `modules/gui/macosx/panels/dialogs/VLCTextfieldPanelController.m`
//! (and its companion interface `VLCTextfieldPanelController.h`).
//! Upstream copyright: Copyright (C) 2012 Felix Paul Kühne.
//! Upstream license provenance: GPL-2.0-or-later / LGPL-2.1-or-later.
//!
//! Implements the macOS modal sheet textfield dialog controller
//! (`VLCTextfieldPanelController`), managing dialog prompt labels, OK/Cancel
//! button titles, text field reset, sheet presentation, and completion callback
//! dispatch.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Default Nib resource name passed to `[super initWithWindowNibName:@"TextfieldPanel"]`.
pub const TEXTFIELD_PANEL_NIB_NAME: &str = "TextfieldPanel";

/// AppKit `NSModalResponseCancel` integer value.
pub const NS_MODAL_RESPONSE_CANCEL: isize = 0;

/// AppKit `NSModalResponseOK` integer value.
pub const NS_MODAL_RESPONSE_OK: isize = 1;

/// Result code passed to [`TextfieldPanelCompletionBlock`] (`NSModalResponseOK` or
/// `NSModalResponseCancel`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(isize)]
pub enum ModalResponse {
    Cancel = NS_MODAL_RESPONSE_CANCEL,
    Ok = NS_MODAL_RESPONSE_OK,
}

impl ModalResponse {
    /// Returns the raw `NSInteger` modal response value.
    pub const fn as_raw(self) -> isize {
        self as isize
    }
}

impl TryFrom<isize> for ModalResponse {
    type Error = VlcError;

    fn try_from(raw: isize) -> VlcResult<Self> {
        match raw {
            NS_MODAL_RESPONSE_CANCEL => Ok(Self::Cancel),
            NS_MODAL_RESPONSE_OK => Ok(Self::Ok),
            other => Err(VlcError::InvalidArg(format!(
                "invalid modal response code: {other}"
            ))),
        }
    }
}

/// Identifies the UI element passed as `sender` to
/// `-[VLCTextfieldPanelController windowElementAction:]`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PanelSender {
    OkButton,
    CancelButton,
    Other,
}

/// Completion handler signature matching `TextfieldPanelCompletionBlock`:
/// `(NSInteger returnCode, NSString *resultingText)`.
pub type TextfieldPanelCompletionBlock = Box<dyn FnMut(ModalResponse, String) + 'static>;

/// Pure-Rust representation of an AppKit `NSTextField` outlet.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct NsTextField {
    string_value: String,
}

impl NsTextField {
    /// Creates an empty text field.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the field's text (`-[NSTextField setStringValue:]`).
    pub fn set_string_value(&mut self, value: impl Into<String>) {
        self.string_value = value.into();
    }

    /// Returns the field's current text (`-[NSTextField stringValue]`).
    pub fn string_value(&self) -> &str {
        &self.string_value
    }
}

/// Pure-Rust representation of an AppKit `NSButton` outlet.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct NsButton {
    title: String,
}

impl NsButton {
    /// Creates a button with an empty title.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the button title (`-[NSButton setTitle:]`).
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    /// Returns the button title (`-[NSButton title]`).
    pub fn title(&self) -> &str {
        &self.title
    }
}

/// Pure-Rust representation of an AppKit `NSWindow` for panel/sheet state tracking.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct NsWindow {
    nib_name: String,
    loaded: bool,
    ordered_out: bool,
    active_sheet_nib: Option<String>,
    last_order_out_sender: Option<PanelSender>,
}

impl NsWindow {
    /// Creates a window associated with the given Nib name.
    pub fn with_nib_name(nib_name: impl Into<String>) -> Self {
        Self {
            nib_name: nib_name.into(),
            loaded: false,
            ordered_out: false,
            active_sheet_nib: None,
            last_order_out_sender: None,
        }
    }

    /// Returns the Nib name bound to this window.
    pub fn nib_name(&self) -> &str {
        &self.nib_name
    }

    /// Marks the window as loaded (equivalent to accessing `[self window]`).
    pub fn load(&mut self) {
        self.loaded = true;
    }

    /// Returns whether the window Nib has been loaded.
    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// Orders the window out (`-[NSWindow orderOut:]`).
    pub fn order_out(&mut self, sender: PanelSender) {
        self.ordered_out = true;
        self.last_order_out_sender = Some(sender);
    }

    /// Returns whether the window is currently ordered out.
    pub fn is_ordered_out(&self) -> bool {
        self.ordered_out
    }

    /// Returns the last sender passed to `order_out`.
    pub fn last_order_out_sender(&self) -> Option<PanelSender> {
        self.last_order_out_sender
    }

    /// Presents a sheet window attached to this parent window (`-[NSWindow beginSheet:completionHandler:]`).
    pub fn begin_sheet(&mut self, sheet_window: &NsWindow) {
        self.active_sheet_nib = Some(sheet_window.nib_name.clone());
    }

    /// Ends the currently presented sheet (`-[NSApplication endSheet:]`).
    pub fn end_sheet(&mut self) {
        self.active_sheet_nib = None;
    }

    /// Returns the Nib name of the active sheet, if any.
    pub fn active_sheet_nib(&self) -> Option<&str> {
        self.active_sheet_nib.as_deref()
    }
}

/// Pure-Rust port of `VLCTextfieldPanelController` (`NSWindowController` subclass).
pub struct VlcTextfieldPanelController {
    window_nib_name: String,
    window: NsWindow,
    pub title_label: NsTextField,
    pub subtitle_label: NsTextField,
    pub text_field: NsTextField,
    pub cancel_button: NsButton,
    pub ok_button: NsButton,
    pub title_string: String,
    pub sub_title_string: String,
    pub ok_button_string: String,
    pub cancel_button_string: String,
    completion_block: Option<TextfieldPanelCompletionBlock>,
    sheet_active: bool,
}

impl fmt::Debug for VlcTextfieldPanelController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcTextfieldPanelController")
            .field("window_nib_name", &self.window_nib_name)
            .field("window", &self.window)
            .field("title_label", &self.title_label)
            .field("subtitle_label", &self.subtitle_label)
            .field("text_field", &self.text_field)
            .field("cancel_button", &self.cancel_button)
            .field("ok_button", &self.ok_button)
            .field("title_string", &self.title_string)
            .field("sub_title_string", &self.sub_title_string)
            .field("ok_button_string", &self.ok_button_string)
            .field("cancel_button_string", &self.cancel_button_string)
            .field("has_completion_block", &self.completion_block.is_some())
            .field("sheet_active", &self.sheet_active)
            .finish()
    }
}

impl Default for VlcTextfieldPanelController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcTextfieldPanelController {
    /// Initializes a new controller with `"TextfieldPanel"` as its Nib name
    /// (`-[VLCTextfieldPanelController init]`).
    pub fn new() -> Self {
        Self {
            window_nib_name: TEXTFIELD_PANEL_NIB_NAME.to_owned(),
            window: NsWindow::with_nib_name(TEXTFIELD_PANEL_NIB_NAME),
            title_label: NsTextField::new(),
            subtitle_label: NsTextField::new(),
            text_field: NsTextField::new(),
            cancel_button: NsButton::new(),
            ok_button: NsButton::new(),
            title_string: String::new(),
            sub_title_string: String::new(),
            ok_button_string: String::new(),
            cancel_button_string: String::new(),
            completion_block: None,
            sheet_active: false,
        }
    }

    /// Returns the window Nib name (`"TextfieldPanel"`).
    pub fn window_nib_name(&self) -> &str {
        &self.window_nib_name
    }

    /// Returns a reference to the panel's window.
    pub fn window(&self) -> &NsWindow {
        &self.window
    }

    /// Returns a mutable reference to the panel's window.
    pub fn window_mut(&mut self) -> &mut NsWindow {
        &mut self.window
    }

    /// Returns whether the panel is currently presented as an active sheet.
    pub fn is_sheet_active(&self) -> bool {
        self.sheet_active
    }

    /// Shows the panel as a modal sheet with `parent_window` as its owner
    /// (`-[VLCTextfieldPanelController runModalForWindow:completionHandler:]`).
    pub fn run_modal_for_window<F>(&mut self, parent_window: &mut NsWindow, handler: F)
    where
        F: FnMut(ModalResponse, String) + 'static,
    {
        self.run_modal_for_window_optional(parent_window, Some(Box::new(handler)));
    }

    /// Variant of [`Self::run_modal_for_window`] accepting an optional completion
    /// handler (`nil` handler in Objective-C).
    pub fn run_modal_for_window_optional(
        &mut self,
        parent_window: &mut NsWindow,
        handler: Option<TextfieldPanelCompletionBlock>,
    ) {
        self.window.load();
        self.window.ordered_out = false;

        self.title_label.set_string_value(&self.title_string);
        self.subtitle_label.set_string_value(&self.sub_title_string);
        self.cancel_button.set_title(&self.cancel_button_string);
        self.ok_button.set_title(&self.ok_button_string);
        self.text_field.set_string_value("");

        self.completion_block = handler;
        self.sheet_active = true;
        parent_window.begin_sheet(&self.window);
    }

    /// Handles OK/Cancel button actions (`-[VLCTextfieldPanelController windowElementAction:]`),
    /// ordering out the window, ending the sheet, and invoking any completion block.
    pub fn window_element_action(
        &mut self,
        sender: PanelSender,
        parent_window: Option<&mut NsWindow>,
    ) {
        self.window.order_out(sender);
        self.sheet_active = false;
        if let Some(parent) = parent_window {
            parent.end_sheet();
        }

        let response = match sender {
            PanelSender::OkButton => ModalResponse::Ok,
            PanelSender::CancelButton | PanelSender::Other => ModalResponse::Cancel,
        };
        let text = self.text_field.string_value().to_owned();

        if let Some(completion) = self.completion_block.as_mut() {
            completion(response, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn init_sets_expected_nib_and_defaults() {
        let ctrl = VlcTextfieldPanelController::new();
        assert_eq!(ctrl.window_nib_name(), "TextfieldPanel");
        assert_eq!(ctrl.window().nib_name(), "TextfieldPanel");
        assert!(!ctrl.window().is_loaded());
        assert!(!ctrl.is_sheet_active());
        assert_eq!(ModalResponse::Cancel.as_raw(), NS_MODAL_RESPONSE_CANCEL);
        assert_eq!(ModalResponse::Ok.as_raw(), NS_MODAL_RESPONSE_OK);
        assert_eq!(ModalResponse::try_from(1), Ok(ModalResponse::Ok));
        assert_eq!(ModalResponse::try_from(0), Ok(ModalResponse::Cancel));
        assert!(ModalResponse::try_from(42).is_err());
    }

    #[test]
    fn run_modal_populates_controls_resets_textfield_and_presents_sheet() {
        let mut ctrl = VlcTextfieldPanelController::new();
        ctrl.title_string = "Open URL".to_owned();
        ctrl.sub_title_string = "Enter stream MRL:".to_owned();
        ctrl.ok_button_string = "Open".to_owned();
        ctrl.cancel_button_string = "Cancel".to_owned();
        ctrl.text_field.set_string_value("stale-previous-input");

        let mut parent = NsWindow::with_nib_name("MainWindow");
        let results: Rc<RefCell<Vec<(ModalResponse, String)>>> = Rc::new(RefCell::new(Vec::new()));
        let results_clone = Rc::clone(&results);

        ctrl.run_modal_for_window(&mut parent, move |code, text| {
            results_clone.borrow_mut().push((code, text));
        });

        assert!(ctrl.window().is_loaded());
        assert!(ctrl.is_sheet_active());
        assert_eq!(parent.active_sheet_nib(), Some("TextfieldPanel"));
        assert_eq!(ctrl.title_label.string_value(), "Open URL");
        assert_eq!(ctrl.subtitle_label.string_value(), "Enter stream MRL:");
        assert_eq!(ctrl.ok_button.title(), "Open");
        assert_eq!(ctrl.cancel_button.title(), "Cancel");
        assert_eq!(ctrl.text_field.string_value(), "");

        ctrl.text_field.set_string_value("https://example.org/stream.mkv");
        ctrl.window_element_action(PanelSender::OkButton, Some(&mut parent));

        assert!(!ctrl.is_sheet_active());
        assert!(ctrl.window().is_ordered_out());
        assert_eq!(ctrl.window().last_order_out_sender(), Some(PanelSender::OkButton));
        assert_eq!(parent.active_sheet_nib(), None);
        assert_eq!(
            *results.borrow(),
            vec![(
                ModalResponse::Ok,
                "https://example.org/stream.mkv".to_owned()
            )]
        );
    }

    #[test]
    fn cancel_and_non_ok_senders_dispatch_cancel_and_nil_handler_is_safe() {
        let mut ctrl = VlcTextfieldPanelController::new();
        let mut parent = NsWindow::with_nib_name("MainWindow");
        let captured: Rc<RefCell<Option<(ModalResponse, String)>>> = Rc::new(RefCell::new(None));
        let captured_clone = Rc::clone(&captured);

        ctrl.run_modal_for_window(&mut parent, move |code, text| {
            *captured_clone.borrow_mut() = Some((code, text));
        });
        ctrl.text_field.set_string_value("discarded");
        ctrl.window_element_action(PanelSender::Other, Some(&mut parent));

        assert_eq!(
            *captured.borrow(),
            Some((ModalResponse::Cancel, "discarded".to_owned()))
        );

        // Verify optional `None` completion handler does not panic on action.
        ctrl.run_modal_for_window_optional(&mut parent, None);
        ctrl.text_field.set_string_value("ignored");
        ctrl.window_element_action(PanelSender::CancelButton, Some(&mut parent));
        assert!(!ctrl.is_sheet_active());
        assert!(ctrl.window().is_ordered_out());
        assert_eq!(parent.active_sheet_nib(), None);
    }
}
