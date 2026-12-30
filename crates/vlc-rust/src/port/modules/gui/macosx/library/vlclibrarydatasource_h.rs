//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryDataSource.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/library/VLCLibraryDataSource.h` (~21 LOC)
//! - Created by Claudio Cambra on 9/9/24.
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later (upstream macOS interface module)
//!
//! This module provides the pure-Rust trait and lifecycle helper types mirroring
//! the Objective-C `@protocol VLCLibraryDataSource <NSObject>`, which defines
//! optional `connect` and `disconnect` hooks for macOS media library data sources.

use crate::prelude::*;

/// Pure-Rust port of `@protocol VLCLibraryDataSource <NSObject>`.
///
/// In Objective-C, both `- (void)connect;` and `- (void)disconnect;` are marked
/// `@optional`. In Rust, both methods provide default no-op implementations so
/// conforming data sources may override either or both lifecycle hooks as needed.
pub trait VlcLibraryDataSource {
    /// Connects the data source to its backing media library model or notification center
    /// (`- (void)connect`).
    fn connect(&mut self) {}

    /// Disconnects the data source from its backing media library model or notification center
    /// (`- (void)disconnect`).
    fn disconnect(&mut self) {}
}

/// Connection lifecycle state for a [`VlcLibraryDataSource`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DataSourceConnectionState {
    /// The data source is not currently connected to a backing model/observer.
    #[default]
    Disconnected,
    /// The data source is actively connected to a backing model/observer.
    Connected,
}

impl DataSourceConnectionState {
    /// Returns `true` when the state is [`DataSourceConnectionState::Connected`].
    pub const fn is_connected(self) -> bool {
        matches!(self, Self::Connected)
    }
}

/// Stateful lifecycle controller around a [`VlcLibraryDataSource`] implementor.
///
/// Tracks whether the wrapped data source is currently connected or disconnected,
/// preventing duplicate `connect()` or `disconnect()` invocations when driving
/// idempotent or strict lifecycle transitions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryDataSourceController<T> {
    source: T,
    state: DataSourceConnectionState,
}

impl<T> LibraryDataSourceController<T> {
    /// Wraps `source` in the [`DataSourceConnectionState::Disconnected`] state.
    pub const fn new(source: T) -> Self {
        Self {
            source,
            state: DataSourceConnectionState::Disconnected,
        }
    }

    /// Returns the current [`DataSourceConnectionState`].
    pub const fn state(&self) -> DataSourceConnectionState {
        self.state
    }

    /// Returns `true` if the underlying data source is currently connected.
    pub const fn is_connected(&self) -> bool {
        self.state.is_connected()
    }

    /// Returns a shared reference to the underlying data source.
    pub const fn inner(&self) -> &T {
        &self.source
    }

    /// Returns a mutable reference to the underlying data source.
    pub fn inner_mut(&mut self) -> &mut T {
        &mut self.source
    }

    /// Consumes the controller and returns the wrapped data source.
    pub fn into_inner(self) -> T {
        self.source
    }
}

impl<T: VlcLibraryDataSource> LibraryDataSourceController<T> {

    /// Connects the data source if it is currently disconnected.
    ///
    /// Returns `true` if a transition occurred, or `false` if already connected.
    pub fn connect(&mut self) -> bool {
        if self.state.is_connected() {
            return false;
        }
        self.source.connect();
        self.state = DataSourceConnectionState::Connected;
        true
    }

    /// Disconnects the data source if it is currently connected.
    ///
    /// Returns `true` if a transition occurred, or `false` if already disconnected.
    pub fn disconnect(&mut self) -> bool {
        if !self.state.is_connected() {
            return false;
        }
        self.source.disconnect();
        self.state = DataSourceConnectionState::Disconnected;
        true
    }

    /// Strictly connects the data source, returning [`VlcError::Generic`] if already connected.
    pub fn try_connect(&mut self) -> VlcResult<()> {
        if !self.connect() {
            return Err(VlcError::Generic(
                "VLCLibraryDataSource is already connected".to_owned(),
            ));
        }
        Ok(())
    }

    /// Strictly disconnects the data source, returning [`VlcError::Generic`] if already disconnected.
    pub fn try_disconnect(&mut self) -> VlcResult<()> {
        if !self.disconnect() {
            return Err(VlcError::Generic(
                "VLCLibraryDataSource is already disconnected".to_owned(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct OptionalNoopDataSource;

    impl VlcLibraryDataSource for OptionalNoopDataSource {}

    #[derive(Debug, Default)]
    struct TrackingDataSource {
        connect_calls: usize,
        disconnect_calls: usize,
        active: bool,
    }

    impl VlcLibraryDataSource for TrackingDataSource {
        fn connect(&mut self) {
            self.connect_calls += 1;
            self.active = true;
        }

        fn disconnect(&mut self) {
            self.disconnect_calls += 1;
            self.active = false;
        }
    }

    #[test]
    fn optional_methods_have_safe_default_noops() {
        let mut noop = OptionalNoopDataSource;
        noop.connect();
        noop.disconnect();

        let mut controller = LibraryDataSourceController::new(noop);
        assert_eq!(controller.state(), DataSourceConnectionState::Disconnected);
        assert!(!controller.is_connected());
        assert!(controller.connect());
        assert_eq!(controller.state(), DataSourceConnectionState::Connected);
        assert!(controller.is_connected());
        assert!(controller.disconnect());
        assert_eq!(controller.state(), DataSourceConnectionState::Disconnected);
    }

    #[test]
    fn controller_enforces_idempotent_connect_and_disconnect() {
        let mut controller = LibraryDataSourceController::new(TrackingDataSource::default());

        assert!(controller.connect());
        assert!(!controller.connect());
        assert_eq!(controller.inner().connect_calls, 1);
        assert!(controller.inner().active);

        assert!(controller.disconnect());
        assert!(!controller.disconnect());
        assert_eq!(controller.inner().disconnect_calls, 1);
        assert!(!controller.inner().active);

        let recovered = controller.into_inner();
        assert_eq!(recovered.connect_calls, 1);
        assert_eq!(recovered.disconnect_calls, 1);
    }

    #[test]
    fn strict_try_transitions_report_invalid_repeats() {
        let mut controller = LibraryDataSourceController::new(TrackingDataSource::default());

        let early_disconnect = controller.try_disconnect();
        assert!(matches!(early_disconnect, Err(VlcError::Generic(_))));

        controller.try_connect().expect("initial connect must succeed");
        let duplicate_connect = controller.try_connect();
        assert!(matches!(duplicate_connect, Err(VlcError::Generic(_))));

        controller.inner_mut().connect_calls += 10;
        assert_eq!(controller.inner().connect_calls, 11);

        controller.try_disconnect().expect("disconnect after connect must succeed");
        assert_eq!(controller.inner().disconnect_calls, 1);
    }
}
