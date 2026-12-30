//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/os-integration/Spotify.h`.
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2014 VLC authors and VideoLAN
//! - Licensed under the GNU General Public License as published by the Free
//!   Software Foundation; either version 2 of the License, or (at your option)
//!   any later version (GPL-2.0-or-later).
//!
//! Defines the Apple ScriptingBridge interface constants and protocol contract
//! used by the macOS VLC OS-integration layer to inspect and control Spotify
//! playback state (pausing Spotify when VLC starts playback and resuming it
//! afterward when appropriate).

use std::fmt;

use crate::prelude::*;

/// macOS `OSType` / `FourCharCode` 32-bit big-endian character code.
pub type OsType = u32;

/// Convert a 4-byte ASCII `FourCharCode` literal (e.g. `*b"kPSS"`) into an [`OsType`].
pub const fn ostype_from_fourcc(bytes: [u8; 4]) -> OsType {
    u32::from_be_bytes(bytes)
}

/// Convert an [`OsType`] back into its 4-byte big-endian `FourCharCode` representation.
pub const fn ostype_to_fourcc(code: OsType) -> [u8; 4] {
    code.to_be_bytes()
}

/// Convert an [`OsType`] (big-endian FourCharCode) into a [`VlcFourcc`] (little-endian byte order).
pub const fn vlc_fourcc_from_ostype(code: OsType) -> VlcFourcc {
    VlcFourcc::from_bytes(code.to_be_bytes())
}

/// Spotify player state constant: stopped (`'kPSS'`).
#[allow(non_upper_case_globals)]
pub const kSpotifyPlayerStateStopped: OsType = ostype_from_fourcc(*b"kPSS");

/// Spotify player state constant: playing (`'kPSP'`).
#[allow(non_upper_case_globals)]
pub const kSpotifyPlayerStatePlaying: OsType = ostype_from_fourcc(*b"kPSP");

/// Spotify player state constant: paused (`'kPSp'`).
#[allow(non_upper_case_globals)]
pub const kSpotifyPlayerStatePaused: OsType = ostype_from_fourcc(*b"kPSp");

/// Typed representation of Spotify's `playerState` ScriptingBridge property.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SpotifyPlayerState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

impl SpotifyPlayerState {
    /// Return the upstream macOS `OSType` code corresponding to this state.
    pub const fn as_os_type(self) -> OsType {
        match self {
            Self::Stopped => kSpotifyPlayerStateStopped,
            Self::Playing => kSpotifyPlayerStatePlaying,
            Self::Paused => kSpotifyPlayerStatePaused,
        }
    }

    /// Parse a raw `OSType` value into a [`SpotifyPlayerState`].
    pub fn try_from_os_type(code: OsType) -> VlcResult<Self> {
        match code {
            kSpotifyPlayerStateStopped => Ok(Self::Stopped),
            kSpotifyPlayerStatePlaying => Ok(Self::Playing),
            kSpotifyPlayerStatePaused => Ok(Self::Paused),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown Spotify OSType playerState: 0x{code:08x}"
            ))),
        }
    }
}

impl From<SpotifyPlayerState> for OsType {
    fn from(state: SpotifyPlayerState) -> Self {
        state.as_os_type()
    }
}

impl TryFrom<OsType> for SpotifyPlayerState {
    type Error = VlcError;

    fn try_from(value: OsType) -> Result<Self, Self::Error> {
        Self::try_from_os_type(value)
    }
}

impl fmt::Display for SpotifyPlayerState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stopped => f.write_str("stopped"),
            Self::Playing => f.write_str("playing"),
            Self::Paused => f.write_str("paused"),
        }
    }
}

/// ScriptingBridge interface contract matching Objective-C `@interface SpotifyApplication : SBApplication`.
pub trait SpotifyApplication {
    /// Query whether Spotify is currently stopped, paused, or playing (`playerState`).
    fn player_state(&self) -> OsType;

    /// Start or resume playback (`- (void)play`).
    fn play(&mut self);

    /// Pause playback (`- (void)pause`).
    fn pause(&mut self);

    /// Decode `player_state()` into a typed [`SpotifyPlayerState`].
    fn parsed_player_state(&self) -> VlcResult<SpotifyPlayerState> {
        SpotifyPlayerState::try_from_os_type(self.player_state())
    }
}

/// Pure-Rust in-memory state model implementing [`SpotifyApplication`].
///
/// Useful for deterministic testing and headless integration where Apple
/// ScriptingBridge (`com.spotify.client`) is not attached.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct SpotifyApplicationState {
    state: SpotifyPlayerState,
}

impl SpotifyApplicationState {
    /// Create a new [`SpotifyApplicationState`] initialized to `Stopped`.
    pub const fn new() -> Self {
        Self {
            state: SpotifyPlayerState::Stopped,
        }
    }

    /// Create a new [`SpotifyApplicationState`] with an explicit initial state.
    pub const fn with_state(state: SpotifyPlayerState) -> Self {
        Self { state }
    }

    /// Return the current typed [`SpotifyPlayerState`].
    pub const fn state(&self) -> SpotifyPlayerState {
        self.state
    }
}

impl SpotifyApplication for SpotifyApplicationState {
    fn player_state(&self) -> OsType {
        self.state.as_os_type()
    }

    fn play(&mut self) {
        self.state = SpotifyPlayerState::Playing;
    }

    fn pause(&mut self) {
        if self.state == SpotifyPlayerState::Playing {
            self.state = SpotifyPlayerState::Paused;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ostype_constants_match_four_char_codes() {
        assert_eq!(kSpotifyPlayerStateStopped, 0x6B50_5353);
        assert_eq!(kSpotifyPlayerStatePlaying, 0x6B50_5350);
        assert_eq!(kSpotifyPlayerStatePaused, 0x6B50_5370);
        assert_eq!(ostype_to_fourcc(kSpotifyPlayerStateStopped), *b"kPSS");
        assert_eq!(ostype_to_fourcc(kSpotifyPlayerStatePlaying), *b"kPSP");
        assert_eq!(ostype_to_fourcc(kSpotifyPlayerStatePaused), *b"kPSp");
        assert_eq!(
            vlc_fourcc_from_ostype(kSpotifyPlayerStatePlaying).to_bytes(),
            *b"kPSP"
        );
    }

    #[test]
    fn player_state_roundtrip_and_invalid_code() {
        for state in [
            SpotifyPlayerState::Stopped,
            SpotifyPlayerState::Playing,
            SpotifyPlayerState::Paused,
        ] {
            let raw: OsType = state.into();
            assert_eq!(SpotifyPlayerState::try_from(raw), Ok(state));
        }

        let err = SpotifyPlayerState::try_from(0xDEAD_BEEF).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }

    #[test]
    fn spotify_application_play_pause_transitions() {
        let mut app = SpotifyApplicationState::new();
        assert_eq!(app.player_state(), kSpotifyPlayerStateStopped);
        assert_eq!(app.parsed_player_state(), Ok(SpotifyPlayerState::Stopped));

        // Pausing while stopped leaves state stopped.
        app.pause();
        assert_eq!(app.state(), SpotifyPlayerState::Stopped);

        app.play();
        assert_eq!(app.player_state(), kSpotifyPlayerStatePlaying);

        app.pause();
        assert_eq!(app.player_state(), kSpotifyPlayerStatePaused);

        app.play();
        assert_eq!(app.parsed_player_state(), Ok(SpotifyPlayerState::Playing));
    }
}
