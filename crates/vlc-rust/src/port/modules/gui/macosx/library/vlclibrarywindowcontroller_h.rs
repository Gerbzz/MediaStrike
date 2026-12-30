//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryWindowController.h`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later).

use std::collections::HashMap;

#[allow(unused_imports)]
use crate::prelude::*;

/// Default nib/window name associated with `VLCLibraryWindowController`.
pub const VLC_LIBRARY_WINDOW_NIB_NAME: &str = "VLCLibraryWindow";

/// Default window restoration identifier for the macOS library window.
pub const VLC_LIBRARY_WINDOW_IDENTIFIER: &str = "VLCLibraryWindow";

/// Typed key-value state container modeling AppKit's `NSCoder` state passed
/// to `NSWindowRestoration` callbacks.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct WindowRestorationState {
    integers: HashMap<String, i64>,
    strings: HashMap<String, String>,
    bools: HashMap<String, bool>,
}

impl WindowRestorationState {
    /// Creates an empty restoration state archive.
    pub fn new() -> Self {
        Self::default()
    }

    /// Encodes a signed integer value under `key`.
    pub fn encode_integer(&mut self, key: impl Into<String>, value: i64) {
        self.integers.insert(key.into(), value);
    }

    /// Decodes a signed integer value previously stored under `key`.
    pub fn decode_integer(&self, key: &str) -> Option<i64> {
        self.integers.get(key).copied()
    }

    /// Encodes a string value under `key`.
    pub fn encode_string(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.strings.insert(key.into(), value.into());
    }

    /// Decodes a string value previously stored under `key`.
    pub fn decode_string(&self, key: &str) -> Option<&str> {
        self.strings.get(key).map(String::as_str)
    }

    /// Encodes a boolean flag under `key`.
    pub fn encode_bool(&mut self, key: impl Into<String>, value: bool) {
        self.bools.insert(key.into(), value);
    }

    /// Decodes a boolean flag previously stored under `key`.
    pub fn decode_bool(&self, key: &str) -> Option<bool> {
        self.bools.get(key).copied()
    }

    /// Returns `true` if `key` exists in any encoded section.
    pub fn contains_key(&self, key: &str) -> bool {
        self.integers.contains_key(key)
            || self.strings.contains_key(key)
            || self.bools.contains_key(key)
    }

    /// Returns the total number of encoded entries across all sections.
    pub fn len(&self) -> usize {
        self.integers.len() + self.strings.len() + self.bools.len()
    }

    /// Returns `true` when no entries have been encoded.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Rust trait mirroring AppKit's `NSWindowRestoration` protocol adopted by
/// `VLCLibraryWindowController`.
pub trait WindowRestoration: Sized {
    /// Restores a window controller matching `identifier` from `state`.
    fn restore_window_with_identifier(
        identifier: &str,
        state: &WindowRestorationState,
    ) -> VlcResult<Self>;
}

/// Pure-Rust representation of `@interface VLCLibraryWindowController : NSWindowController<NSWindowRestoration>`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryWindowController {
    window_nib_name: String,
    window_loaded: bool,
    restoration_identifier: Option<String>,
    excluded_from_windows_menu: bool,
    accepts_mouse_moved_events: bool,
    content_min_size: Option<(f64, f64)>,
    restored_state: WindowRestorationState,
}

impl VlcLibraryWindowController {
    /// Designated initializer mirroring `- (instancetype)initWithLibraryWindow`.
    pub fn init_with_library_window() -> Self {
        Self {
            window_nib_name: VLC_LIBRARY_WINDOW_NIB_NAME.to_owned(),
            window_loaded: false,
            restoration_identifier: Some(VLC_LIBRARY_WINDOW_IDENTIFIER.to_owned()),
            excluded_from_windows_menu: false,
            accepts_mouse_moved_events: false,
            content_min_size: None,
            restored_state: WindowRestorationState::new(),
        }
    }

    /// Returns the associated window nib name (`NSWindowController.windowNibName`).
    pub fn window_nib_name(&self) -> &str {
        &self.window_nib_name
    }

    /// Returns whether the managed window has been loaded (`NSWindowController.windowLoaded`).
    pub fn is_window_loaded(&self) -> bool {
        self.window_loaded
    }

    /// Loads the library window if not already loaded, mirroring `NSWindowController.loadWindow`
    /// and `windowDidLoad` initialization semantics.
    pub fn load_window(&mut self) {
        if !self.window_loaded {
            self.window_loaded = true;
            self.excluded_from_windows_menu = true;
            self.accepts_mouse_moved_events = true;
        }
    }

    /// Returns the window restoration identifier, if configured.
    pub fn restoration_identifier(&self) -> Option<&str> {
        self.restoration_identifier.as_deref()
    }

    /// Updates the window restoration identifier.
    pub fn set_restoration_identifier(&mut self, identifier: impl Into<String>) -> VlcResult<()> {
        let id = identifier.into();
        if id.is_empty() {
            return Err(VlcError::InvalidArg(
                "restoration identifier must not be empty".to_owned(),
            ));
        }
        self.restoration_identifier = Some(id);
        Ok(())
    }

    /// Returns whether the window is excluded from the macOS Windows menu.
    pub fn is_excluded_from_windows_menu(&self) -> bool {
        self.excluded_from_windows_menu
    }

    /// Returns whether the window accepts mouse-moved events.
    pub fn accepts_mouse_moved_events(&self) -> bool {
        self.accepts_mouse_moved_events
    }

    /// Returns the configured minimum content size `(width, height)`, if set.
    pub fn content_min_size(&self) -> Option<(f64, f64)> {
        self.content_min_size
    }

    /// Sets the minimum content size `(width, height)`, rejecting negative or non-finite values.
    pub fn set_content_min_size(&mut self, width: f64, height: f64) -> VlcResult<()> {
        if !width.is_finite() || !height.is_finite() || width < 0.0 || height < 0.0 {
            return Err(VlcError::InvalidArg(
                "content_min_size dimensions must be finite and non-negative".to_owned(),
            ));
        }
        self.content_min_size = Some((width, height));
        Ok(())
    }

    /// Returns the restoration state associated with this controller.
    pub fn restored_state(&self) -> &WindowRestorationState {
        &self.restored_state
    }
}

impl Default for VlcLibraryWindowController {
    fn default() -> Self {
        Self::init_with_library_window()
    }
}

impl WindowRestoration for VlcLibraryWindowController {
    fn restore_window_with_identifier(
        identifier: &str,
        state: &WindowRestorationState,
    ) -> VlcResult<Self> {
        if identifier.is_empty() {
            return Err(VlcError::InvalidArg(
                "cannot restore window with an empty identifier".to_owned(),
            ));
        }

        let mut controller = Self::init_with_library_window();
        controller.set_restoration_identifier(identifier)?;
        controller.load_window();
        controller.restored_state = state.clone();
        Ok(controller)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_library_window_sets_expected_defaults() {
        let controller = VlcLibraryWindowController::init_with_library_window();
        assert_eq!(controller.window_nib_name(), VLC_LIBRARY_WINDOW_NIB_NAME);
        assert_eq!(
            controller.restoration_identifier(),
            Some(VLC_LIBRARY_WINDOW_IDENTIFIER)
        );
        assert!(!controller.is_window_loaded());
        assert_eq!(controller, VlcLibraryWindowController::default());
    }

    #[test]
    fn load_window_and_min_size_validation() {
        let mut controller = VlcLibraryWindowController::init_with_library_window();
        controller.load_window();
        assert!(controller.is_window_loaded());
        assert!(controller.is_excluded_from_windows_menu());
        assert!(controller.accepts_mouse_moved_events());

        assert!(controller.set_content_min_size(640.0, 480.0).is_ok());
        assert_eq!(controller.content_min_size(), Some((640.0, 480.0)));

        assert!(matches!(
            controller.set_content_min_size(-1.0, 480.0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            controller.set_content_min_size(640.0, f64::NAN),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn restoration_state_roundtrip() {
        let mut state = WindowRestorationState::new();
        assert!(state.is_empty());

        state.encode_integer("selected-segment", 2);
        state.encode_string("view-mode", "grid");
        state.encode_bool("sidebar-collapsed", false);

        assert_eq!(state.len(), 3);
        assert!(state.contains_key("selected-segment"));
        assert_eq!(state.decode_integer("selected-segment"), Some(2));
        assert_eq!(state.decode_string("view-mode"), Some("grid"));
        assert_eq!(state.decode_bool("sidebar-collapsed"), Some(false));
        assert_eq!(state.decode_integer("missing"), None);
    }

    #[test]
    fn restore_window_with_identifier_handles_valid_and_empty_ids() {
        let mut state = WindowRestorationState::new();
        state.encode_integer("macosx-library-selected-segment", 1);

        let restored = VlcLibraryWindowController::restore_window_with_identifier(
            VLC_LIBRARY_WINDOW_IDENTIFIER,
            &state,
        )
        .expect("valid identifier should restore controller");

        assert!(restored.is_window_loaded());
        assert_eq!(
            restored.restoration_identifier(),
            Some(VLC_LIBRARY_WINDOW_IDENTIFIER)
        );
        assert_eq!(
            restored
                .restored_state()
                .decode_integer("macosx-library-selected-segment"),
            Some(1)
        );

        let err = VlcLibraryWindowController::restore_window_with_identifier("", &state)
            .expect_err("empty identifier must fail");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
