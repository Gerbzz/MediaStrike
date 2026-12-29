//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/plumbing/Demuxer.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/plumbing/Demuxer.hpp` (VideoLAN / VLC)
//! - Copyright © 2015 - VideoLAN and VLC Authors
//! - License: LGPL-2.1-or-later (GNU Lesser General Public License v2.1 or later)

use crate::prelude::*;

/// `pf_demux` return value: end of stream (`VLC_DEMUXER_EOF`).
pub const VLC_DEMUXER_EOF: i32 = 0;
/// `pf_demux` return value: generic error (`VLC_DEMUXER_EGENERIC`).
pub const VLC_DEMUXER_EGENERIC: i32 = -1;
/// `pf_demux` return value: demux step succeeded (`VLC_DEMUXER_SUCCESS`).
pub const VLC_DEMUXER_SUCCESS: i32 = 1;
/// `pf_demux` return value: demuxer temporarily controls buffering (`VLC_DEMUXER_BUFFERING`).
pub const VLC_DEMUXER_BUFFERING: i32 = 2;

/// Default MRL passed to `demux_New` when attaching an adaptive `AbstractSourceStream`.
pub const ADAPTIVE_DEMUX_MRL: &str = "vlc://nop";

/// Lookahead increment applied by `SlaveDemuxer::demux` (`VLC_TICK_FROM_MS(250)`).
pub const SLAVE_DEMUX_INCREMENT_MS: i64 = 250;

/// Result status returned by [`AbstractDemuxer::demux`] (`adaptive::AbstractDemuxer::Status`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DemuxStatus {
    Success,
    Error,
    #[default]
    Eof,
}

/// Alias matching `adaptive::AbstractDemuxer::Status`.
pub type Status = DemuxStatus;

/// Adaptive stream format descriptor placeholder (`adaptive::StreamFormat`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct StreamFormat {
    pub name: String,
    pub fourcc: Option<VlcFourcc>,
}

impl StreamFormat {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            fourcc: None,
        }
    }

    pub fn with_fourcc(name: impl Into<String>, fourcc: VlcFourcc) -> Self {
        Self {
            name: name.into(),
            fourcc: Some(fourcc),
        }
    }
}

/// Lightweight object context corresponding to `vlc_object_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcObjectContext {
    pub label: String,
}

impl VlcObjectContext {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
        }
    }
}

/// Stream handle produced by [`AbstractSourceStream::make_stream`] (`stream_t`).
pub trait StreamHandle: Send {
    /// Reads up to `buf.len()` bytes from the underlying adaptive stream.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
}

/// Source stream abstraction (`adaptive::AbstractSourceStream`).
pub trait AbstractSourceStream: Send {
    /// Creates a new `stream_t`-equivalent handle feeding a demuxer instance.
    fn make_stream(&mut self) -> Option<Box<dyn StreamHandle>>;

    /// Resets the underlying source stream state upon demuxer destruction.
    fn reset(&mut self);
}

/// Elementary stream output sink abstraction (`es_out_t`).
pub trait EsOutPort: Send {
    /// Sets the group PCR (`ES_OUT_SET_GROUP_PCR`).
    fn set_group_pcr(&mut self, group: i32, pcr: VlcTick) -> VlcResult<()>;
}

/// Active demuxer backend handle (`demux_t`).
pub trait DemuxInstance: Send {
    /// Executes one demux iteration (`demux_Demux`), returning a `VLC_DEMUXER_*` code.
    fn demux_step(&mut self) -> i32;

    /// Queries total stream length (`DEMUX_GET_LENGTH`).
    fn get_length(&mut self) -> VlcResult<VlcTick>;

    /// Configures next demux deadline (`DEMUX_SET_NEXT_DEMUX_TIME`).
    fn set_next_demux_time(&mut self, next_time: VlcTick) -> VlcResult<()>;
}

/// Factory hook equivalent to `demux_New` for opening a [`DemuxInstance`].
pub trait DemuxOpener: Send {
    fn open(
        &mut self,
        obj: &VlcObjectContext,
        name: &str,
        mrl: &str,
        stream: Box<dyn StreamHandle>,
        es_out: &mut dyn EsOutPort,
    ) -> Option<Box<dyn DemuxInstance>>;
}

/// Shared capability flags and helpers for `adaptive::AbstractDemuxer`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AbstractDemuxerState {
    pub b_startsfromzero: bool,
    pub b_reinitsonseek: bool,
    pub b_alwaysrestarts: bool,
    pub b_candetectswitches: bool,
}

impl Default for AbstractDemuxerState {
    fn default() -> Self {
        Self::new()
    }
}

impl AbstractDemuxerState {
    /// Initializes flags matching `AbstractDemuxer::AbstractDemuxer()`.
    pub const fn new() -> Self {
        Self {
            b_startsfromzero: false,
            b_reinitsonseek: true,
            b_alwaysrestarts: false,
            b_candetectswitches: true,
        }
    }

    /// Maps a `VLC_DEMUXER_*` integer return code to [`DemuxStatus`], matching
    /// `AbstractDemuxer::returnCode(int)`.
    pub const fn return_code(i_ret: i32) -> DemuxStatus {
        match i_ret {
            VLC_DEMUXER_SUCCESS => DemuxStatus::Success,
            VLC_DEMUXER_EGENERIC => DemuxStatus::Eof,
            _ => DemuxStatus::Error,
        }
    }
}

/// Core adaptive demuxer interface (`adaptive::AbstractDemuxer`).
pub trait AbstractDemuxer: Send {
    fn demux(&mut self, deadline: VlcTick) -> DemuxStatus;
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

/// Concrete adaptive demuxer wrapping a VLC demuxer instance (`adaptive::Demuxer`).
pub struct Demuxer {
    state: AbstractDemuxerState,
    sourcestream: Box<dyn AbstractSourceStream>,
    p_obj: VlcObjectContext,
    p_demux: Option<Box<dyn DemuxInstance>>,
    name: String,
    p_es_out: Box<dyn EsOutPort>,
    opener: Box<dyn DemuxOpener>,
    b_eof: bool,
}

impl Demuxer {
    /// Constructs a new `Demuxer` matching `Demuxer::Demuxer(...)`.
    pub fn new(
        obj: VlcObjectContext,
        name: impl Into<String>,
        es_out: Box<dyn EsOutPort>,
        source: Box<dyn AbstractSourceStream>,
        opener: Box<dyn DemuxOpener>,
    ) -> Self {
        let name = name.into();
        let mut state = AbstractDemuxerState::new();
        if name == "mp4" {
            state.b_candetectswitches = false;
            state.b_startsfromzero = true;
        } else if name == "aac" {
            state.b_candetectswitches = false;
        }

        Self {
            state,
            sourcestream: source,
            p_obj: obj,
            p_demux: None,
            name,
            p_es_out: es_out,
            opener,
            b_eof: false,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn is_eof(&self) -> bool {
        self.b_eof
    }

    pub fn has_demux(&self) -> bool {
        self.p_demux.is_some()
    }

    pub fn state(&self) -> &AbstractDemuxerState {
        &self.state
    }

    pub fn state_mut(&mut self) -> &mut AbstractDemuxerState {
        &mut self.state
    }

    pub fn es_out_mut(&mut self) -> &mut dyn EsOutPort {
        self.p_es_out.as_mut()
    }

    pub fn demux_instance_mut(&mut self) -> Option<&mut dyn DemuxInstance> {
        match self.p_demux.as_mut() {
            Some(demux) => Some(demux.as_mut()),
            None => None,
        }
    }

    pub fn set_eof(&mut self, eof: bool) {
        self.b_eof = eof;
    }

    pub fn return_code(i_ret: i32) -> DemuxStatus {
        AbstractDemuxerState::return_code(i_ret)
    }
}

impl AbstractDemuxer for Demuxer {
    fn demux(&mut self, _deadline: VlcTick) -> DemuxStatus {
        let Some(demux) = self.p_demux.as_deref_mut() else {
            return DemuxStatus::Eof;
        };
        if self.b_eof {
            return DemuxStatus::Eof;
        }
        let i_ret = demux.demux_step();
        if i_ret != VLC_DEMUXER_SUCCESS {
            self.b_eof = true;
        }
        Self::return_code(i_ret)
    }

    fn drain(&mut self) {
        while let Some(demux) = self.p_demux.as_deref_mut() {
            if demux.demux_step() != VLC_DEMUXER_SUCCESS {
                break;
            }
        }
    }

    fn create(&mut self) -> bool {
        let Some(new_stream) = self.sourcestream.make_stream() else {
            return false;
        };
        let opened = self.opener.open(
            &self.p_obj,
            &self.name,
            ADAPTIVE_DEMUX_MRL,
            new_stream,
            self.p_es_out.as_mut(),
        );
        match opened {
            Some(demux) => {
                self.p_demux = Some(demux);
                self.b_eof = false;
                true
            }
            None => {
                self.p_demux = None;
                self.b_eof = true;
                false
            }
        }
    }

    fn destroy(&mut self) {
        self.p_demux = None;
        self.sourcestream.reset();
    }

    fn always_starts_from_zero(&self) -> bool {
        self.state.b_startsfromzero
    }

    fn needs_restart_on_seek(&self) -> bool {
        self.state.b_reinitsonseek
    }

    fn bitstream_switch_compatible(&self) -> bool {
        self.state.b_candetectswitches
    }

    fn needs_restart_on_each_segment(&self) -> bool {
        self.state.b_alwaysrestarts
    }

    fn set_bitstream_switch_compatible(&mut self, compatible: bool) {
        self.state.b_candetectswitches = compatible;
    }

    fn set_restarts_on_each_segment(&mut self, restarts: bool) {
        self.state.b_alwaysrestarts = restarts;
    }
}

/// Paced slave demuxer (`adaptive::SlaveDemuxer`).
pub struct SlaveDemuxer {
    inner: Demuxer,
    length: VlcTick,
}

impl SlaveDemuxer {
    /// Constructs a new `SlaveDemuxer` matching `SlaveDemuxer::SlaveDemuxer(...)`.
    pub fn new(
        obj: VlcObjectContext,
        name: impl Into<String>,
        es_out: Box<dyn EsOutPort>,
        source: Box<dyn AbstractSourceStream>,
        opener: Box<dyn DemuxOpener>,
    ) -> Self {
        let mut inner = Demuxer::new(obj, name, es_out, source, opener);
        inner.state_mut().b_reinitsonseek = false;
        inner.state_mut().b_startsfromzero = false;
        Self {
            inner,
            length: VLC_TICK_INVALID,
        }
    }

    pub fn length(&self) -> VlcTick {
        self.length
    }

    pub fn inner(&self) -> &Demuxer {
        &self.inner
    }

    pub fn inner_mut(&mut self) -> &mut Demuxer {
        &mut self.inner
    }
}

impl AbstractDemuxer for SlaveDemuxer {
    fn create(&mut self) -> bool {
        if self.inner.create() {
            self.length = VLC_TICK_INVALID;
            let len_res = self
                .inner
                .demux_instance_mut()
                .map(|demux| demux.get_length())
                .unwrap_or(Err(VlcError::NoObj));
            match len_res {
                Ok(len) => self.length = len,
                Err(_) => self.inner.set_eof(true),
            }
            true
        } else {
            false
        }
    }

    fn demux(&mut self, nz_deadline: VlcTick) -> DemuxStatus {
        // Always call with increment or buffering will get slow stuck.
        let i_next_demux_time = VLC_TICK_0
            .saturating_add(nz_deadline)
            .saturating_add(vlc_tick_from_ms(SLAVE_DEMUX_INCREMENT_MS));

        let set_res = self
            .inner
            .demux_instance_mut()
            .map(|demux| demux.set_next_demux_time(i_next_demux_time))
            .unwrap_or(Err(VlcError::NoObj));

        if set_res.is_err() {
            self.inner.set_eof(true);
            return DemuxStatus::Eof;
        }

        let status = self.inner.demux(i_next_demux_time);
        let _ = self.inner.es_out_mut().set_group_pcr(0, i_next_demux_time);
        status
    }

    fn drain(&mut self) {
        self.inner.drain();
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

/// Abstract factory interface for creating adaptive demuxers (`adaptive::DemuxerFactoryInterface`).
pub trait DemuxerFactoryInterface: Send + Sync {
    fn new_demux(
        &self,
        obj: &VlcObjectContext,
        format: &StreamFormat,
        es_out: Box<dyn EsOutPort>,
        source: Box<dyn AbstractSourceStream>,
    ) -> Option<Box<dyn AbstractDemuxer>>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct MockStream;
    impl StreamHandle for MockStream {
        fn read(&mut self, _buf: &mut [u8]) -> VlcResult<usize> {
            Ok(0)
        }
    }

    struct MockSource {
        allow_stream: bool,
        resets: Arc<Mutex<usize>>,
    }
    impl AbstractSourceStream for MockSource {
        fn make_stream(&mut self) -> Option<Box<dyn StreamHandle>> {
            if self.allow_stream {
                Some(Box::new(MockStream))
            } else {
                None
            }
        }

        fn reset(&mut self) {
            if let Ok(mut guard) = self.resets.lock() {
                *guard += 1;
            }
        }
    }

    struct MockEsOut {
        pcrs: Arc<Mutex<Vec<(i32, VlcTick)>>>,
    }
    impl EsOutPort for MockEsOut {
        fn set_group_pcr(&mut self, group: i32, pcr: VlcTick) -> VlcResult<()> {
            if let Ok(mut guard) = self.pcrs.lock() {
                guard.push((group, pcr));
            }
            Ok(())
        }
    }

    struct MockDemuxInstance {
        steps: Vec<i32>,
        length: VlcResult<VlcTick>,
        next_times: Arc<Mutex<Vec<VlcTick>>>,
        fail_next_time: bool,
    }
    impl DemuxInstance for MockDemuxInstance {
        fn demux_step(&mut self) -> i32 {
            if self.steps.is_empty() {
                VLC_DEMUXER_EGENERIC
            } else {
                self.steps.remove(0)
            }
        }

        fn get_length(&mut self) -> VlcResult<VlcTick> {
            self.length.clone()
        }

        fn set_next_demux_time(&mut self, next_time: VlcTick) -> VlcResult<()> {
            if self.fail_next_time {
                return Err(VlcError::Generic("cannot set time".into()));
            }
            if let Ok(mut guard) = self.next_times.lock() {
                guard.push(next_time);
            }
            Ok(())
        }
    }

    struct MockOpener {
        instance: Option<MockDemuxInstance>,
    }
    impl DemuxOpener for MockOpener {
        fn open(
            &mut self,
            _obj: &VlcObjectContext,
            _name: &str,
            mrl: &str,
            _stream: Box<dyn StreamHandle>,
            _es_out: &mut dyn EsOutPort,
        ) -> Option<Box<dyn DemuxInstance>> {
            assert_eq!(mrl, ADAPTIVE_DEMUX_MRL);
            self.instance.take().map(|d| Box::new(d) as Box<dyn DemuxInstance>)
        }
    }

    #[test]
    fn abstract_demuxer_defaults_and_return_codes() {
        let mut state = AbstractDemuxerState::new();
        assert!(!state.b_startsfromzero);
        assert!(state.b_reinitsonseek);
        assert!(!state.b_alwaysrestarts);
        assert!(state.b_candetectswitches);

        state.b_candetectswitches = false;
        state.b_alwaysrestarts = true;
        assert!(!state.b_candetectswitches);
        assert!(state.b_alwaysrestarts);

        assert_eq!(
            AbstractDemuxerState::return_code(VLC_DEMUXER_SUCCESS),
            DemuxStatus::Success
        );
        assert_eq!(
            AbstractDemuxerState::return_code(VLC_DEMUXER_EGENERIC),
            DemuxStatus::Eof
        );
        assert_eq!(
            AbstractDemuxerState::return_code(VLC_DEMUXER_EOF),
            DemuxStatus::Error
        );
        assert_eq!(
            AbstractDemuxerState::return_code(VLC_DEMUXER_BUFFERING),
            DemuxStatus::Error
        );
    }

    #[test]
    fn demuxer_format_flags_and_lifecycle() {
        let resets = Arc::new(Mutex::new(0));
        let pcrs = Arc::new(Mutex::new(Vec::new()));
        let next_times = Arc::new(Mutex::new(Vec::new()));

        let mut mp4 = Demuxer::new(
            VlcObjectContext::new("test"),
            "mp4",
            Box::new(MockEsOut {
                pcrs: Arc::clone(&pcrs),
            }),
            Box::new(MockSource {
                allow_stream: true,
                resets: Arc::clone(&resets),
            }),
            Box::new(MockOpener {
                instance: Some(MockDemuxInstance {
                    steps: vec![
                        VLC_DEMUXER_SUCCESS,
                        VLC_DEMUXER_SUCCESS,
                        VLC_DEMUXER_EGENERIC,
                    ],
                    length: Ok(vlc_tick_from_ms(1_000)),
                    next_times,
                    fail_next_time: false,
                }),
            }),
        );

        assert!(mp4.always_starts_from_zero());
        assert!(!mp4.bitstream_switch_compatible());
        assert!(mp4.needs_restart_on_seek());
        assert!(!mp4.needs_restart_on_each_segment());

        assert_eq!(mp4.demux(VLC_TICK_0), DemuxStatus::Eof);
        assert!(mp4.demux_instance_mut().is_none());
        assert!(mp4.create());
        assert!(mp4.has_demux());
        assert!(mp4.demux_instance_mut().is_some());
        assert!(!mp4.is_eof());

        assert_eq!(mp4.demux(VLC_TICK_0), DemuxStatus::Success);
        assert!(!mp4.is_eof());
        mp4.drain();

        mp4.destroy();
        assert!(!mp4.has_demux());
        assert!(mp4.demux_instance_mut().is_none());
        assert_eq!(*resets.lock().expect("lock"), 1);

        let aac = Demuxer::new(
            VlcObjectContext::new("test"),
            "aac",
            Box::new(MockEsOut { pcrs }),
            Box::new(MockSource {
                allow_stream: false,
                resets,
            }),
            Box::new(MockOpener { instance: None }),
        );
        assert!(!aac.always_starts_from_zero());
        assert!(!aac.bitstream_switch_compatible());
    }

    #[test]
    fn demuxer_create_failure_sets_eof_when_opener_fails() {
        let resets = Arc::new(Mutex::new(0));
        let pcrs = Arc::new(Mutex::new(Vec::new()));
        let mut ts = Demuxer::new(
            VlcObjectContext::new("test"),
            "ts",
            Box::new(MockEsOut { pcrs }),
            Box::new(MockSource {
                allow_stream: true,
                resets,
            }),
            Box::new(MockOpener { instance: None }),
        );

        assert!(ts.bitstream_switch_compatible());
        assert!(!ts.create());
        assert!(ts.is_eof());
        assert!(!ts.has_demux());
    }

    #[test]
    fn slave_demuxer_sets_next_demux_time_and_group_pcr() {
        let resets = Arc::new(Mutex::new(0));
        let pcrs = Arc::new(Mutex::new(Vec::new()));
        let next_times = Arc::new(Mutex::new(Vec::new()));

        let mut slave = SlaveDemuxer::new(
            VlcObjectContext::new("slave"),
            "mp4",
            Box::new(MockEsOut {
                pcrs: Arc::clone(&pcrs),
            }),
            Box::new(MockSource {
                allow_stream: true,
                resets,
            }),
            Box::new(MockOpener {
                instance: Some(MockDemuxInstance {
                    steps: vec![VLC_DEMUXER_SUCCESS],
                    length: Ok(vlc_tick_from_ms(5_000)),
                    next_times: Arc::clone(&next_times),
                    fail_next_time: false,
                }),
            }),
        );

        assert!(!slave.needs_restart_on_seek());
        assert!(!slave.always_starts_from_zero());
        assert_eq!(slave.length(), VLC_TICK_INVALID);

        assert!(slave.create());
        assert_eq!(slave.length(), vlc_tick_from_ms(5_000));

        let deadline = vlc_tick_from_ms(1_000);
        let expected_next = VLC_TICK_0 + deadline + vlc_tick_from_ms(SLAVE_DEMUX_INCREMENT_MS);
        assert_eq!(slave.demux(deadline), DemuxStatus::Success);
        assert_eq!(*next_times.lock().expect("lock"), vec![expected_next]);
        assert_eq!(*pcrs.lock().expect("lock"), vec![(0, expected_next)]);
    }
}
