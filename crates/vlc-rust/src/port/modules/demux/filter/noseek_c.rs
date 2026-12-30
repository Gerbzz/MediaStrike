//! Pure-Rust port of `videolan/vlc` `modules/demux/filter/noseek.c`.
//!
//! Upstream source: `modules/demux/filter/noseek.c`
//! Copyright (C) 2017 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (`LGPL-2.1-or-later`).
//!
//! Seek prevention demux filter: wraps an upstream demuxer, disables seeking
//! (`DEMUX_CAN_SEEK` reports `false`, `DEMUX_SET_POSITION` / `DEMUX_SET_TIME` /
//! `DEMUX_GET_TITLE_INFO` return `VLC_EGENERIC`), and strips title/seekpoint
//! update flags from `DEMUX_TEST_AND_CLEAR_FLAGS`.

use crate::prelude::*;

/// Upstream VLC module name.
pub const MODULE_NAME: &str = "noseek";
/// Upstream VLC module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Seek prevention demux filter";
/// Upstream VLC module capability (`set_capability`).
pub const MODULE_CAPABILITY: &str = "demux_filter";
/// Upstream VLC module capability priority score (`0`).
pub const MODULE_SCORE: i32 = 0;
/// Upstream VLC subcategory (`SUBCAT_INPUT_STREAM_FILTER`).
pub const SUBCAT_INPUT_STREAM_FILTER: i32 = 407;

/// `VLC_DEMUXER_EOF` return code value.
pub const VLC_DEMUXER_EOF: i32 = 0;
/// `VLC_DEMUXER_EGENERIC` return code value.
pub const VLC_DEMUXER_EGENERIC: i32 = -1;
/// `VLC_DEMUXER_SUCCESS` return code value.
pub const VLC_DEMUXER_SUCCESS: i32 = 1;
/// `VLC_DEMUXER_BUFFERING` return code value.
pub const VLC_DEMUXER_BUFFERING: i32 = 2;

/// `INPUT_UPDATE_TITLE` flag (`vlc_demux.h`).
pub const INPUT_UPDATE_TITLE: u32 = 0x0010;
/// `INPUT_UPDATE_SEEKPOINT` flag (`vlc_demux.h`).
pub const INPUT_UPDATE_SEEKPOINT: u32 = 0x0020;
/// `INPUT_UPDATE_META` flag (`vlc_demux.h`).
pub const INPUT_UPDATE_META: u32 = 0x0040;
/// `INPUT_UPDATE_TITLE_LIST` flag (`vlc_demux.h`).
pub const INPUT_UPDATE_TITLE_LIST: u32 = 0x0100;

/// Flags cleared by `noseek` in `DEMUX_TEST_AND_CLEAR_FLAGS`:
/// `INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT | INPUT_UPDATE_TITLE_LIST`.
pub const NOSEEK_CLEARED_UPDATE_FLAGS: u32 =
    INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT | INPUT_UPDATE_TITLE_LIST;

/// Static descriptor mirroring the `vlc_module_begin () ... vlc_module_end()` block.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ModuleDescriptor {
    pub name: &'static str,
    pub description: &'static str,
    pub subcategory: i32,
    pub capability: &'static str,
    pub score: i32,
}

/// Module descriptor for `noseek`.
pub const MODULE_DESCRIPTOR: ModuleDescriptor = ModuleDescriptor {
    name: MODULE_NAME,
    description: MODULE_DESCRIPTION,
    subcategory: SUBCAT_INPUT_STREAM_FILTER,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
};

/// Result of a single demux step (`pf_demux` return values in `vlc_demux.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum DemuxStatus {
    /// End of stream reached (`VLC_DEMUXER_EOF = 0`).
    Eof = VLC_DEMUXER_EOF,
    /// Demux step succeeded (`VLC_DEMUXER_SUCCESS = 1`).
    Success = VLC_DEMUXER_SUCCESS,
    /// Temporary buffering / underrun recovery (`VLC_DEMUXER_BUFFERING = 2`).
    Buffering = VLC_DEMUXER_BUFFERING,
}

/// Typed control queries matching `enum demux_query_e` (`vlc_demux.h`).
#[derive(Debug)]
pub enum DemuxControl<'a> {
    /// `DEMUX_CAN_SEEK`: checks whether the stream supports seeking.
    CanSeek(&'a mut bool),
    /// `DEMUX_CAN_PAUSE`: checks whether pause/resume is supported.
    CanPause(&'a mut bool),
    /// `DEMUX_CAN_CONTROL_PACE`: checks whether stream pacing can be controlled.
    CanControlPace(&'a mut bool),
    /// `DEMUX_GET_PTS_DELAY`: retrieves the PTS delay in ticks.
    GetPtsDelay(&'a mut VlcTick),
    /// `DEMUX_GET_META`: retrieves stream metadata.
    GetMeta(&'a mut VlcMeta),
    /// `DEMUX_GET_SIGNAL`: retrieves quality and strength estimates.
    GetSignal {
        quality: &'a mut f64,
        strength: &'a mut f64,
    },
    /// `DEMUX_GET_TYPE`: retrieves the demuxed content type.
    GetType(&'a mut i32),
    /// `DEMUX_SET_PAUSE_STATE`: transitions between playing and paused states.
    SetPauseState(bool),
    /// `DEMUX_SET_TITLE`: seeks to the beginning of a title.
    SetTitle(i32),
    /// `DEMUX_SET_SEEKPOINT`: seeks to the beginning of a chapter/seekpoint.
    SetSeekpoint(i32),
    /// `DEMUX_TEST_AND_CLEAR_FLAGS`: checks and clears `INPUT_UPDATE_*` flags.
    TestAndClearFlags(&'a mut u32),
    /// `DEMUX_GET_TITLE`: reads the active title index.
    GetTitle(&'a mut i32),
    /// `DEMUX_GET_SEEKPOINT`: reads the active seekpoint/chapter index.
    GetSeekpoint(&'a mut i32),
    /// `DEMUX_GET_POSITION`: reads normalized position in `[0.0, 1.0]`.
    GetPosition(&'a mut f64),
    /// `DEMUX_SET_POSITION`: seeks to a normalized position in `[0.0, 1.0]`.
    SetPosition { position: f64, precise: bool },
    /// `DEMUX_GET_LENGTH`: reads stream duration in ticks (`0` if unknown).
    GetLength(&'a mut VlcTick),
    /// `DEMUX_GET_TIME`: reads current playback time and live status.
    GetTime {
        time: &'a mut VlcTick,
        live: &'a mut bool,
    },
    /// `DEMUX_SET_TIME`: seeks to an absolute timestamp in ticks.
    SetTime { time: VlcTick, precise: bool },
    /// `DEMUX_GET_NORMAL_TIME`: reads the normal/origin time in ticks.
    GetNormalTime(&'a mut VlcTick),
    /// `DEMUX_GET_TITLE_INFO`: retrieves title and seekpoint metadata.
    GetTitleInfo,
    /// `DEMUX_SET_GROUP_DEFAULT`: selects the default ES group.
    SetGroupDefault,
    /// `DEMUX_SET_GROUP_ALL`: selects all ES groups.
    SetGroupAll,
    /// `DEMUX_SET_GROUP_LIST`: hints the list of active ES group IDs.
    SetGroupList(&'a [i32]),
    /// `DEMUX_SET_ES`: hints an active elementary stream ID.
    SetEs(i32),
    /// `DEMUX_SET_ES_LIST`: hints the active elementary stream IDs.
    SetEsList(&'a [i32]),
    /// `DEMUX_SET_NEXT_DEMUX_TIME`: sets the target deadline for the next demux step.
    SetNextDemuxTime(VlcTick),
    /// `DEMUX_GET_FPS`: retrieves frame rate for subtitle synchronization.
    GetFps(&'a mut f64),
    /// `DEMUX_HAS_UNSUPPORTED_META`: checks if unsupported metadata is present.
    HasUnsupportedMeta(&'a mut bool),
    /// `DEMUX_CAN_RECORD`: checks if stream recording is supported.
    CanRecord(&'a mut bool),
    /// `DEMUX_SET_RECORD_STATE`: starts or stops stream recording.
    SetRecordState {
        enabled: bool,
        dir_or_uri: Option<&'a str>,
    },
    /// `DEMUX_CAN_CONTROL_RATE`: checks if playback rate can be adjusted.
    CanControlRate(&'a mut bool),
    /// `DEMUX_SET_RATE`: sets playback rate and writes back the effective rate.
    SetRate(&'a mut f32),
    /// `DEMUX_NAV_ACTIVATE`: activates the selected navigation item.
    NavActivate,
    /// `DEMUX_NAV_UP`: moves navigation selection up.
    NavUp,
    /// `DEMUX_NAV_DOWN`: moves navigation selection down.
    NavDown,
    /// `DEMUX_NAV_LEFT`: moves navigation selection left.
    NavLeft,
    /// `DEMUX_NAV_RIGHT`: moves navigation selection right.
    NavRight,
    /// `DEMUX_NAV_POPUP`: activates the popup menu.
    NavPopup,
    /// `DEMUX_NAV_MENU`: activates the root menu.
    NavMenu,
    /// `DEMUX_FILTER_ENABLE`: enables a demux filter.
    FilterEnable,
    /// `DEMUX_FILTER_DISABLE`: disables a demux filter.
    FilterDisable,
    /// Unmapped or extension query forwarded verbatim to upstream.
    Custom {
        query: i32,
        arg: Option<&'a mut VlcValue>,
    },
}

/// Core demuxer / demux-filter interface (`demux_t` callbacks `pf_demux` and `pf_control`).
pub trait Demux {
    /// Advances demuxing by one step (`demux_Demux`).
    fn demux(&mut self) -> VlcResult<DemuxStatus>;

    /// Executes a control query (`demux_vaControl` / `demux_Control`).
    fn control(&mut self, query: DemuxControl<'_>) -> VlcResult<()>;
}

/// Seek prevention demux filter (`noseek.c`).
///
/// Wraps an upstream [`Demux`] (`demux->s` in C) and blocks seeking operations
/// and title/seekpoint update notifications while forwarding all other demux
/// calls and control queries transparently.
#[derive(Debug, Clone)]
pub struct NoseekFilter<D> {
    upstream: D,
}

impl<D> NoseekFilter<D> {
    /// Creates a new `NoseekFilter` wrapping `upstream`, mirroring `Open()`.
    pub fn open(upstream: D) -> Self {
        Self { upstream }
    }

    /// Returns a shared reference to the wrapped upstream demuxer.
    pub fn upstream(&self) -> &D {
        &self.upstream
    }

    /// Returns a mutable reference to the wrapped upstream demuxer.
    pub fn upstream_mut(&mut self) -> &mut D {
        &mut self.upstream
    }

    /// Consumes the filter and returns the wrapped upstream demuxer.
    pub fn into_inner(self) -> D {
        self.upstream
    }
}

/// Convenience constructor mirroring VLC module `Open()` callback.
pub fn open<D: Demux>(upstream: D) -> NoseekFilter<D> {
    NoseekFilter::open(upstream)
}

impl<D: Demux> Demux for NoseekFilter<D> {
    /// Mirrors `Demux(demux_t *demux)`: forwards directly to `demux_Demux(demux->s)`.
    fn demux(&mut self) -> VlcResult<DemuxStatus> {
        self.upstream.demux()
    }

    /// Mirrors `Control(demux_t *demux, int query, va_list args)`:
    /// - `DEMUX_CAN_SEEK`: writes `false` and succeeds without calling upstream.
    /// - `DEMUX_SET_POSITION` / `DEMUX_SET_TIME` / `DEMUX_GET_TITLE_INFO`: fails with `VlcError::Generic`.
    /// - `DEMUX_TEST_AND_CLEAR_FLAGS`: forwards to upstream (zeroing `*flags` if upstream fails),
    ///   then clears `INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT | INPUT_UPDATE_TITLE_LIST`
    ///   and succeeds.
    /// - All other queries: forwarded directly to upstream.
    fn control(&mut self, query: DemuxControl<'_>) -> VlcResult<()> {
        match query {
            DemuxControl::CanSeek(can_seek) => {
                *can_seek = false;
                Ok(())
            }
            DemuxControl::SetPosition { .. }
            | DemuxControl::SetTime { .. }
            | DemuxControl::GetTitleInfo => {
                Err(VlcError::Generic("seeking is disabled by noseek filter".to_owned()))
            }
            DemuxControl::TestAndClearFlags(flags) => {
                if self
                    .upstream
                    .control(DemuxControl::TestAndClearFlags(flags))
                    .is_err()
                {
                    *flags = 0;
                }
                *flags &= !NOSEEK_CLEARED_UPDATE_FLAGS;
                Ok(())
            }
            other => self.upstream.control(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockDemux {
        seekable: bool,
        pausable: bool,
        paused: bool,
        length: VlcTick,
        position: f64,
        flags: u32,
        fail_test_and_clear: bool,
        next_status: Option<VlcResult<DemuxStatus>>,
        can_seek_calls: usize,
        set_pos_calls: usize,
        set_time_calls: usize,
        get_title_info_calls: usize,
    }

    impl Demux for MockDemux {
        fn demux(&mut self) -> VlcResult<DemuxStatus> {
            self.next_status
                .take()
                .unwrap_or(Ok(DemuxStatus::Success))
        }

        fn control(&mut self, query: DemuxControl<'_>) -> VlcResult<()> {
            match query {
                DemuxControl::CanSeek(out) => {
                    self.can_seek_calls += 1;
                    *out = self.seekable;
                    Ok(())
                }
                DemuxControl::CanPause(out) => {
                    *out = self.pausable;
                    Ok(())
                }
                DemuxControl::SetPauseState(state) => {
                    self.paused = state;
                    Ok(())
                }
                DemuxControl::GetLength(out) => {
                    *out = self.length;
                    Ok(())
                }
                DemuxControl::GetPosition(out) => {
                    *out = self.position;
                    Ok(())
                }
                DemuxControl::SetPosition { .. } => {
                    self.set_pos_calls += 1;
                    Ok(())
                }
                DemuxControl::SetTime { .. } => {
                    self.set_time_calls += 1;
                    Ok(())
                }
                DemuxControl::GetTitleInfo => {
                    self.get_title_info_calls += 1;
                    Ok(())
                }
                DemuxControl::TestAndClearFlags(mask) => {
                    if self.fail_test_and_clear {
                        return Err(VlcError::Generic("upstream flag error".to_owned()));
                    }
                    let cleared = self.flags & *mask;
                    self.flags &= !*mask;
                    *mask = cleared;
                    Ok(())
                }
                _ => Err(VlcError::Unsupported("unhandled mock query".to_owned())),
            }
        }
    }

    #[test]
    fn test_module_metadata_and_constants() {
        assert_eq!(MODULE_DESCRIPTOR.name, "noseek");
        assert_eq!(MODULE_DESCRIPTOR.description, "Seek prevention demux filter");
        assert_eq!(MODULE_DESCRIPTOR.capability, "demux_filter");
        assert_eq!(MODULE_DESCRIPTOR.score, 0);
        assert_eq!(MODULE_DESCRIPTOR.subcategory, 407);
        assert_eq!(
            NOSEEK_CLEARED_UPDATE_FLAGS,
            INPUT_UPDATE_TITLE | INPUT_UPDATE_SEEKPOINT | INPUT_UPDATE_TITLE_LIST
        );
    }

    #[test]
    fn test_can_seek_reports_false_without_forwarding() {
        let upstream = MockDemux {
            seekable: true,
            ..Default::default()
        };
        let mut filter = open(upstream);

        let mut can_seek = true;
        filter
            .control(DemuxControl::CanSeek(&mut can_seek))
            .expect("DEMUX_CAN_SEEK must succeed");
        assert!(!can_seek);
        assert_eq!(filter.upstream().can_seek_calls, 0);
    }

    #[test]
    fn test_seek_and_title_info_are_rejected_with_generic_error() {
        let upstream = MockDemux {
            seekable: true,
            ..Default::default()
        };
        let mut filter = NoseekFilter::open(upstream);

        assert!(matches!(
            filter.control(DemuxControl::SetPosition {
                position: 0.5,
                precise: true
            }),
            Err(VlcError::Generic(_))
        ));
        assert!(matches!(
            filter.control(DemuxControl::SetTime {
                time: vlc_tick_from_sec(10),
                precise: false
            }),
            Err(VlcError::Generic(_))
        ));
        assert!(matches!(
            filter.control(DemuxControl::GetTitleInfo),
            Err(VlcError::Generic(_))
        ));

        assert_eq!(filter.upstream().set_pos_calls, 0);
        assert_eq!(filter.upstream().set_time_calls, 0);
        assert_eq!(filter.upstream().get_title_info_calls, 0);
    }

    #[test]
    fn test_and_clear_flags_strips_seek_and_title_bits_and_handles_upstream_failure() {
        let upstream = MockDemux {
            flags: INPUT_UPDATE_TITLE
                | INPUT_UPDATE_SEEKPOINT
                | INPUT_UPDATE_META
                | INPUT_UPDATE_TITLE_LIST,
            ..Default::default()
        };
        let mut filter = NoseekFilter::open(upstream);

        let mut flags = INPUT_UPDATE_TITLE
            | INPUT_UPDATE_SEEKPOINT
            | INPUT_UPDATE_META
            | INPUT_UPDATE_TITLE_LIST;
        filter
            .control(DemuxControl::TestAndClearFlags(&mut flags))
            .expect("TestAndClearFlags should succeed");
        assert_eq!(flags, INPUT_UPDATE_META);
        assert_eq!(filter.upstream().flags, 0);

        // When upstream fails, noseek resets *flags = 0 and still returns Ok(()).
        filter.upstream_mut().fail_test_and_clear = true;
        let mut flags_on_err = INPUT_UPDATE_META | INPUT_UPDATE_TITLE;
        filter
            .control(DemuxControl::TestAndClearFlags(&mut flags_on_err))
            .expect("TestAndClearFlags should recover from upstream error");
        assert_eq!(flags_on_err, 0);
    }

    #[test]
    fn test_demux_and_non_seek_controls_pass_through() {
        let upstream = MockDemux {
            pausable: true,
            length: vlc_tick_from_sec(120),
            position: 0.25,
            next_status: Some(Ok(DemuxStatus::Buffering)),
            ..Default::default()
        };
        let mut filter = NoseekFilter::open(upstream);

        assert_eq!(filter.demux().unwrap(), DemuxStatus::Buffering);
        assert_eq!(filter.demux().unwrap(), DemuxStatus::Success);

        let mut can_pause = false;
        filter
            .control(DemuxControl::CanPause(&mut can_pause))
            .unwrap();
        assert!(can_pause);

        filter.control(DemuxControl::SetPauseState(true)).unwrap();
        assert!(filter.upstream().paused);

        let mut len = 0;
        filter.control(DemuxControl::GetLength(&mut len)).unwrap();
        assert_eq!(len, vlc_tick_from_sec(120));

        let mut pos = 0.0;
        filter.control(DemuxControl::GetPosition(&mut pos)).unwrap();
        assert!((pos - 0.25).abs() < f64::EPSILON);

        let inner = filter.into_inner();
        assert!(inner.paused);
    }
}
