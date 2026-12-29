//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/plumbing/Demuxer.cpp`
//! (and its class declarations in `modules/demux/adaptive/plumbing/Demuxer.hpp`).
//!
//! Copyright (C) 2015 VideoLAN and VLC Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::sync::{Arc, Mutex};

use crate::prelude::{
    VLC_TICK_0, VLC_TICK_INVALID, VlcError, VlcResult, VlcTick, vlc_tick_from_ms,
};

/// `VLC_DEMUXER_EOF` from `include/vlc_demux.h`.
pub const VLC_DEMUXER_EOF: i32 = 0;

/// `VLC_DEMUXER_EGENERIC` from `include/vlc_demux.h`.
pub const VLC_DEMUXER_EGENERIC: i32 = -1;

/// `VLC_DEMUXER_SUCCESS` from `include/vlc_demux.h`.
pub const VLC_DEMUXER_SUCCESS: i32 = 1;

/// Lookahead increment applied by `SlaveDemuxer::demux` (`VLC_TICK_FROM_MS(250)`).
pub const SLAVE_DEMUX_LOOKAHEAD_MS: i64 = 250;

/// Dummy MRL passed to `demux_New` by adaptive `Demuxer::create`.
pub const ADAPTIVE_NOP_URI: &str = "vlc://nop";

/// Status returned by [`AbstractDemuxer::demux`], mirroring `AbstractDemuxer::Status`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DemuxerStatus {
    Success,
    Error,
    Eof,
}

/// Control queries dispatched to a `demux_t` instance (`demux_Control`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxControl {
    /// `DEMUX_GET_LENGTH`
    GetLength,
    /// `DEMUX_SET_NEXT_DEMUX_TIME`
    SetNextDemuxTime(VlcTick),
}

/// Response returned by [`DemuxInstance::control`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxControlResponse {
    Ack,
    Length(VlcTick),
}

/// Control commands dispatched to an `es_out_t` sink (`es_out_Control`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum EsOutControl {
    /// `ES_OUT_SET_GROUP_PCR`
    SetGroupPcr { group: i32, pcr: VlcTick },
}

/// Abstract stream handle produced by [`SourceStream::make_stream`] (`stream_t`).
pub trait AdaptiveStream: Send {}

/// Abstract adaptive source stream (`adaptive::AbstractSourceStream`).
pub trait SourceStream: Send {
    /// Creates a new stream instance (`AbstractSourceStream::makeStream`).
    fn make_stream(&mut self) -> Option<Box<dyn AdaptiveStream>>;

    /// Resets the underlying source stream (`AbstractSourceStream::Reset`).
    fn reset(&mut self);
}

/// Abstract elementary stream output sink (`es_out_t`).
pub trait EsOutSink: Send {
    /// Handles an ES output control command (`es_out_Control`).
    fn control(&mut self, command: EsOutControl) -> VlcResult<()>;
}

/// Abstract live demuxer instance (`demux_t`).
pub trait DemuxInstance: Send {
    /// Executes one demux step (`demux_Demux`), returning a `VLC_DEMUXER_*` code.
    fn demux(&mut self) -> i32;

    /// Handles a demux control query (`demux_Control`).
    fn control(&mut self, query: DemuxControl) -> VlcResult<DemuxControlResponse>;
}

/// Factory creating concrete [`DemuxInstance`] objects (`demux_New`).
pub trait DemuxBackend: Send {
    /// Instantiates a demuxer for `name`, `uri`, `stream`, and `es_out`.
    fn new_demux(
        &mut self,
        name: &str,
        uri: &str,
        stream: Box<dyn AdaptiveStream>,
        es_out: &Arc<Mutex<dyn EsOutSink>>,
    ) -> Option<Box<dyn DemuxInstance>>;
}

/// Protected behavioral flags owned by `AbstractDemuxer`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DemuxerFlags {
    pub starts_from_zero: bool,
    pub reinits_on_seek: bool,
    pub always_restarts: bool,
    pub can_detect_switches: bool,
}

impl Default for DemuxerFlags {
    fn default() -> Self {
        Self {
            starts_from_zero: false,
            reinits_on_seek: true,
            always_restarts: false,
            can_detect_switches: true,
        }
    }
}

impl DemuxerFlags {
    /// Maps a `demux_Demux` return code to [`DemuxerStatus`], matching
    /// `AbstractDemuxer::returnCode(int i_ret)`.
    pub fn return_code(ret: i32) -> DemuxerStatus {
        match ret {
            VLC_DEMUXER_SUCCESS => DemuxerStatus::Success,
            VLC_DEMUXER_EGENERIC => DemuxerStatus::Eof,
            _ => DemuxerStatus::Error,
        }
    }
}

/// Trait interface mirroring `adaptive::AbstractDemuxer`.
pub trait AbstractDemuxer: Send {
    fn demux(&mut self, deadline: VlcTick) -> DemuxerStatus;
    fn drain(&mut self);
    fn create(&mut self) -> bool;
    fn destroy(&mut self);

    fn always_starts_from_zero(&self) -> bool;
    fn needs_restart_on_seek(&self) -> bool;
    fn bitstream_switch_compatible(&self) -> bool;
    fn needs_restart_on_each_segment(&self) -> bool;
    fn set_bitstream_switch_compatible(&mut self, compatible: bool);
    fn set_restarts_on_each_segment(&mut self, restarts: bool);
}

/// Primary adaptive demuxer wrapper (`adaptive::Demuxer`).
pub struct Demuxer {
    flags: DemuxerFlags,
    name: String,
    eof: bool,
    es_out: Arc<Mutex<dyn EsOutSink>>,
    source_stream: Box<dyn SourceStream>,
    backend: Box<dyn DemuxBackend>,
    demux_instance: Option<Box<dyn DemuxInstance>>,
}

impl Demuxer {
    /// Constructs a new [`Demuxer`] matching `Demuxer::Demuxer`.
    pub fn new(
        name: impl Into<String>,
        es_out: Arc<Mutex<dyn EsOutSink>>,
        source_stream: Box<dyn SourceStream>,
        backend: Box<dyn DemuxBackend>,
    ) -> Self {
        let name = name.into();
        let mut flags = DemuxerFlags::default();

        if name == "mp4" {
            flags.can_detect_switches = false;
            flags.starts_from_zero = true;
        } else if name == "aac" {
            flags.can_detect_switches = false;
        }

        Self {
            flags,
            name,
            eof: false,
            es_out,
            source_stream,
            backend,
            demux_instance: None,
        }
    }

    /// Returns the configured demuxer module name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns whether the demuxer has reached EOF.
    pub fn is_eof(&self) -> bool {
        self.eof
    }

    /// Returns whether an underlying demuxer instance is currently active.
    pub fn is_created(&self) -> bool {
        self.demux_instance.is_some()
    }

    /// Maps a raw `demux_Demux` code to [`DemuxerStatus`].
    pub fn return_code(ret: i32) -> DemuxerStatus {
        DemuxerFlags::return_code(ret)
    }

    fn send_es_out_control(&self, command: EsOutControl) -> VlcResult<()> {
        let mut guard = self
            .es_out
            .lock()
            .map_err(|_| VlcError::Generic("es_out mutex poisoned".to_owned()))?;
        guard.control(command)
    }
}

impl AbstractDemuxer for Demuxer {
    fn demux(&mut self, _deadline: VlcTick) -> DemuxerStatus {
        let Some(demux) = self.demux_instance.as_mut() else {
            return DemuxerStatus::Eof;
        };
        if self.eof {
            return DemuxerStatus::Eof;
        }

        let ret = demux.demux();
        if ret != VLC_DEMUXER_SUCCESS {
            self.eof = true;
        }
        DemuxerFlags::return_code(ret)
    }

    fn drain(&mut self) {
        if let Some(demux) = self.demux_instance.as_mut() {
            while demux.demux() == VLC_DEMUXER_SUCCESS {}
        }
    }

    fn create(&mut self) -> bool {
        let Some(new_stream) = self.source_stream.make_stream() else {
            return false;
        };

        let demux = self
            .backend
            .new_demux(&self.name, ADAPTIVE_NOP_URI, new_stream, &self.es_out);

        match demux {
            None => {
                // `new_stream` was moved into `new_demux` and dropped if rejected,
                // matching `vlc_stream_Delete(p_newstream)`.
                self.eof = true;
                false
            }
            Some(instance) => {
                self.demux_instance = Some(instance);
                self.eof = false;
                true
            }
        }
    }

    fn destroy(&mut self) {
        self.demux_instance = None;
        self.source_stream.reset();
    }

    fn always_starts_from_zero(&self) -> bool {
        self.flags.starts_from_zero
    }

    fn needs_restart_on_seek(&self) -> bool {
        self.flags.reinits_on_seek
    }

    fn bitstream_switch_compatible(&self) -> bool {
        self.flags.can_detect_switches
    }

    fn needs_restart_on_each_segment(&self) -> bool {
        self.flags.always_restarts
    }

    fn set_bitstream_switch_compatible(&mut self, compatible: bool) {
        self.flags.can_detect_switches = compatible;
    }

    fn set_restarts_on_each_segment(&mut self, restarts: bool) {
        self.flags.always_restarts = restarts;
    }
}

/// Slave adaptive demuxer (`adaptive::SlaveDemuxer`) paced by explicit deadlines.
pub struct SlaveDemuxer {
    inner: Demuxer,
    length: VlcTick,
}

impl SlaveDemuxer {
    /// Constructs a new [`SlaveDemuxer`] matching `SlaveDemuxer::SlaveDemuxer`.
    pub fn new(
        name: impl Into<String>,
        es_out: Arc<Mutex<dyn EsOutSink>>,
        source_stream: Box<dyn SourceStream>,
        backend: Box<dyn DemuxBackend>,
    ) -> Self {
        let mut inner = Demuxer::new(name, es_out, source_stream, backend);
        inner.flags.reinits_on_seek = false;
        inner.flags.starts_from_zero = false;
        Self {
            inner,
            length: VLC_TICK_INVALID,
        }
    }

    /// Returns the stream duration queried via `DEMUX_GET_LENGTH`.
    pub fn length(&self) -> VlcTick {
        self.length
    }

    /// Returns whether the demuxer has reached EOF.
    pub fn is_eof(&self) -> bool {
        self.inner.is_eof()
    }

    /// Returns the configured demuxer module name.
    pub fn name(&self) -> &str {
        self.inner.name()
    }
}

impl AbstractDemuxer for SlaveDemuxer {
    fn demux(&mut self, nz_deadline: VlcTick) -> DemuxerStatus {
        // Always call with increment or buffering will get slow/stuck.
        let next_demux_time = VLC_TICK_0
            .saturating_add(nz_deadline)
            .saturating_add(vlc_tick_from_ms(SLAVE_DEMUX_LOOKAHEAD_MS));

        let control_ok = match self.inner.demux_instance.as_mut() {
            Some(demux) => demux
                .control(DemuxControl::SetNextDemuxTime(next_demux_time))
                .is_ok(),
            None => false,
        };

        if !control_ok {
            self.inner.eof = true;
            return DemuxerStatus::Eof;
        }

        let status = self.inner.demux(next_demux_time);
        let _ = self.inner.send_es_out_control(EsOutControl::SetGroupPcr {
            group: 0,
            pcr: next_demux_time,
        });
        status
    }

    fn drain(&mut self) {
        self.inner.drain();
    }

    fn create(&mut self) -> bool {
        if self.inner.create() {
            self.length = VLC_TICK_INVALID;
            let got_length = self
                .inner
                .demux_instance
                .as_mut()
                .and_then(|demux| demux.control(DemuxControl::GetLength).ok());
            match got_length {
                Some(DemuxControlResponse::Length(len)) => {
                    self.length = len;
                }
                _ => {
                    self.inner.eof = true;
                }
            }
            return true;
        }
        false
    }

    fn destroy(&mut self) {
        self.inner.destroy();
    }

    fn always_starts_from_zero(&self) -> bool {
        self.inner.always_starts_from_zero()
    }

    fn needs_restart_on_seek(&self) -> bool {
        self.inner.needs_restart_on_seek()
    }

    fn bitstream_switch_compatible(&self) -> bool {
        self.inner.bitstream_switch_compatible()
    }

    fn needs_restart_on_each_segment(&self) -> bool {
        self.inner.needs_restart_on_each_segment()
    }

    fn set_bitstream_switch_compatible(&mut self, compatible: bool) {
        self.inner.set_bitstream_switch_compatible(compatible);
    }

    fn set_restarts_on_each_segment(&mut self, restarts: bool) {
        self.inner.set_restarts_on_each_segment(restarts);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct DummyStream;
    impl AdaptiveStream for DummyStream {}

    struct MockSourceState {
        fail_make_stream: bool,
        resets: usize,
    }

    struct MockSource {
        state: Arc<Mutex<MockSourceState>>,
    }

    impl SourceStream for MockSource {
        fn make_stream(&mut self) -> Option<Box<dyn AdaptiveStream>> {
            let guard = self.state.lock().expect("source lock");
            if guard.fail_make_stream {
                None
            } else {
                Some(Box::new(DummyStream))
            }
        }

        fn reset(&mut self) {
            let mut guard = self.state.lock().expect("source lock");
            guard.resets += 1;
        }
    }

    #[derive(Default)]
    struct MockEsOut {
        commands: Vec<EsOutControl>,
    }

    impl EsOutSink for MockEsOut {
        fn control(&mut self, command: EsOutControl) -> VlcResult<()> {
            self.commands.push(command);
            Ok(())
        }
    }

    #[derive(Default)]
    struct MockDemuxShared {
        demux_results: VecDeque<i32>,
        length_result: Option<VlcTick>,
        fail_set_next_time: bool,
        next_times: Vec<VlcTick>,
        created_uris: Vec<(String, String)>,
        reject_new_demux: bool,
    }

    struct MockDemuxInstance {
        shared: Arc<Mutex<MockDemuxShared>>,
    }

    impl DemuxInstance for MockDemuxInstance {
        fn demux(&mut self) -> i32 {
            let mut guard = self.shared.lock().expect("demux shared lock");
            guard.demux_results.pop_front().unwrap_or(VLC_DEMUXER_EOF)
        }

        fn control(&mut self, query: DemuxControl) -> VlcResult<DemuxControlResponse> {
            let mut guard = self.shared.lock().expect("demux shared lock");
            match query {
                DemuxControl::GetLength => match guard.length_result {
                    Some(len) => Ok(DemuxControlResponse::Length(len)),
                    None => Err(VlcError::Generic("no length".to_owned())),
                },
                DemuxControl::SetNextDemuxTime(t) => {
                    if guard.fail_set_next_time {
                        Err(VlcError::Generic("set next time failed".to_owned()))
                    } else {
                        guard.next_times.push(t);
                        Ok(DemuxControlResponse::Ack)
                    }
                }
            }
        }
    }

    struct MockBackend {
        shared: Arc<Mutex<MockDemuxShared>>,
    }

    impl DemuxBackend for MockBackend {
        fn new_demux(
            &mut self,
            name: &str,
            uri: &str,
            _stream: Box<dyn AdaptiveStream>,
            _es_out: &Arc<Mutex<dyn EsOutSink>>,
        ) -> Option<Box<dyn DemuxInstance>> {
            let mut guard = self.shared.lock().expect("backend shared lock");
            guard
                .created_uris
                .push((name.to_owned(), uri.to_owned()));
            if guard.reject_new_demux {
                None
            } else {
                Some(Box::new(MockDemuxInstance {
                    shared: Arc::clone(&self.shared),
                }))
            }
        }
    }

    fn make_harness(
        name: &str,
        fail_make_stream: bool,
        shared: Arc<Mutex<MockDemuxShared>>,
    ) -> (
        Demuxer,
        Arc<Mutex<MockSourceState>>,
        Arc<Mutex<MockEsOut>>,
    ) {
        let source_state = Arc::new(Mutex::new(MockSourceState {
            fail_make_stream,
            resets: 0,
        }));
        let es_out = Arc::new(Mutex::new(MockEsOut::default()));
        let es_out_dyn: Arc<Mutex<dyn EsOutSink>> = es_out.clone();
        let demuxer = Demuxer::new(
            name,
            es_out_dyn,
            Box::new(MockSource {
                state: Arc::clone(&source_state),
            }),
            Box::new(MockBackend { shared }),
        );
        (demuxer, source_state, es_out)
    }

    #[test]
    fn flags_and_return_code_match_upstream() {
        assert_eq!(Demuxer::return_code(VLC_DEMUXER_SUCCESS), DemuxerStatus::Success);
        assert_eq!(Demuxer::return_code(VLC_DEMUXER_EGENERIC), DemuxerStatus::Eof);
        assert_eq!(Demuxer::return_code(VLC_DEMUXER_EOF), DemuxerStatus::Error);
        assert_eq!(Demuxer::return_code(42), DemuxerStatus::Error);

        let shared = Arc::new(Mutex::new(MockDemuxShared::default()));

        let (mp4, _, _) = make_harness("mp4", false, Arc::clone(&shared));
        assert!(mp4.always_starts_from_zero());
        assert!(!mp4.bitstream_switch_compatible());
        assert!(mp4.needs_restart_on_seek());
        assert!(!mp4.needs_restart_on_each_segment());

        let (aac, _, _) = make_harness("aac", false, Arc::clone(&shared));
        assert!(!aac.always_starts_from_zero());
        assert!(!aac.bitstream_switch_compatible());

        let (mut ts, _, _) = make_harness("ts", false, shared);
        assert!(!ts.always_starts_from_zero());
        assert!(ts.bitstream_switch_compatible());
        ts.set_bitstream_switch_compatible(false);
        ts.set_restarts_on_each_segment(true);
        assert!(!ts.bitstream_switch_compatible());
        assert!(ts.needs_restart_on_each_segment());
    }

    #[test]
    fn demuxer_lifecycle_demux_drain_and_destroy() {
        let shared = Arc::new(Mutex::new(MockDemuxShared {
            demux_results: VecDeque::from([
                VLC_DEMUXER_SUCCESS,
                VLC_DEMUXER_EGENERIC,
                VLC_DEMUXER_SUCCESS,
            ]),
            ..Default::default()
        }));

        let (mut demuxer, source_state, _) = make_harness("ts", false, Arc::clone(&shared));
        assert_eq!(demuxer.demux(0), DemuxerStatus::Eof);

        assert!(demuxer.create());
        assert!(demuxer.is_created());
        assert!(!demuxer.is_eof());

        assert_eq!(demuxer.demux(0), DemuxerStatus::Success);
        assert!(!demuxer.is_eof());
        assert_eq!(demuxer.demux(0), DemuxerStatus::Eof);
        assert!(demuxer.is_eof());
        // Once EOF is set, subsequent demux() calls short-circuit without consuming queue items.
        assert_eq!(demuxer.demux(0), DemuxerStatus::Eof);
        assert_eq!(shared.lock().unwrap().demux_results.len(), 1);

        demuxer.drain();
        assert!(shared.lock().unwrap().demux_results.is_empty());

        demuxer.destroy();
        assert!(!demuxer.is_created());
        assert_eq!(source_state.lock().unwrap().resets, 1);
        assert_eq!(
            shared.lock().unwrap().created_uris,
            vec![("ts".to_owned(), ADAPTIVE_NOP_URI.to_owned())]
        );
    }

    #[test]
    fn demuxer_create_failure_modes() {
        let shared = Arc::new(Mutex::new(MockDemuxShared::default()));
        let (mut no_stream, _, _) = make_harness("ts", true, Arc::clone(&shared));
        assert!(!no_stream.create());
        assert!(!no_stream.is_eof());

        shared.lock().unwrap().reject_new_demux = true;
        let (mut rejected, _, _) = make_harness("ts", false, Arc::clone(&shared));
        assert!(!rejected.create());
        assert!(rejected.is_eof());
        assert!(!rejected.is_created());
    }

    #[test]
    fn slave_demuxer_create_pcr_and_error_handling() {
        let shared = Arc::new(Mutex::new(MockDemuxShared {
            demux_results: VecDeque::from([VLC_DEMUXER_SUCCESS]),
            length_result: Some(vlc_tick_from_ms(5_000)),
            ..Default::default()
        }));
        let source_state = Arc::new(Mutex::new(MockSourceState {
            fail_make_stream: false,
            resets: 0,
        }));
        let es_out = Arc::new(Mutex::new(MockEsOut::default()));
        let es_out_dyn: Arc<Mutex<dyn EsOutSink>> = es_out.clone();

        let mut slave = SlaveDemuxer::new(
            "mp4",
            es_out_dyn,
            Box::new(MockSource {
                state: Arc::clone(&source_state),
            }),
            Box::new(MockBackend {
                shared: Arc::clone(&shared),
            }),
        );

        // SlaveDemuxer overrides reinits_on_seek and starts_from_zero even for "mp4".
        assert!(!slave.needs_restart_on_seek());
        assert!(!slave.always_starts_from_zero());
        assert!(!slave.bitstream_switch_compatible());
        assert_eq!(slave.length(), VLC_TICK_INVALID);

        assert!(slave.create());
        assert_eq!(slave.length(), vlc_tick_from_ms(5_000));
        assert!(!slave.is_eof());

        let deadline = vlc_tick_from_ms(1_000);
        let expected_pcr = VLC_TICK_0 + deadline + vlc_tick_from_ms(SLAVE_DEMUX_LOOKAHEAD_MS);
        assert_eq!(slave.demux(deadline), DemuxerStatus::Success);
        assert_eq!(shared.lock().unwrap().next_times, vec![expected_pcr]);
        assert_eq!(
            es_out.lock().unwrap().commands,
            vec![EsOutControl::SetGroupPcr {
                group: 0,
                pcr: expected_pcr,
            }]
        );

        // Failure in DEMUX_SET_NEXT_DEMUX_TIME sets EOF and returns Eof.
        shared.lock().unwrap().fail_set_next_time = true;
        assert_eq!(slave.demux(deadline), DemuxerStatus::Eof);
        assert!(slave.is_eof());

        // Missing length on create still returns true but marks EOF.
        shared.lock().unwrap().length_result = None;
        assert!(slave.create());
        assert_eq!(slave.length(), VLC_TICK_INVALID);
        assert!(slave.is_eof());
    }
}
