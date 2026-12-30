//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryWindowController.m`.
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! License: GPL-2.0-or-later (preserving upstream GNU General Public License v2 or later
//! provenance from `modules/gui/macosx/library/VLCLibraryWindowController.m`).

use std::collections::HashMap;

use crate::prelude::*;

/// Nib / XIB resource name passed to `-[NSWindowController initWithWindowNibName:]`.
pub const LIBRARY_WINDOW_NIB_NAME: &str = "VLCLibraryWindow";

/// Window restoration identifier (`VLCLibraryWindowIdentifier` in `VLCLibraryWindow.m`).
pub const LIBRARY_WINDOW_IDENTIFIER: &str = "VLCLibraryWindow";

/// Objective-C restoration class name registered via `-[NSWindow setRestorationClass:]`.
pub const LIBRARY_WINDOW_CONTROLLER_CLASS: &str = "VLCLibraryWindowController";

/// Minimum library window width in points (`VLCLibraryWindowMinimalWidth` in `VLCLibraryWindow.m`).
pub const LIBRARY_WINDOW_MINIMAL_WIDTH: f64 = 604.0;

/// Minimum library window height in points (`VLCLibraryWindowMinimalHeight` in `VLCLibraryWindow.m`).
pub const LIBRARY_WINDOW_MINIMAL_HEIGHT: f64 = 307.0;

/// `NSCoder` state key storing the selected navigation sidebar segment.
pub const LIBRARY_SELECTED_SEGMENT_STATE_KEY: &str = "macosx-library-selected-segment";

/// Two-dimensional size in AppKit points (`NSSize`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowSize {
    pub width: f64,
    pub height: f64,
}

impl WindowSize {
    /// Creates a new `WindowSize`.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

impl Default for WindowSize {
    fn default() -> Self {
        Self::new(LIBRARY_WINDOW_MINIMAL_WIDTH, LIBRARY_WINDOW_MINIMAL_HEIGHT)
    }
}

/// Pure-Rust representation of `VLCLibraryWindowNavigationSidebarViewController`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryNavigationSidebarViewController {
    selected_segment: Option<i64>,
}

impl LibraryNavigationSidebarViewController {
    /// Creates a new sidebar controller with no segment selected yet.
    pub const fn new() -> Self {
        Self {
            selected_segment: None,
        }
    }

    /// Selects the sidebar segment matching `-[VLCLibraryWindowNavigationSidebarViewController selectSegment:]`.
    pub fn select_segment(&mut self, segment_type: i64) {
        self.selected_segment = Some(segment_type);
    }

    /// Returns the currently selected segment identifier, if any.
    pub const fn selected_segment(&self) -> Option<i64> {
        self.selected_segment
    }
}

/// Pure-Rust representation of `VLCLibraryWindowSplitViewController`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryWindowSplitViewController {
    pub nav_sidebar_view_controller: LibraryNavigationSidebarViewController,
}

/// Pure-Rust model of `VLCLibraryWindow` state managed by `VLCLibraryWindowController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryWindow {
    pub identifier: String,
    pub restoration_class: Option<String>,
    pub excluded_from_windows_menu: bool,
    pub accepts_mouse_moved_events: bool,
    pub content_min_size: WindowSize,
    pub split_view_controller: LibraryWindowSplitViewController,
}

impl Default for VlcLibraryWindow {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibraryWindow {
    /// Creates a `VlcLibraryWindow` with its default AppKit properties before `windowDidLoad`.
    pub fn new() -> Self {
        Self {
            identifier: LIBRARY_WINDOW_IDENTIFIER.to_string(),
            restoration_class: None,
            excluded_from_windows_menu: false,
            accepts_mouse_moved_events: false,
            content_min_size: WindowSize::new(0.0, 0.0),
            split_view_controller: LibraryWindowSplitViewController::default(),
        }
    }

    /// Sets the restoration class name (`setRestorationClass:`).
    pub fn set_restoration_class(&mut self, class_name: impl Into<String>) {
        self.restoration_class = Some(class_name.into());
    }

    /// Sets whether the window is excluded from the macOS Window menu (`setExcludedFromWindowsMenu:`).
    pub fn set_excluded_from_windows_menu(&mut self, excluded: bool) {
        self.excluded_from_windows_menu = excluded;
    }

    /// Sets whether the window accepts mouse-moved events (`setAcceptsMouseMovedEvents:`).
    pub fn set_accepts_mouse_moved_events(&mut self, accepts: bool) {
        self.accepts_mouse_moved_events = accepts;
    }

    /// Sets the minimum content size (`setContentMinSize:`).
    pub fn set_content_min_size(&mut self, size: WindowSize) {
        self.content_min_size = size;
    }
}

/// Keyed archive state mirroring `NSCoder` for window state restoration.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcWindowCoderState {
    values: HashMap<String, VlcValue>,
}

impl VlcWindowCoderState {
    /// Creates an empty restoration archive.
    pub fn new() -> Self {
        Self::default()
    }

    /// Encodes an integer value for `key` (`encodeInteger:forKey:`).
    pub fn encode_integer(&mut self, value: i64, key: impl Into<String>) {
        self.values.insert(key.into(), VlcValue::Int(value));
    }

    /// Decodes an integer value for `key` (`decodeIntegerForKey:`), returning `0` when absent
    /// or non-integer, matching Cocoa `NSCoder` semantics.
    pub fn decode_integer_for_key(&self, key: &str) -> i64 {
        match self.values.get(key) {
            Some(VlcValue::Int(v)) => *v,
            _ => 0,
        }
    }
}

/// Pure-Rust representation of `VLCMain.sharedInstance` state used by `VLCLibraryWindowController`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcMainState {
    pub library_window_controller: Option<VlcLibraryWindowController>,
    pub library_window: VlcLibraryWindow,
}

impl VlcMainState {
    /// Creates a new `VlcMainState` with no window controller yet instantiated.
    pub fn new() -> Self {
        Self::default()
    }
}

/// Controller for the macOS library window (`VLCLibraryWindowController`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryWindowController {
    window_nib_name: String,
    restoration_class_name: String,
    window_loaded: bool,
}

impl Default for VlcLibraryWindowController {
    fn default() -> Self {
        Self::init_with_library_window()
    }
}

impl VlcLibraryWindowController {
    /// Equivalent to `-[VLCLibraryWindowController initWithLibraryWindow]`.
    pub fn init_with_library_window() -> Self {
        Self {
            window_nib_name: LIBRARY_WINDOW_NIB_NAME.to_string(),
            restoration_class_name: LIBRARY_WINDOW_CONTROLLER_CLASS.to_string(),
            window_loaded: false,
        }
    }

    /// Returns the nib name configured at initialization (`@"VLCLibraryWindow"`).
    pub fn window_nib_name(&self) -> &str {
        &self.window_nib_name
    }

    /// Returns whether `window_did_load` has been executed on this controller.
    pub const fn is_window_loaded(&self) -> bool {
        self.window_loaded
    }

    /// Equivalent to `-[VLCLibraryWindowController windowDidLoad]`.
    ///
    /// Configures the window's restoration class, excludes it from the Windows menu,
    /// enables mouse-moved events, and sets the minimal content size.
    pub fn window_did_load(&mut self, window: &mut VlcLibraryWindow) {
        window.set_restoration_class(self.restoration_class_name.clone());
        window.set_excluded_from_windows_menu(true);
        window.set_accepts_mouse_moved_events(true);
        window.set_content_min_size(WindowSize::new(
            LIBRARY_WINDOW_MINIMAL_WIDTH,
            LIBRARY_WINDOW_MINIMAL_HEIGHT,
        ));
        self.window_loaded = true;
    }

    /// Equivalent to `+[VLCLibraryWindowController restoreWindowWithIdentifier:state:completionHandler:]`.
    ///
    /// Returns `true` if `identifier` matches [`LIBRARY_WINDOW_IDENTIFIER`] and the completion
    /// handler was invoked with the restored library window, or `false` if the identifier did
    /// not match (early return in upstream).
    pub fn restore_window_with_identifier<F>(
        identifier: &str,
        state: &VlcWindowCoderState,
        main: &mut VlcMainState,
        completion_handler: F,
    ) -> bool
    where
        F: FnOnce(Option<&VlcLibraryWindow>, Option<&VlcError>),
    {
        if identifier != LIBRARY_WINDOW_IDENTIFIER {
            return false;
        }

        if main.library_window_controller.is_none() {
            let mut controller = Self::init_with_library_window();
            controller.window_did_load(&mut main.library_window);
            main.library_window_controller = Some(controller);
        }

        let selected_segment = state.decode_integer_for_key(LIBRARY_SELECTED_SEGMENT_STATE_KEY);
        main.library_window
            .split_view_controller
            .nav_sidebar_view_controller
            .select_segment(selected_segment);

        completion_handler(Some(&main.library_window), None);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_and_window_did_load_configures_library_window() {
        let mut controller = VlcLibraryWindowController::init_with_library_window();
        assert_eq!(controller.window_nib_name(), LIBRARY_WINDOW_NIB_NAME);
        assert!(!controller.is_window_loaded());

        let mut window = VlcLibraryWindow::new();
        controller.window_did_load(&mut window);

        assert!(controller.is_window_loaded());
        assert_eq!(
            window.restoration_class.as_deref(),
            Some(LIBRARY_WINDOW_CONTROLLER_CLASS)
        );
        assert!(window.excluded_from_windows_menu);
        assert!(window.accepts_mouse_moved_events);
        assert_eq!(
            window.content_min_size,
            WindowSize::new(LIBRARY_WINDOW_MINIMAL_WIDTH, LIBRARY_WINDOW_MINIMAL_HEIGHT)
        );
    }

    #[test]
    fn restore_window_ignores_non_matching_identifier() {
        let mut main = VlcMainState::new();
        let mut state = VlcWindowCoderState::new();
        state.encode_integer(4, LIBRARY_SELECTED_SEGMENT_STATE_KEY);

        let mut callback_called = false;
        let handled = VlcLibraryWindowController::restore_window_with_identifier(
            "OtherWindowIdentifier",
            &state,
            &mut main,
            |_win, _err| {
                callback_called = true;
            },
        );

        assert!(!handled);
        assert!(!callback_called);
        assert!(main.library_window_controller.is_none());
        assert_eq!(
            main.library_window
                .split_view_controller
                .nav_sidebar_view_controller
                .selected_segment(),
            None
        );
    }

    #[test]
    fn restore_window_initializes_controller_and_restores_selected_segment() {
        let mut main = VlcMainState::new();
        let mut state = VlcWindowCoderState::new();
        state.encode_integer(16, LIBRARY_SELECTED_SEGMENT_STATE_KEY);

        let mut restored_segment = None;
        let mut had_error = false;
        let handled = VlcLibraryWindowController::restore_window_with_identifier(
            LIBRARY_WINDOW_IDENTIFIER,
            &state,
            &mut main,
            |win, err| {
                had_error = err.is_some();
                restored_segment = win.and_then(|w| {
                    w.split_view_controller
                        .nav_sidebar_view_controller
                        .selected_segment()
                });
            },
        );

        assert!(handled);
        assert!(!had_error);
        assert_eq!(restored_segment, Some(16));
        assert!(main.library_window_controller.is_some());
        assert_eq!(
            main.library_window.restoration_class.as_deref(),
            Some(LIBRARY_WINDOW_CONTROLLER_CLASS)
        );
    }

    #[test]
    fn restore_window_defaults_missing_segment_to_zero_and_reuses_controller() {
        let mut main = VlcMainState::new();
        let existing_controller = VlcLibraryWindowController::init_with_library_window();
        main.library_window_controller = Some(existing_controller);

        let empty_state = VlcWindowCoderState::new();
        let mut restored_segment = None;
        let handled = VlcLibraryWindowController::restore_window_with_identifier(
            LIBRARY_WINDOW_IDENTIFIER,
            &empty_state,
            &mut main,
            |win, err| {
                assert!(err.is_none());
                restored_segment = win.and_then(|w| {
                    w.split_view_controller
                        .nav_sidebar_view_controller
                        .selected_segment()
                });
            },
        );

        assert!(handled);
        assert_eq!(restored_segment, Some(0));
    }
}
