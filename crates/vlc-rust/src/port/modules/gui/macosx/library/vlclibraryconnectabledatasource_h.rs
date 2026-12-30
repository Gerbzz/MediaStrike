//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCLibraryConnectableDataSource.h`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/library/VLCLibraryConnectableDataSource.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Serhii Bykov <esphynox@gmail.com>
//! - License: GPL-2.0-or-later (and crate-level LGPL-2.1-or-later)
//!
//! In upstream macOS UI code, `VLCLibraryConnectableDataSource` refines the
//! base `VLCLibraryDataSource` protocol by requiring `-connect` and
//! `-disconnect` lifecycle methods.

use crate::prelude::*;

/// Base library data source marker trait corresponding to Objective-C
/// `@protocol VLCLibraryDataSource <NSObject>`.
pub trait VlcLibraryDataSource {}

/// Required connectable library data source contract corresponding to
/// `@protocol VLCLibraryConnectableDataSource <VLCLibraryDataSource>`.
///
/// Implementors manage attaching and detaching listeners, observers, or
/// library model subscriptions when the owning view becomes active or inactive.
pub trait VlcLibraryConnectableDataSource: VlcLibraryDataSource {
    /// Connects the data source to its underlying library notifications or model.
    fn connect(&mut self);

    /// Disconnects the data source from its underlying library notifications or model.
    fn disconnect(&mut self);
}

/// Connection lifecycle state of a [`VlcLibraryConnectableDataSource`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ConnectionState {
    #[default]
    Disconnected,
    Connected,
}

/// Pure-Rust state tracker implementing [`VlcLibraryConnectableDataSource`].
///
/// Tracks connection status, invocation counts for `connect` / `disconnect`,
/// and an optional [`VlcTick`] timestamp of the most recent transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectableDataSourceState {
    state: ConnectionState,
    connect_calls: u64,
    disconnect_calls: u64,
    last_changed_tick: VlcTick,
}

impl Default for ConnectableDataSourceState {
    fn default() -> Self {
        Self::new()
    }
}

impl ConnectableDataSourceState {
    /// Creates a new disconnected state tracker.
    pub const fn new() -> Self {
        Self {
            state: ConnectionState::Disconnected,
            connect_calls: 0,
            disconnect_calls: 0,
            last_changed_tick: VLC_TICK_INVALID,
        }
    }

    /// Returns the current [`ConnectionState`].
    pub const fn state(&self) -> ConnectionState {
        self.state
    }

    /// Returns `true` when the data source is currently connected.
    pub const fn is_connected(&self) -> bool {
        matches!(self.state, ConnectionState::Connected)
    }

    /// Returns the total number of `connect` calls observed.
    pub const fn connect_calls(&self) -> u64 {
        self.connect_calls
    }

    /// Returns the total number of `disconnect` calls observed.
    pub const fn disconnect_calls(&self) -> u64 {
        self.disconnect_calls
    }

    /// Returns the recorded [`VlcTick`] of the latest transition, or [`VLC_TICK_INVALID`].
    pub const fn last_changed_tick(&self) -> VlcTick {
        self.last_changed_tick
    }

    /// Records the [`VlcTick`] timestamp for the latest lifecycle change.
    pub fn set_last_changed_tick(&mut self, tick: VlcTick) {
        self.last_changed_tick = tick;
    }

    /// Connects only if currently disconnected; returns an error if already connected.
    pub fn try_connect(&mut self) -> VlcResult<()> {
        if self.is_connected() {
            return Err(VlcError::Generic(
                "library data source is already connected".to_string(),
            ));
        }
        self.connect();
        Ok(())
    }

    /// Disconnects only if currently connected; returns an error if already disconnected.
    pub fn try_disconnect(&mut self) -> VlcResult<()> {
        if !self.is_connected() {
            return Err(VlcError::Generic(
                "library data source is already disconnected".to_string(),
            ));
        }
        self.disconnect();
        Ok(())
    }
}

impl VlcLibraryDataSource for ConnectableDataSourceState {}

impl VlcLibraryConnectableDataSource for ConnectableDataSourceState {
    fn connect(&mut self) {
        self.state = ConnectionState::Connected;
        self.connect_calls = self.connect_calls.saturating_add(1);
    }

    fn disconnect(&mut self) {
        self.state = ConnectionState::Disconnected;
        self.disconnect_calls = self.disconnect_calls.saturating_add(1);
    }
}

/// RAII scope guard that calls [`VlcLibraryConnectableDataSource::connect`] on
/// construction and [`VlcLibraryConnectableDataSource::disconnect`] on drop.
pub struct ScopedDataSourceConnection<'a, T: VlcLibraryConnectableDataSource + ?Sized> {
    source: &'a mut T,
}

impl<'a, T: VlcLibraryConnectableDataSource + ?Sized> ScopedDataSourceConnection<'a, T> {
    /// Connects `source` immediately and returns a guard that disconnects it on drop.
    pub fn new(source: &'a mut T) -> Self {
        source.connect();
        Self { source }
    }

    /// Returns a shared reference to the wrapped data source.
    pub fn get(&self) -> &T {
        self.source
    }

    /// Returns an exclusive reference to the wrapped data source.
    pub fn get_mut(&mut self) -> &mut T {
        self.source
    }
}

impl<T: VlcLibraryConnectableDataSource + ?Sized> Drop for ScopedDataSourceConnection<'_, T> {
    fn drop(&mut self) {
        self.source.disconnect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connect_and_disconnect_lifecycle() {
        let mut ds = ConnectableDataSourceState::new();
        assert_eq!(ds.state(), ConnectionState::Disconnected);
        assert!(!ds.is_connected());
        assert_eq!(ds.last_changed_tick(), VLC_TICK_INVALID);

        ds.connect();
        ds.set_last_changed_tick(vlc_tick_from_ms(125));
        assert_eq!(ds.state(), ConnectionState::Connected);
        assert!(ds.is_connected());
        assert_eq!(ds.connect_calls(), 1);
        assert_eq!(ds.disconnect_calls(), 0);
        assert_eq!(ds.last_changed_tick(), 125_000);

        ds.disconnect();
        assert_eq!(ds.state(), ConnectionState::Disconnected);
        assert!(!ds.is_connected());
        assert_eq!(ds.connect_calls(), 1);
        assert_eq!(ds.disconnect_calls(), 1);
    }

    #[test]
    fn checked_transitions_reject_duplicate_states() {
        let mut ds = ConnectableDataSourceState::default();
        assert!(ds.try_disconnect().is_err());
        assert!(ds.try_connect().is_ok());
        assert!(ds.try_connect().is_err());
        assert!(ds.try_disconnect().is_ok());
        assert!(!ds.is_connected());
    }

    #[test]
    fn scoped_guard_connects_and_disconnects_via_trait_object() {
        let mut ds = ConnectableDataSourceState::new();
        {
            let trait_obj: &mut dyn VlcLibraryConnectableDataSource = &mut ds;
            let guard = ScopedDataSourceConnection::new(trait_obj);
            let _ = guard.get();
        }
        assert!(!ds.is_connected());
        assert_eq!(ds.connect_calls(), 1);
        assert_eq!(ds.disconnect_calls(), 1);
    }
}
