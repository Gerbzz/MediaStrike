//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/panels/dialogs/VLCCustomCropArWindowController.m`
//! (with interface declarations from `VLCCustomCropArWindowController.h`).
//!
//! Copyright (C) 2019 VideoLAN and authors
//! Author: Felix Paul Kühne <fkuehne # videolan.org>
//!
//! Upstream license: GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later).

use std::fmt;

use crate::prelude::*;

/// NIB resource name passed to `-[NSWindowController initWithWindowNibName:]`.
pub const WINDOW_NIB_NAME: &str = "VLCCustomCropARPanel";

/// Default localized label assigned to `_applyButton` in `windowDidLoad`.
pub const APPLY_BUTTON_TITLE: &str = "Apply";

/// Default localized label assigned to `_cancelButton` in `windowDidLoad`.
pub const CANCEL_BUTTON_TITLE: &str = "Cancel";

/// Cocoa `NSModalResponseOK` numeric value (`1`).
pub const NS_MODAL_RESPONSE_OK: isize = 1;

/// Cocoa `NSModalResponseCancel` numeric value (`0`).
pub const NS_MODAL_RESPONSE_CANCEL: isize = 0;

/// Result code returned by the custom crop / aspect-ratio modal panel.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ModalResponse {
    /// User pressed the Apply button (`NSModalResponseOK`).
    Ok,
    /// User pressed the Cancel button or another non-Apply sender (`NSModalResponseCancel`).
    Cancel,
}

impl ModalResponse {
    /// Converts the response into the Cocoa `NSModalResponse` integer code.
    pub const fn as_ns_modal_response(self) -> isize {
        match self {
            Self::Ok => NS_MODAL_RESPONSE_OK,
            Self::Cancel => NS_MODAL_RESPONSE_CANCEL,
        }
    }
}

impl From<ModalResponse> for isize {
    fn from(value: ModalResponse) -> Self {
        value.as_ns_modal_response()
    }
}

/// Identifies which button triggered `buttonPressed:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PanelButton {
    /// `_applyButton`
    Apply,
    /// `_cancelButton`
    Cancel,
}

/// Completion callback signature mirroring `CustomCropArCompletionHandler`.
pub type CustomCropArCompletionHandler = Box<dyn FnMut(ModalResponse, &str)>;

/// Controller state machine for the custom crop / aspect-ratio dialog panel.
pub struct VlcCustomCropArWindowController {
    window_nib_name: &'static str,
    cancel_button_title: String,
    apply_button_title: String,
    title_label: String,
    numerator_text: String,
    denominator_text: String,
    title: String,
    loaded: bool,
    window_visible: bool,
    sheet_active: bool,
    parent_window: Option<String>,
    completion_handler: Option<CustomCropArCompletionHandler>,
}

impl Default for VlcCustomCropArWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VlcCustomCropArWindowController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcCustomCropArWindowController")
            .field("window_nib_name", &self.window_nib_name)
            .field("cancel_button_title", &self.cancel_button_title)
            .field("apply_button_title", &self.apply_button_title)
            .field("title_label", &self.title_label)
            .field("numerator_text", &self.numerator_text)
            .field("denominator_text", &self.denominator_text)
            .field("title", &self.title)
            .field("loaded", &self.loaded)
            .field("window_visible", &self.window_visible)
            .field("sheet_active", &self.sheet_active)
            .field("parent_window", &self.parent_window)
            .field("has_completion_handler", &self.completion_handler.is_some())
            .finish()
    }
}

impl VlcCustomCropArWindowController {
    /// Initializes a new controller bound to `WINDOW_NIB_NAME` (`"VLCCustomCropARPanel"`).
    pub fn new() -> Self {
        Self {
            window_nib_name: WINDOW_NIB_NAME,
            cancel_button_title: String::new(),
            apply_button_title: String::new(),
            title_label: String::new(),
            numerator_text: String::new(),
            denominator_text: String::new(),
            title: String::new(),
            loaded: false,
            window_visible: false,
            sheet_active: false,
            parent_window: None,
            completion_handler: None,
        }
    }

    /// Returns the window NIB name configured by `init`.
    pub const fn window_nib_name(&self) -> &'static str {
        self.window_nib_name
    }

    /// Mirrors `-[VLCCustomCropArWindowController windowDidLoad]`.
    ///
    /// Sets the Apply and Cancel button titles and copies `title` into `title_label`.
    pub fn window_did_load(&mut self) {
        self.apply_button_title = APPLY_BUTTON_TITLE.to_owned();
        self.cancel_button_title = CANCEL_BUTTON_TITLE.to_owned();
        self.title_label = self.title.clone();
        self.loaded = true;
    }

    /// Sets the panel title property before or after `window_did_load`.
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    /// Returns the panel title property.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns the text currently displayed by `_titleLabel`.
    pub fn title_label(&self) -> &str {
        &self.title_label
    }

    /// Returns the Apply button title.
    pub fn apply_button_title(&self) -> &str {
        &self.apply_button_title
    }

    /// Returns the Cancel button title.
    pub fn cancel_button_title(&self) -> &str {
        &self.cancel_button_title
    }

    /// Updates `_numeratorTextField.stringValue`.
    pub fn set_numerator(&mut self, numerator: impl Into<String>) {
        self.numerator_text = numerator.into();
    }

    /// Returns `_numeratorTextField.stringValue`.
    pub fn numerator(&self) -> &str {
        &self.numerator_text
    }

    /// Updates `_denominatorTextField.stringValue`.
    pub fn set_denominator(&mut self, denominator: impl Into<String>) {
        self.denominator_text = denominator.into();
    }

    /// Returns `_denominatorTextField.stringValue`.
    pub fn denominator(&self) -> &str {
        &self.denominator_text
    }

    /// Returns whether `window_did_load` has been called.
    pub const fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// Returns whether the panel window is currently visible.
    pub const fn is_window_visible(&self) -> bool {
        self.window_visible
    }

    /// Returns whether the sheet is currently presented on a parent window.
    pub const fn is_sheet_active(&self) -> bool {
        self.sheet_active
    }

    /// Returns the active parent window identifier while the modal sheet is open.
    pub fn parent_window(&self) -> Option<&str> {
        self.parent_window.as_deref()
    }

    /// Formats the geometry string `"<numerator>:<denominator>"` matching
    /// `[NSString stringWithFormat:@"%@:%@", _numeratorTextField.stringValue, _denominatorTextField.stringValue]`.
    pub fn format_geometry(&self) -> String {
        format!("{}:{}", self.numerator_text, self.denominator_text)
    }

    /// Parses the entered numerator and denominator fields into a validated `VlcRational`.
    pub fn parse_geometry_rational(&self) -> VlcResult<VlcRational> {
        let num = self
            .numerator_text
            .trim()
            .parse::<u32>()
            .map_err(|_| VlcError::InvalidArg(format!("invalid numerator: {:?}", self.numerator_text)))?;
        let den = self
            .denominator_text
            .trim()
            .parse::<u32>()
            .map_err(|_| VlcError::InvalidArg(format!("invalid denominator: {:?}", self.denominator_text)))?;
        if den == 0 {
            return Err(VlcError::InvalidArg("denominator must be non-zero".to_owned()));
        }
        Ok(VlcRational::new(num, den))
    }

    /// Mirrors `-[VLCCustomCropArWindowController runModalForWindow:completionHandler:]`.
    pub fn run_modal_for_window<F>(&mut self, parent_window: impl Into<String>, handler: F)
    where
        F: FnMut(ModalResponse, &str) + 'static,
    {
        self.completion_handler = Some(Box::new(handler));
        self.parent_window = Some(parent_window.into());
        self.sheet_active = true;
        self.window_visible = true;
    }

    /// Mirrors `-[VLCCustomCropArWindowController buttonPressed:]`.
    ///
    /// Orders the panel out, ends the sheet session, formats `"<num>:<den>"`,
    /// invokes the stored completion handler if present, and returns the
    /// `(ModalResponse, geometry)` pair.
    pub fn button_pressed(&mut self, sender: PanelButton) -> (ModalResponse, String) {
        self.window_visible = false;
        self.sheet_active = false;
        self.parent_window = None;

        let geometry = self.format_geometry();
        let response = match sender {
            PanelButton::Apply => ModalResponse::Ok,
            PanelButton::Cancel => ModalResponse::Cancel,
        };

        if let Some(handler) = self.completion_handler.as_mut() {
            handler(response, &geometry);
        }

        (response, geometry)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[test]
    fn init_and_window_did_load_populate_defaults() {
        let mut ctrl = VlcCustomCropArWindowController::new();
        assert_eq!(ctrl.window_nib_name(), "VLCCustomCropARPanel");
        assert!(!ctrl.is_loaded());

        ctrl.set_title("Custom Aspect Ratio");
        ctrl.window_did_load();

        assert!(ctrl.is_loaded());
        assert_eq!(ctrl.apply_button_title(), "Apply");
        assert_eq!(ctrl.cancel_button_title(), "Cancel");
        assert_eq!(ctrl.title_label(), "Custom Aspect Ratio");
    }

    #[test]
    fn modal_apply_and_cancel_invoke_completion_handler() {
        let mut ctrl = VlcCustomCropArWindowController::new();
        ctrl.window_did_load();
        ctrl.set_numerator("21");
        ctrl.set_denominator("9");

        let captured: Rc<RefCell<Vec<(ModalResponse, String)>>> = Rc::new(RefCell::new(Vec::new()));
        let captured_clone = Rc::clone(&captured);

        ctrl.run_modal_for_window("MainWindow", move |resp, geom| {
            captured_clone.borrow_mut().push((resp, geom.to_owned()));
        });
        assert!(ctrl.is_sheet_active());
        assert!(ctrl.is_window_visible());
        assert_eq!(ctrl.parent_window(), Some("MainWindow"));

        let (resp_ok, geom_ok) = ctrl.button_pressed(PanelButton::Apply);
        assert_eq!(resp_ok, ModalResponse::Ok);
        assert_eq!(resp_ok.as_ns_modal_response(), NS_MODAL_RESPONSE_OK);
        assert_eq!(geom_ok, "21:9");
        assert!(!ctrl.is_sheet_active());
        assert!(!ctrl.is_window_visible());
        assert_eq!(ctrl.parent_window(), None);

        ctrl.set_numerator("16");
        ctrl.set_denominator("10");
        let (resp_cancel, geom_cancel) = ctrl.button_pressed(PanelButton::Cancel);
        assert_eq!(resp_cancel, ModalResponse::Cancel);
        assert_eq!(resp_cancel.as_ns_modal_response(), NS_MODAL_RESPONSE_CANCEL);
        assert_eq!(geom_cancel, "16:10");

        let log = captured.borrow();
        assert_eq!(
            log.as_slice(),
            &[
                (ModalResponse::Ok, "21:9".to_owned()),
                (ModalResponse::Cancel, "16:10".to_owned()),
            ]
        );
    }

    #[test]
    fn format_and_parse_geometry_rational() {
        let mut ctrl = VlcCustomCropArWindowController::new();
        ctrl.set_numerator("16");
        ctrl.set_denominator("9");
        assert_eq!(ctrl.format_geometry(), "16:9");
        assert_eq!(ctrl.parse_geometry_rational(), Ok(VlcRational::new(16, 9)));

        ctrl.set_denominator("0");
        assert!(matches!(ctrl.parse_geometry_rational(), Err(VlcError::InvalidArg(_))));

        ctrl.set_numerator("abc");
        ctrl.set_denominator("9");
        assert!(matches!(ctrl.parse_geometry_rational(), Err(VlcError::InvalidArg(_))));
    }
}
