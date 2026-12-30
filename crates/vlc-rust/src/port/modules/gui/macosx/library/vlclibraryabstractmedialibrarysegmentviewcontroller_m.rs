//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/VLCLibraryAbstractMediaLibrarySegmentViewController.m`
//! (and its companion interface `VLCLibraryAbstractMediaLibrarySegmentViewController.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2025 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later;
//!   compatible with VideoLAN LGPL-2.1-or-later / GPL-2.0-or-later tree).
//!
//! This controller tracks logical connection state (`connected`) between a
//! media-library segment view controller and its optional
//! `VLCLibraryDataSource` so data sources can be temporarily disconnected
//! during long loads and selectively reconnected afterward.

#![allow(unused_imports)]

use std::fmt;

use crate::prelude::*;

/// Pure-Rust representation of an Auto Layout size constraint descriptor
/// corresponding to `NSLayoutConstraint` entries exposed via
/// `placeholderImageViewSizeConstraints`.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraintDescriptor {
    pub identifier: String,
    pub constant: f64,
    pub active: bool,
}

impl LayoutConstraintDescriptor {
    /// Creates a new layout constraint descriptor.
    pub fn new(identifier: impl Into<String>, constant: f64, active: bool) -> Self {
        Self {
            identifier: identifier.into(),
            constant,
            active,
        }
    }
}

/// Pure-Rust equivalent of Objective-C `@protocol VLCLibraryDataSource`.
///
/// Both `connect` and `disconnect` are `@optional` in upstream Cocoa code;
/// `responds_to_connect` and `responds_to_disconnect` model Objective-C's
/// `respondsToSelector:` checks faithfully.
pub trait VlcLibraryDataSource {
    /// Mirrors `[dataSource respondsToSelector:@selector(connect)]`.
    fn responds_to_connect(&self) -> bool {
        true
    }

    /// Mirrors `[dataSource respondsToSelector:@selector(disconnect)]`.
    fn responds_to_disconnect(&self) -> bool {
        true
    }

    /// Connects the data source to library model notifications (`- (void)connect`).
    fn connect(&mut self) {}

    /// Disconnects the data source from library model notifications (`- (void)disconnect`).
    fn disconnect(&mut self) {}
}

pub use VlcLibraryDataSource as VLCLibraryDataSource;

impl<T: VlcLibraryDataSource + ?Sized> VlcLibraryDataSource for Box<T> {
    fn responds_to_connect(&self) -> bool {
        (**self).responds_to_connect()
    }

    fn responds_to_disconnect(&self) -> bool {
        (**self).responds_to_disconnect()
    }

    fn connect(&mut self) {
        (**self).connect();
    }

    fn disconnect(&mut self) {
        (**self).disconnect();
    }
}

/// Subclass contract for `VLCLibraryAbstractMediaLibrarySegmentViewController`
/// implementations that override `currentDataSource` and
/// `placeholderImageViewSizeConstraints`.
pub trait MediaLibrarySegmentViewController {
    /// Returns whether this segment view controller is logically connected to
    /// library model notifications.
    fn connected(&self) -> bool;

    /// Updates the stored logical connection state.
    fn set_connected(&mut self, connected: bool);

    /// Returns the active data source if the subclass provides one (`None` by default).
    fn current_data_source(&self) -> Option<&dyn VlcLibraryDataSource> {
        None
    }

    /// Returns a mutable reference to the active data source if present (`None` by default).
    fn current_data_source_mut(&mut self) -> Option<&mut dyn VlcLibraryDataSource> {
        None
    }

    /// Returns placeholder image view size constraints implemented by subclasses.
    fn placeholder_image_view_size_constraints(&self) -> &[LayoutConstraintDescriptor] {
        &[]
    }

    /// Connects `current_data_source` if present and responding to `connect`,
    /// then marks `connected = true`.
    fn connect(&mut self) {
        if let Some(data_source) = self.current_data_source_mut() {
            if data_source.responds_to_connect() {
                data_source.connect();
            }
        }
        self.set_connected(true);
    }

    /// Disconnects `current_data_source` if present and responding to `disconnect`,
    /// then marks `connected = false`.
    fn disconnect(&mut self) {
        if let Some(data_source) = self.current_data_source_mut() {
            if data_source.responds_to_disconnect() {
                data_source.disconnect();
            }
        }
        self.set_connected(false);
    }
}

/// Abstract base controller for media-library-backed segment views in the macOS UI.
///
/// Upstream note on `connected`:
/// This property does not necessarily reflect the connection state of the data
/// sources themselves. Data sources may be disconnected via view controllers
/// during long loads while keeping the connection state on the view controller
/// so data sources can be reconnected once long loads complete (or left
/// disconnected if the view controller was originally disconnected).
pub struct VlcLibraryAbstractMediaLibrarySegmentViewController {
    connected: bool,
    data_source: Option<Box<dyn VlcLibraryDataSource>>,
    placeholder_image_view_size_constraints: Vec<LayoutConstraintDescriptor>,
}

pub type VLCLibraryAbstractMediaLibrarySegmentViewController =
    VlcLibraryAbstractMediaLibrarySegmentViewController;

impl Default for VlcLibraryAbstractMediaLibrarySegmentViewController {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for VlcLibraryAbstractMediaLibrarySegmentViewController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcLibraryAbstractMediaLibrarySegmentViewController")
            .field("connected", &self.connected)
            .field("has_data_source", &self.data_source.is_some())
            .field(
                "placeholder_image_view_size_constraints",
                &self.placeholder_image_view_size_constraints,
            )
            .finish()
    }
}

impl VlcLibraryAbstractMediaLibrarySegmentViewController {
    /// Creates a new disconnected controller with `currentDataSource == nil` (`None`).
    pub fn new() -> Self {
        Self {
            connected: false,
            data_source: None,
            placeholder_image_view_size_constraints: Vec::new(),
        }
    }

    /// Creates a controller bound to a concrete data source implementation.
    pub fn with_data_source(data_source: Box<dyn VlcLibraryDataSource>) -> Self {
        Self {
            connected: false,
            data_source: Some(data_source),
            placeholder_image_view_size_constraints: Vec::new(),
        }
    }

    /// Sets or clears the current data source.
    pub fn set_data_source(&mut self, data_source: Option<Box<dyn VlcLibraryDataSource>>) {
        self.data_source = data_source;
    }

    /// Sets placeholder image view size constraints.
    pub fn set_placeholder_image_view_size_constraints(
        &mut self,
        constraints: Vec<LayoutConstraintDescriptor>,
    ) {
        self.placeholder_image_view_size_constraints = constraints;
    }

    /// Returns whether the view controller is marked connected.
    pub fn connected(&self) -> bool {
        self.connected
    }

    /// Returns the current data source (`None` in the base implementation).
    pub fn current_data_source(&self) -> Option<&dyn VlcLibraryDataSource> {
        self.data_source.as_deref()
    }

    /// Returns a mutable reference to the current data source (`None` in the base implementation).
    pub fn current_data_source_mut(&mut self) -> Option<&mut dyn VlcLibraryDataSource> {
        self.data_source
            .as_mut()
            .map(|ds| ds as &mut dyn VlcLibraryDataSource)
    }

    /// Returns the placeholder image view size constraints.
    pub fn placeholder_image_view_size_constraints(&self) -> &[LayoutConstraintDescriptor] {
        &self.placeholder_image_view_size_constraints
    }

    /// Mirrors `- (void)connect` from upstream
    /// `VLCLibraryAbstractMediaLibrarySegmentViewController.m`.
    pub fn connect(&mut self) {
        <Self as MediaLibrarySegmentViewController>::connect(self);
    }

    /// Mirrors `- (void)disconnect` from upstream
    /// `VLCLibraryAbstractMediaLibrarySegmentViewController.m`.
    pub fn disconnect(&mut self) {
        <Self as MediaLibrarySegmentViewController>::disconnect(self);
    }
}

impl MediaLibrarySegmentViewController for VlcLibraryAbstractMediaLibrarySegmentViewController {
    fn connected(&self) -> bool {
        self.connected
    }

    fn set_connected(&mut self, connected: bool) {
        self.connected = connected;
    }

    fn current_data_source(&self) -> Option<&dyn VlcLibraryDataSource> {
        self.data_source.as_deref()
    }

    fn current_data_source_mut(&mut self) -> Option<&mut dyn VlcLibraryDataSource> {
        self.data_source
            .as_mut()
            .map(|ds| ds as &mut dyn VlcLibraryDataSource)
    }

    fn placeholder_image_view_size_constraints(&self) -> &[LayoutConstraintDescriptor] {
        &self.placeholder_image_view_size_constraints
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    #[derive(Debug, Default, PartialEq, Eq)]
    struct CallCounts {
        connects: usize,
        disconnects: usize,
    }

    struct MockDataSource {
        counts: Rc<RefCell<CallCounts>>,
        can_connect: bool,
        can_disconnect: bool,
    }

    impl MockDataSource {
        fn new(
            counts: Rc<RefCell<CallCounts>>,
            can_connect: bool,
            can_disconnect: bool,
        ) -> Self {
            Self {
                counts,
                can_connect,
                can_disconnect,
            }
        }
    }

    impl VlcLibraryDataSource for MockDataSource {
        fn responds_to_connect(&self) -> bool {
            self.can_connect
        }

        fn responds_to_disconnect(&self) -> bool {
            self.can_disconnect
        }

        fn connect(&mut self) {
            self.counts.borrow_mut().connects += 1;
        }

        fn disconnect(&mut self) {
            self.counts.borrow_mut().disconnects += 1;
        }
    }

    #[test]
    fn base_controller_updates_connected_when_data_source_is_none() {
        let mut controller = VLCLibraryAbstractMediaLibrarySegmentViewController::default();
        assert!(!controller.connected());
        assert!(controller.current_data_source().is_none());
        assert!(controller.placeholder_image_view_size_constraints().is_empty());

        controller.connect();
        assert!(controller.connected());

        controller.disconnect();
        assert!(!controller.connected());
    }

    #[test]
    fn connect_and_disconnect_delegate_to_responding_data_source() {
        let counts = Rc::new(RefCell::new(CallCounts::default()));
        let ds = MockDataSource::new(Rc::clone(&counts), true, true);
        let mut controller =
            VlcLibraryAbstractMediaLibrarySegmentViewController::with_data_source(Box::new(ds));

        assert!(controller.current_data_source().is_some());
        assert!(!controller.connected());

        controller.connect();
        assert!(controller.connected());
        assert_eq!(
            *counts.borrow(),
            CallCounts {
                connects: 1,
                disconnects: 0
            }
        );

        controller.disconnect();
        assert!(!controller.connected());
        assert_eq!(
            *counts.borrow(),
            CallCounts {
                connects: 1,
                disconnects: 1
            }
        );
    }

    #[test]
    fn optional_selector_checks_skip_unsupported_methods() {
        let counts = Rc::new(RefCell::new(CallCounts::default()));
        let ds = MockDataSource::new(Rc::clone(&counts), false, false);
        let mut controller =
            VlcLibraryAbstractMediaLibrarySegmentViewController::with_data_source(Box::new(ds));

        controller.connect();
        assert!(controller.connected());
        controller.disconnect();
        assert!(!controller.connected());
        assert_eq!(
            *counts.borrow(),
            CallCounts {
                connects: 0,
                disconnects: 0
            }
        );
    }

    #[test]
    fn constraints_and_debug_format_reflect_configuration() {
        let mut controller = VlcLibraryAbstractMediaLibrarySegmentViewController::new();
        controller.set_placeholder_image_view_size_constraints(vec![
            LayoutConstraintDescriptor::new("placeholder.width", 128.0, true),
            LayoutConstraintDescriptor::new("placeholder.height", 128.0, true),
        ]);

        assert_eq!(controller.placeholder_image_view_size_constraints().len(), 2);
        assert_eq!(
            controller.placeholder_image_view_size_constraints()[0].identifier,
            "placeholder.width"
        );
        let rendered = format!("{controller:?}");
        assert!(rendered.contains("connected: false"));
        assert!(rendered.contains("has_data_source: false"));
    }

    #[test]
    fn current_data_source_mut_allows_direct_mutation_without_changing_connected_state() {
        fn trigger_disconnect(ds: &mut dyn VlcLibraryDataSource) {
            if ds.responds_to_disconnect() {
                ds.disconnect();
            }
        }

        let counts = Rc::new(RefCell::new(CallCounts::default()));
        let mut controller = VlcLibraryAbstractMediaLibrarySegmentViewController::new();
        assert!(controller.current_data_source_mut().is_none());

        controller.set_data_source(Some(Box::new(MockDataSource::new(
            Rc::clone(&counts),
            true,
            true,
        ))));
        controller.connect();
        assert!(controller.connected());

        if let Some(ds) = controller.current_data_source_mut() {
            trigger_disconnect(ds);
        }

        // Mirrors upstream semantics: disconnecting the data source directly
        // does not alter the controller's logical `connected` flag.
        assert!(controller.connected());
        assert_eq!(
            *counts.borrow(),
            CallCounts {
                connects: 1,
                disconnects: 1
            }
        );

        controller.set_data_source(None);
        assert!(controller.current_data_source().is_none());
        assert!(controller.current_data_source_mut().is_none());
    }
}
