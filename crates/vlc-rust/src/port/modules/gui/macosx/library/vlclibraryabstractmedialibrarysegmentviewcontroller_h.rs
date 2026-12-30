//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryAbstractMediaLibrarySegmentViewController.h`.
//!
//! Upstream `videolan/vlc` provenance:
//! - Path: `modules/gui/macosx/library/VLCLibraryAbstractMediaLibrarySegmentViewController.h`
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later
//!
//! Declares the abstract media-library segment view controller interface for macOS:
//! - Tracks whether the segment view controller is connected to library model notifications.
//! - Requires subclasses to supply placeholder image size constraints and the active
//!   `VLCLibraryDataSource` implementation.
//! - Provides `connect` and `disconnect` lifecycle transitions that forward to the
//!   current data source while preserving controller connection state across temporary loads.

use crate::prelude::*;

/// Minimal pure-Rust representation of `@protocol VLCLibraryDataSource`.
///
/// Mirrors `VLCLibraryDataSource.h` where both `connect` and `disconnect` are
/// optional lifecycle hooks invoked by `VLCLibraryAbstractMediaLibrarySegmentViewController`.
pub trait VlcLibraryDataSource {
    /// Connects the data source to its underlying media library notifications/model.
    fn connect(&mut self) {}

    /// Disconnects the data source from its underlying media library notifications/model.
    fn disconnect(&mut self) {}
}

/// Layout dimension targeted by a placeholder size constraint.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LayoutAttribute {
    #[default]
    Unspecified,
    Width,
    Height,
}

/// Pure-Rust value model of an `NSLayoutConstraint` used for
/// `placeholderImageViewSizeConstraints`.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraint {
    pub identifier: Option<String>,
    pub attribute: LayoutAttribute,
    pub constant: f64,
    pub multiplier: f64,
    pub priority: f32,
    pub active: bool,
}

impl Default for LayoutConstraint {
    fn default() -> Self {
        Self {
            identifier: None,
            attribute: LayoutAttribute::Unspecified,
            constant: 0.0,
            multiplier: 1.0,
            priority: 1000.0,
            active: true,
        }
    }
}

impl LayoutConstraint {
    /// Creates an active layout constraint with default multiplier (`1.0`) and required priority (`1000.0`).
    pub fn new(attribute: LayoutAttribute, constant: f64) -> Self {
        Self {
            attribute,
            constant,
            ..Self::default()
        }
    }

    /// Creates a fixed-width layout constraint.
    pub fn width(constant: f64) -> Self {
        Self::new(LayoutAttribute::Width, constant)
    }

    /// Creates a fixed-height layout constraint.
    pub fn height(constant: f64) -> Self {
        Self::new(LayoutAttribute::Height, constant)
    }

    /// Attaches a debug/accessibility identifier to this constraint.
    pub fn with_identifier(mut self, identifier: impl Into<String>) -> Self {
        self.identifier = Some(identifier.into());
        self
    }

    /// Sets the Cocoa-style layout priority (typically `1.0..=1000.0`).
    pub fn with_priority(mut self, priority: f32) -> Self {
        self.priority = priority;
        self
    }

    /// Sets whether the constraint is initially active.
    pub fn with_active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Updates the active state of this constraint.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }
}

/// Abstract base interface inherited from `VLCLibraryAbstractSegmentViewController`.
pub trait VlcLibraryAbstractSegmentViewControllerBase {
    /// Identifier or title of the owning `VLCLibraryWindow`, if attached.
    fn library_window_id(&self) -> Option<&str> {
        None
    }

    /// Optional toolbar section title associated with the segment view.
    fn toolbar_section_title(&self) -> Option<&str> {
        None
    }
}

/// Subclass overrides required by `VLCLibraryAbstractMediaLibrarySegmentViewController`.
///
/// Mirrors the header contract:
/// `// Implement getters for these properties in subclass`
/// - `placeholderImageViewSizeConstraints`
/// - `currentDataSource`
pub trait VlcLibraryMediaLibrarySegmentSubclass {
    /// Mirrors `@property (readonly) NSArray<NSLayoutConstraint *> *placeholderImageViewSizeConstraints;`.
    fn placeholder_image_view_size_constraints(&self) -> &[LayoutConstraint] {
        &[]
    }

    /// Mirrors `@property (readonly) id<VLCLibraryDataSource> currentDataSource;`.
    fn current_data_source(&self) -> Option<&dyn VlcLibraryDataSource> {
        None
    }

    /// Mutable access to `currentDataSource` used by `connect` and `disconnect`.
    fn current_data_source_mut(&mut self) -> Option<&mut dyn VlcLibraryDataSource> {
        None
    }
}

/// Default empty subclass implementation matching the base Objective-C implementation,
/// where `currentDataSource` returns `nil` and no placeholder size constraints are supplied.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct DefaultMediaLibrarySegment;

impl VlcLibraryMediaLibrarySegmentSubclass for DefaultMediaLibrarySegment {}

/// Pure-Rust representation of `VLCLibraryAbstractMediaLibrarySegmentViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryAbstractMediaLibrarySegmentViewController<S = DefaultMediaLibrarySegment> {
    connected: bool,
    library_window_id: Option<String>,
    toolbar_section_title: Option<String>,
    subclass: S,
}

impl Default for VlcLibraryAbstractMediaLibrarySegmentViewController<DefaultMediaLibrarySegment> {
    fn default() -> Self {
        Self::new(DefaultMediaLibrarySegment)
    }
}

impl<S> VlcLibraryAbstractMediaLibrarySegmentViewController<S> {
    /// Constructs a new controller wrapping the concrete subclass state in a disconnected state.
    pub fn new(subclass: S) -> Self {
        Self {
            connected: false,
            library_window_id: None,
            toolbar_section_title: None,
            subclass,
        }
    }

    /// Constructs a controller associated with a `VLCLibraryWindow` identifier.
    pub fn with_library_window(subclass: S, library_window_id: impl Into<String>) -> Self {
        Self {
            connected: false,
            library_window_id: Some(library_window_id.into()),
            toolbar_section_title: None,
            subclass,
        }
    }

    /// Sets the toolbar section title inherited from `VLCLibraryAbstractSegmentViewController`.
    pub fn with_toolbar_section_title(mut self, title: impl Into<String>) -> Self {
        self.toolbar_section_title = Some(title.into());
        self
    }

    /// Mirrors `@property (readonly) BOOL connected;` (meaning connected to library model notifications).
    pub fn connected(&self) -> bool {
        self.connected
    }

    /// Returns a shared reference to the subclass state.
    pub fn subclass(&self) -> &S {
        &self.subclass
    }

    /// Returns a mutable reference to the subclass state.
    pub fn subclass_mut(&mut self) -> &mut S {
        &mut self.subclass
    }

    /// Unwraps the controller and returns the underlying subclass state.
    pub fn into_inner(self) -> S {
        self.subclass
    }
}

impl<S: VlcLibraryMediaLibrarySegmentSubclass> VlcLibraryAbstractMediaLibrarySegmentViewController<S> {
    /// Mirrors `@property (readonly) NSArray<NSLayoutConstraint *> *placeholderImageViewSizeConstraints;`.
    pub fn placeholder_image_view_size_constraints(&self) -> &[LayoutConstraint] {
        self.subclass.placeholder_image_view_size_constraints()
    }

    /// Mirrors `@property (readonly) id<VLCLibraryDataSource> currentDataSource;`.
    pub fn current_data_source(&self) -> Option<&dyn VlcLibraryDataSource> {
        self.subclass.current_data_source()
    }

    /// Mirrors `- (void)connect;`.
    ///
    /// Forwards `connect` to `currentDataSource` when present and marks `connected` as `true`.
    pub fn connect(&mut self) {
        if let Some(data_source) = self.subclass.current_data_source_mut() {
            data_source.connect();
        }
        self.connected = true;
    }

    /// Mirrors `- (void)disconnect;`.
    ///
    /// Forwards `disconnect` to `currentDataSource` when present and marks `connected` as `false`.
    pub fn disconnect(&mut self) {
        if let Some(data_source) = self.subclass.current_data_source_mut() {
            data_source.disconnect();
        }
        self.connected = false;
    }
}

impl<S> VlcLibraryAbstractSegmentViewControllerBase
    for VlcLibraryAbstractMediaLibrarySegmentViewController<S>
{
    fn library_window_id(&self) -> Option<&str> {
        self.library_window_id.as_deref()
    }

    fn toolbar_section_title(&self) -> Option<&str> {
        self.toolbar_section_title.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct RecordingDataSource {
        connect_calls: usize,
        disconnect_calls: usize,
        active: bool,
    }

    impl VlcLibraryDataSource for RecordingDataSource {
        fn connect(&mut self) {
            self.connect_calls += 1;
            self.active = true;
        }

        fn disconnect(&mut self) {
            self.disconnect_calls += 1;
            self.active = false;
        }
    }

    #[derive(Debug)]
    struct MockSegment {
        constraints: Vec<LayoutConstraint>,
        data_source: Option<RecordingDataSource>,
    }

    impl VlcLibraryMediaLibrarySegmentSubclass for MockSegment {
        fn placeholder_image_view_size_constraints(&self) -> &[LayoutConstraint] {
            &self.constraints
        }

        fn current_data_source(&self) -> Option<&dyn VlcLibraryDataSource> {
            self.data_source
                .as_ref()
                .map(|ds| ds as &dyn VlcLibraryDataSource)
        }

        fn current_data_source_mut(&mut self) -> Option<&mut dyn VlcLibraryDataSource> {
            self.data_source
                .as_mut()
                .map(|ds| ds as &mut dyn VlcLibraryDataSource)
        }
    }

    #[test]
    fn default_controller_starts_disconnected_without_data_source() {
        let mut controller = VlcLibraryAbstractMediaLibrarySegmentViewController::default();

        assert!(!controller.connected());
        assert!(controller.placeholder_image_view_size_constraints().is_empty());
        assert!(controller.current_data_source().is_none());
        assert_eq!(controller.library_window_id(), None);
        assert_eq!(controller.toolbar_section_title(), None);

        controller.connect();
        assert!(controller.connected());

        controller.disconnect();
        assert!(!controller.connected());
    }

    #[test]
    fn connect_and_disconnect_propagate_to_current_data_source() {
        let segment = MockSegment {
            constraints: vec![
                LayoutConstraint::width(180.0).with_identifier("placeholder.width"),
                LayoutConstraint::height(180.0).with_identifier("placeholder.height"),
            ],
            data_source: Some(RecordingDataSource::default()),
        };

        let mut controller =
            VlcLibraryAbstractMediaLibrarySegmentViewController::with_library_window(
                segment,
                "main-library-window",
            )
            .with_toolbar_section_title("Audio");

        assert!(!controller.connected());
        assert!(controller.current_data_source().is_some());
        assert_eq!(controller.library_window_id(), Some("main-library-window"));
        assert_eq!(controller.toolbar_section_title(), Some("Audio"));
        assert_eq!(controller.placeholder_image_view_size_constraints().len(), 2);

        controller.connect();
        assert!(controller.connected());
        let ds = controller.subclass().data_source.as_ref().unwrap();
        assert!(ds.active);
        assert_eq!(ds.connect_calls, 1);
        assert_eq!(ds.disconnect_calls, 0);

        controller.disconnect();
        assert!(!controller.connected());
        let ds = controller.subclass().data_source.as_ref().unwrap();
        assert!(!ds.active);
        assert_eq!(ds.connect_calls, 1);
        assert_eq!(ds.disconnect_calls, 1);
    }

    #[test]
    fn layout_constraint_builders_and_active_toggle_work() {
        let mut c = LayoutConstraint::width(240.0)
            .with_identifier("placeholder_w")
            .with_priority(750.0)
            .with_active(false);

        assert_eq!(c.attribute, LayoutAttribute::Width);
        assert_eq!(c.constant, 240.0);
        assert_eq!(c.multiplier, 1.0);
        assert_eq!(c.priority, 750.0);
        assert_eq!(c.identifier.as_deref(), Some("placeholder_w"));
        assert!(!c.active);

        c.set_active(true);
        assert!(c.active);
    }

    #[test]
    fn repeated_connect_disconnect_transitions_remain_deterministic() {
        let segment = MockSegment {
            constraints: Vec::new(),
            data_source: Some(RecordingDataSource::default()),
        };
        let mut controller = VlcLibraryAbstractMediaLibrarySegmentViewController::new(segment);

        controller.connect();
        controller.connect();
        assert!(controller.connected());
        assert_eq!(
            controller
                .subclass()
                .data_source
                .as_ref()
                .unwrap()
                .connect_calls,
            2
        );

        controller.disconnect();
        controller.disconnect();
        assert!(!controller.connected());
        let inner = controller.into_inner();
        let ds = inner.data_source.unwrap();
        assert!(!ds.active);
        assert_eq!(ds.connect_calls, 2);
        assert_eq!(ds.disconnect_calls, 2);
    }
}
