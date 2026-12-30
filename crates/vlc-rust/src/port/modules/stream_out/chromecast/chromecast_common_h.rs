//! Pure-Rust port of `videolan/vlc` `modules/stream_out/chromecast/chromecast_common.h`.
//!
//! Copyright (C) 2015-2016 VideoLAN
//!
//! Authors: Adrien Maglo <magsoft@videolan.org>
//!          Jean-Baptiste Kempf <jb@videolan.org>
//!          Steve Lhomme <robux4@videolabs.io>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), matching upstream `videolan/vlc`.

use std::fmt;

use crate::prelude::*;

/// Shared VLC object variable name used to pass the `ChromecastCommon` bridge
/// between the Chromecast stream output module and the Chromecast demuxer.
pub const CC_SHARED_VAR_NAME: &str = "cc_sout";

/// Pacing failed with a fatal error (`CC_PACE_ERR`).
pub const CC_PACE_ERR: i32 = -2;

/// Pacing failed transiently and should be retried (`CC_PACE_ERR_RETRY`).
pub const CC_PACE_ERR_RETRY: i32 = -1;

/// Pacing succeeded (`CC_PACE_OK`).
pub const CC_PACE_OK: i32 = 0;

/// Pacing succeeded and the caller should wait (`CC_PACE_OK_WAIT`).
pub const CC_PACE_OK_WAIT: i32 = 1;

/// Pacing succeeded and playback has ended (`CC_PACE_OK_ENDED`).
pub const CC_PACE_OK_ENDED: i32 = 2;

/// Typed representation of the `CC_PACE_*` status codes returned by `pace`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum CcPaceStatus {
    /// Fatal pacing error (`CC_PACE_ERR = -2`).
    Err = CC_PACE_ERR,
    /// Transient pacing error; caller may retry (`CC_PACE_ERR_RETRY = -1`).
    ErrRetry = CC_PACE_ERR_RETRY,
    /// Pacing succeeded (`CC_PACE_OK = 0`).
    #[default]
    Ok = CC_PACE_OK,
    /// Pacing succeeded; caller should wait (`CC_PACE_OK_WAIT = 1`).
    OkWait = CC_PACE_OK_WAIT,
    /// Pacing succeeded; stream reached end (`CC_PACE_OK_ENDED = 2`).
    OkEnded = CC_PACE_OK_ENDED,
}

impl CcPaceStatus {
    /// Returns the raw integer status code matching upstream `CC_PACE_*`.
    pub const fn as_i32(self) -> i32 {
        self as i32
    }

    /// Converts a raw `CC_PACE_*` integer into `CcPaceStatus`.
    pub const fn from_i32(code: i32) -> Option<Self> {
        match code {
            CC_PACE_ERR => Some(Self::Err),
            CC_PACE_ERR_RETRY => Some(Self::ErrRetry),
            CC_PACE_OK => Some(Self::Ok),
            CC_PACE_OK_WAIT => Some(Self::OkWait),
            CC_PACE_OK_ENDED => Some(Self::OkEnded),
            _ => None,
        }
    }

    /// Returns `true` when the pacing result represents a non-error state (`>= 0`).
    pub const fn is_ok(self) -> bool {
        self.as_i32() >= 0
    }

    /// Returns `true` when the pacing result represents an error state (`< 0`).
    pub const fn is_err(self) -> bool {
        self.as_i32() < 0
    }
}

impl TryFrom<i32> for CcPaceStatus {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_i32(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown CcPaceStatus code: {value}")))
    }
}

impl From<CcPaceStatus> for i32 {
    fn from(status: CcPaceStatus) -> Self {
        status.as_i32()
    }
}

impl fmt::Display for CcPaceStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Err => f.write_str("CC_PACE_ERR"),
            Self::ErrRetry => f.write_str("CC_PACE_ERR_RETRY"),
            Self::Ok => f.write_str("CC_PACE_OK"),
            Self::OkWait => f.write_str("CC_PACE_OK_WAIT"),
            Self::OkEnded => f.write_str("CC_PACE_OK_ENDED"),
        }
    }
}

/// Input event forwarded from the Chromecast demuxer to the stream output
/// (`enum cc_input_event`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum CcInputEvent {
    /// End-of-stream notification (`CC_INPUT_EVENT_EOF`).
    Eof = 0,
    /// Retry notification (`CC_INPUT_EVENT_RETRY`).
    Retry = 1,
}

impl CcInputEvent {
    /// Converts a raw integer discriminant into `CcInputEvent`.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Eof),
            1 => Some(Self::Retry),
            _ => None,
        }
    }
}

impl TryFrom<i32> for CcInputEvent {
    type Error = VlcError;

    fn try_from(value: i32) -> VlcResult<Self> {
        Self::from_i32(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown CcInputEvent: {value}")))
    }
}

/// Argument payload accompanying a `CcInputEvent` (`union cc_input_arg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct CcInputArg {
    /// Whether end-of-file has been reached (`cc_input_arg::eof`).
    pub eof: bool,
}

impl CcInputArg {
    /// Creates a `CcInputArg` with the specified `eof` flag.
    pub const fn with_eof(eof: bool) -> Self {
        Self { eof }
    }
}

/// Safe callback type corresponding to `on_input_event_itf`.
pub type OnInputEventItf = Box<dyn FnMut(CcInputEvent, CcInputArg) + Send>;

/// Safe callback type corresponding to `on_paused_changed_itf`.
pub type OnPausedChangedItf = Box<dyn FnMut(bool) + Send>;

/// Common interface shared between the Chromecast stream output (`sout`) and
/// Chromecast demux module (`chromecast_common`).
pub trait ChromecastCommon {
    /// Enables or disables demuxing and optionally registers a callback invoked
    /// when pause state changes (`pf_set_demux_enabled`).
    fn set_demux_enabled(&mut self, enabled: bool, on_paused_changed: Option<OnPausedChangedItf>);

    /// Returns the current Chromecast playback time (`pf_get_time`).
    fn get_time(&self) -> VlcTick;

    /// Performs a pacing step and returns its status (`pf_pace`).
    fn pace(&mut self) -> CcPaceStatus;

    /// Sends an input event and its argument payload (`pf_send_input_event`).
    fn send_input_event(&mut self, event: CcInputEvent, arg: CcInputArg);

    /// Updates the paused state (`pf_set_pause_state`).
    fn set_pause_state(&mut self, paused: bool);

    /// Updates stream metadata (`pf_set_meta`).
    fn set_meta(&mut self, meta: &VlcMeta);

    /// Sets the total input duration (`pf_set_input_length`).
    fn set_input_length(&mut self, length: VlcTick);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct MockChromecastCommon {
        demux_enabled: bool,
        paused: bool,
        current_time: VlcTick,
        input_length: VlcTick,
        pace_result: CcPaceStatus,
        last_event: Option<(CcInputEvent, CcInputArg)>,
        meta: Option<VlcMeta>,
        on_paused_changed: Option<OnPausedChangedItf>,
    }

    impl Default for MockChromecastCommon {
        fn default() -> Self {
            Self {
                demux_enabled: false,
                paused: false,
                current_time: VLC_TICK_INVALID,
                input_length: VLC_TICK_INVALID,
                pace_result: CcPaceStatus::Ok,
                last_event: None,
                meta: None,
                on_paused_changed: None,
            }
        }
    }

    impl ChromecastCommon for MockChromecastCommon {
        fn set_demux_enabled(
            &mut self,
            enabled: bool,
            on_paused_changed: Option<OnPausedChangedItf>,
        ) {
            self.demux_enabled = enabled;
            self.on_paused_changed = on_paused_changed;
        }

        fn get_time(&self) -> VlcTick {
            self.current_time
        }

        fn pace(&mut self) -> CcPaceStatus {
            self.pace_result
        }

        fn send_input_event(&mut self, event: CcInputEvent, arg: CcInputArg) {
            self.last_event = Some((event, arg));
        }

        fn set_pause_state(&mut self, paused: bool) {
            self.paused = paused;
            if let Some(cb) = self.on_paused_changed.as_mut() {
                cb(paused);
            }
        }

        fn set_meta(&mut self, meta: &VlcMeta) {
            self.meta = Some(meta.clone());
        }

        fn set_input_length(&mut self, length: VlcTick) {
            self.input_length = length;
        }
    }

    #[test]
    fn test_constants_and_pace_status_roundtrip() {
        assert_eq!(CC_SHARED_VAR_NAME, "cc_sout");
        assert_eq!(CC_PACE_ERR, -2);
        assert_eq!(CC_PACE_ERR_RETRY, -1);
        assert_eq!(CC_PACE_OK, 0);
        assert_eq!(CC_PACE_OK_WAIT, 1);
        assert_eq!(CC_PACE_OK_ENDED, 2);

        let all = [
            (CC_PACE_ERR, CcPaceStatus::Err, false),
            (CC_PACE_ERR_RETRY, CcPaceStatus::ErrRetry, false),
            (CC_PACE_OK, CcPaceStatus::Ok, true),
            (CC_PACE_OK_WAIT, CcPaceStatus::OkWait, true),
            (CC_PACE_OK_ENDED, CcPaceStatus::OkEnded, true),
        ];

        for (raw, expected, is_ok) in all {
            let parsed = CcPaceStatus::try_from(raw).expect("valid pace status");
            assert_eq!(parsed, expected);
            assert_eq!(i32::from(parsed), raw);
            assert_eq!(parsed.is_ok(), is_ok);
            assert_eq!(parsed.is_err(), !is_ok);
        }

        assert!(matches!(CcPaceStatus::try_from(99), Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn test_input_event_and_arg() {
        assert_eq!(CcInputEvent::try_from(0), Ok(CcInputEvent::Eof));
        assert_eq!(CcInputEvent::try_from(1), Ok(CcInputEvent::Retry));
        assert!(matches!(CcInputEvent::try_from(42), Err(VlcError::InvalidArg(_))));

        assert_eq!(CcInputArg::default(), CcInputArg { eof: false });
        assert_eq!(CcInputArg::with_eof(true), CcInputArg { eof: true });
    }

    #[test]
    fn test_chromecast_common_trait_lifecycle() {
        let observed_pauses = Arc::new(Mutex::new(Vec::new()));
        let observed_pauses_cb = Arc::clone(&observed_pauses);

        let mut common = MockChromecastCommon {
            current_time: vlc_tick_from_sec(12),
            pace_result: CcPaceStatus::OkWait,
            ..Default::default()
        };

        common.set_demux_enabled(
            true,
            Some(Box::new(move |paused| {
                observed_pauses_cb.lock().expect("lock").push(paused);
            })),
        );
        assert!(common.demux_enabled);
        assert_eq!(common.get_time(), vlc_tick_from_sec(12));
        assert_eq!(common.pace(), CcPaceStatus::OkWait);

        common.set_pause_state(true);
        common.set_pause_state(false);
        assert_eq!(*observed_pauses.lock().expect("lock"), vec![true, false]);

        let mut meta = VlcMeta::new();
        meta.set("title", "Sample Stream");
        common.set_meta(&meta);
        assert_eq!(
            common.meta.as_ref().and_then(|m| m.get("title")),
            Some("Sample Stream")
        );

        common.set_input_length(vlc_tick_from_sec(90));
        assert_eq!(common.input_length, vlc_tick_from_sec(90));

        common.send_input_event(CcInputEvent::Eof, CcInputArg::with_eof(true));
        assert_eq!(
            common.last_event,
            Some((CcInputEvent::Eof, CcInputArg::with_eof(true)))
        );
    }

    #[test]
    fn test_on_input_event_callback() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let events_cb = Arc::clone(&events);

        let mut cb: OnInputEventItf = Box::new(move |ev, arg| {
            events_cb.lock().expect("lock").push((ev, arg.eof));
        });

        cb(CcInputEvent::Retry, CcInputArg::default());
        cb(CcInputEvent::Eof, CcInputArg::with_eof(true));

        assert_eq!(
            *events.lock().expect("lock"),
            vec![(CcInputEvent::Retry, false), (CcInputEvent::Eof, true)]
        );
    }
}
