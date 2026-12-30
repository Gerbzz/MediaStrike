//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/panels/dialogs/VLCCustomCropArWindowController.h`
//!
//! Controller interface for the macOS custom crop / aspect-ratio dialog panel.
//!
//! Upstream provenance:
//! - Copyright (C) 2019 VideoLAN and authors
//! - Author: Felix Paul Kühne <fkuehne # videolan.org>
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later / LGPL-2.1-or-later provenance)

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// AppKit `NSModalResponseOK` equivalent returned when the user clicks Apply.
pub const NS_MODAL_RESPONSE_OK: isize = 1;

/// AppKit `NSModalResponseCancel` equivalent returned when the user clicks Cancel.
pub const NS_MODAL_RESPONSE_CANCEL: isize = 0;

/// Default Nib resource name associated with `VLCCustomCropArWindowController`.
pub const CUSTOM_CROP_AR_PANEL_NIB_NAME: &str = "VLCCustomCropARPanel";

/// Modal response codes emitted by [`VlcCustomCropArWindowController`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(isize)]
pub enum ModalResponse {
    Cancel = NS_MODAL_RESPONSE_CANCEL,
    Ok = NS_MODAL_RESPONSE_OK,
}

impl From<ModalResponse> for isize {
    fn from(value: ModalResponse) -> Self {
        value as isize
    }
}

impl TryFrom<isize> for ModalResponse {
    type Error = VlcError;

    fn try_from(value: isize) -> Result<Self, Self::Error> {
        match value {
            NS_MODAL_RESPONSE_OK => Ok(Self::Ok),
            NS_MODAL_RESPONSE_CANCEL => Ok(Self::Cancel),
            _ => Err(VlcError::InvalidArg(format!(
                "unsupported modal response code: {value}"
            ))),
        }
    }
}

/// Pure-Rust model of an AppKit `NSButton` outlet.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ButtonOutlet {
    pub title: String,
    pub enabled: bool,
}

impl Default for ButtonOutlet {
    fn default() -> Self {
        Self {
            title: String::new(),
            enabled: true,
        }
    }
}

/// Pure-Rust model of an AppKit `NSTextField` outlet.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TextFieldOutlet {
    pub string_value: String,
    pub placeholder_string: String,
}

/// Pure-Rust representation of a parent `NSWindow` hosting the modal sheet.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ModalParentWindow {
    pub title: String,
    pub visible: bool,
    pub active_sheet_nib: Option<String>,
}

/// Identifies the sender passed to `buttonPressed:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CropArButton {
    Apply,
    Cancel,
}

/// Completion callback corresponding to `CustomCropArCompletionHandler`:
/// `(returnCode, geometry)`.
pub type CustomCropArCompletionHandler = Box<dyn FnMut(isize, &str) + Send>;

/// Pure-Rust equivalent of the Objective-C `@interface VLCCustomCropArWindowController`.
pub struct VlcCustomCropArWindowController {
    /// Outlet for the cancel button (`cancelButton`).
    pub cancel_button: ButtonOutlet,
    /// Outlet for the apply button (`applyButton`).
    pub apply_button: ButtonOutlet,
    /// Outlet for the dialog title label (`titleLabel`).
    pub title_label: TextFieldOutlet,
    /// Outlet for the numerator input field (`numeratorTextField`).
    pub numerator_text_field: TextFieldOutlet,
    /// Outlet for the denominator input field (`denominatorTextField`).
    pub denominator_text_field: TextFieldOutlet,
    /// Window/panel title (`title`).
    pub title: String,
    /// Nib name used by the window controller (`VLCCustomCropARPanel`).
    pub window_nib_name: &'static str,
    /// Whether `windowDidLoad` has initialized the panel outlets.
    pub is_window_loaded: bool,
    /// Whether the panel is currently presented modally as a sheet.
    pub is_modal_active: bool,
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
            .field("cancel_button", &self.cancel_button)
            .field("apply_button", &self.apply_button)
            .field("title_label", &self.title_label)
            .field("numerator_text_field", &self.numerator_text_field)
            .field("denominator_text_field", &self.denominator_text_field)
            .field("title", &self.title)
            .field("window_nib_name", &self.window_nib_name)
            .field("is_window_loaded", &self.is_window_loaded)
            .field("is_modal_active", &self.is_modal_active)
            .field("has_completion_handler", &self.completion_handler.is_some())
            .finish()
    }
}

impl VlcCustomCropArWindowController {
    /// Initializes a new custom crop / aspect-ratio window controller.
    pub fn new() -> Self {
        Self {
            cancel_button: ButtonOutlet::default(),
            apply_button: ButtonOutlet::default(),
            title_label: TextFieldOutlet::default(),
            numerator_text_field: TextFieldOutlet::default(),
            denominator_text_field: TextFieldOutlet::default(),
            title: String::new(),
            window_nib_name: CUSTOM_CROP_AR_PANEL_NIB_NAME,
            is_window_loaded: false,
            is_modal_active: false,
            completion_handler: None,
        }
    }

    /// Initializes localized control labels and syncs `title_label` with `self.title`.
    pub fn window_did_load(&mut self) {
        self.apply_button.title = String::from("Apply");
        self.cancel_button.title = String::from("Cancel");
        self.title_label.string_value = self.title.clone();
        self.is_window_loaded = true;
    }

    /// Updates the controller `title` and synchronizes `title_label` if loaded.
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
        if self.is_window_loaded {
            self.title_label.string_value = self.title.clone();
        }
    }

    /// Formats the entered geometry string (`"<numerator>:<denominator>"`).
    pub fn geometry(&self) -> String {
        format!(
            "{}:{}",
            self.numerator_text_field.string_value, self.denominator_text_field.string_value
        )
    }

    /// Parses the entered numerator and denominator fields into a validated [`VlcRational`].
    pub fn parse_rational(&self) -> VlcResult<VlcRational> {
        let num_str = self.numerator_text_field.string_value.trim();
        let den_str = self.denominator_text_field.string_value.trim();

        let num: u32 = num_str.parse().map_err(|_| {
            VlcError::InvalidArg(format!("invalid numerator value: {num_str:?}"))
        })?;
        let den: u32 = den_str.parse().map_err(|_| {
            VlcError::InvalidArg(format!("invalid denominator value: {den_str:?}"))
        })?;

        if num == 0 || den == 0 {
            return Err(VlcError::InvalidArg(String::from(
                "crop/aspect ratio numerator and denominator must be greater than zero",
            )));
        }

        Ok(VlcRational::new(num, den))
    }

    /// Returns whether a completion handler is currently registered.
    pub fn has_completion_handler(&self) -> bool {
        self.completion_handler.is_some()
    }

    /// Presents the panel as a modal sheet attached to `window` and registers `handler`.
    ///
    /// Mirrors `- (void)runModalForWindow:(NSWindow *)window completionHandler:(CustomCropArCompletionHandler)handler;`.
    pub fn run_modal_for_window(
        &mut self,
        window: &mut ModalParentWindow,
        handler: CustomCropArCompletionHandler,
    ) {
        if !self.is_window_loaded {
            self.window_did_load();
        }
        self.completion_handler = Some(handler);
        self.is_modal_active = true;
        window.active_sheet_nib = Some(String::from(self.window_nib_name));
    }

    /// Handles `Apply` or `Cancel` button presses, ends the sheet, and invokes the completion handler.
    ///
    /// Mirrors `- (IBAction)buttonPressed:(id)sender;`.
    pub fn button_pressed(
        &mut self,
        sender: CropArButton,
        parent_window: Option<&mut ModalParentWindow>,
    ) -> (ModalResponse, String) {
        self.is_modal_active = false;
        if let Some(window) = parent_window {
            window.active_sheet_nib = None;
        }

        let geometry = self.geometry();
        let response = match sender {
            CropArButton::Apply => ModalResponse::Ok,
            CropArButton::Cancel => ModalResponse::Cancel,
        };

        if let Some(handler) = self.completion_handler.as_mut() {
            handler(response.into(), &geometry);
        }

        (response, geometry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn modal_response_roundtrip() {
        assert_eq!(isize::from(ModalResponse::Ok), NS_MODAL_RESPONSE_OK);
        assert_eq!(isize::from(ModalResponse::Cancel), NS_MODAL_RESPONSE_CANCEL);
        assert_eq!(ModalResponse::try_from(1), Ok(ModalResponse::Ok));
        assert_eq!(ModalResponse::try_from(0), Ok(ModalResponse::Cancel));
        assert!(ModalResponse::try_from(42).is_err());
    }

    #[test]
    fn run_modal_and_apply_invokes_completion_with_geometry() {
        let mut controller = VlcCustomCropArWindowController::new();
        controller.set_title("Custom Aspect Ratio");
        controller.numerator_text_field.string_value = String::from("16");
        controller.denominator_text_field.string_value = String::from("9");

        let mut parent = ModalParentWindow {
            title: String::from("VLC Main Window"),
            visible: true,
            active_sheet_nib: None,
        };

        let captured: Arc<Mutex<Option<(isize, String)>>> = Arc::new(Mutex::new(None));
        let captured_clone = Arc::clone(&captured);

        controller.run_modal_for_window(
            &mut parent,
            Box::new(move |code, geom| {
                *captured_clone.lock().unwrap() = Some((code, geom.to_string()));
            }),
        );

        assert!(controller.is_window_loaded);
        assert!(controller.is_modal_active);
        assert_eq!(controller.title_label.string_value, "Custom Aspect Ratio");
        assert_eq!(
            parent.active_sheet_nib.as_deref(),
            Some(CUSTOM_CROP_AR_PANEL_NIB_NAME)
        );

        let (resp, geom) = controller.button_pressed(CropArButton::Apply, Some(&mut parent));
        assert_eq!(resp, ModalResponse::Ok);
        assert_eq!(geom, "16:9");
        assert!(!controller.is_modal_active);
        assert_eq!(parent.active_sheet_nib, None);

        let guard = captured.lock().unwrap();
        assert_eq!(guard.as_ref(), Some(&(NS_MODAL_RESPONSE_OK, String::from("16:9"))));
    }

    #[test]
    fn cancel_button_returns_cancel_response_and_parse_rational_validates() {
        let mut controller = VlcCustomCropArWindowController::new();
        controller.numerator_text_field.string_value = String::from("21");
        controller.denominator_text_field.string_value = String::from("9");

        assert_eq!(controller.parse_rational(), Ok(VlcRational::new(21, 9)));

        let (resp, geom) = controller.button_pressed(CropArButton::Cancel, None);
        assert_eq!(resp, ModalResponse::Cancel);
        assert_eq!(geom, "21:9");

        controller.denominator_text_field.string_value = String::from("0");
        assert!(controller.parse_rational().is_err());

        controller.numerator_text_field.string_value = String::from("abc");
        assert!(controller.parse_rational().is_err());
    }
}
