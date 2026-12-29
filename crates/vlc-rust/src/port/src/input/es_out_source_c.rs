//! Pure-Rust port of `videolan/vlc` `src/input/es_out_source.c` (`Es Out Source` handle).
//!
//! Upstream provenance:
//! - File: `src/input/es_out_source.c` (and associated interfaces from `src/input/es_out.h` /
//!   `include/vlc_es_out.h`)
//! - Copyright (C) 2020 VLC authors, VideoLAN and Videolabs SAS
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! An [`EsOutSource`] wraps a parent [`VlcInputEsOut`] together with a specific [`InputSource`]
//! handle. Calls arriving on the source's [`EsOut`] or [`VlcInputEsOut`] interface without an
//! explicit `InputSource` (mirroring `in == NULL` in C) are forwarded to `parent_out` with this
//! wrapper's bound [`InputSource`] injected.

use std::sync::Arc;

use crate::prelude::*;

/// First query identifier reserved for private `vlc_input_es_out` controls
/// (`ES_OUT_PRIVATE_START` in `include/vlc_es_out.h`).
pub const ES_OUT_PRIVATE_START: i32 = 0x1_0000;

/// Opaque elementary-stream identifier returned by [`EsOut::add`] (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct EsOutId(pub u64);

/// Elementary-stream selection mode (`enum es_out_mode_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsOutMode {
    /// Do not select any elementary stream (`ES_OUT_MODE_NONE`).
    #[default]
    None,
    /// Select all elementary streams, e.g. for stream output (`ES_OUT_MODE_ALL`).
    All,
    /// Automatically select best audio/video/SPU tracks (`ES_OUT_MODE_AUTO`).
    Auto,
    /// Select programs specified via `--programs` (`ES_OUT_MODE_PARTIAL`).
    Partial,
    /// Mark the `es_out` as dead (`ES_OUT_MODE_END`).
    End,
}

/// Elementary-stream selection policy in auto mode (`enum es_out_policy_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsOutPolicy {
    /// Enforces single ES selection per category (`ES_OUT_ES_POLICY_EXCLUSIVE`).
    #[default]
    Exclusive = 0,
    /// Allows multiple ES per category (`ES_OUT_ES_POLICY_SIMULTANEOUS`).
    Simultaneous = 1,
    /// Exclusive by default, simultaneous if requested (`ES_OUT_ES_POLICY_AUTO`).
    Auto = 2,
}

/// Elementary-stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub bitrate: u32,
    pub language: Option<String>,
    pub description: Option<String>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VlcFourcc::default(),
            id: -1,
            group: 0,
            priority: 0,
            bitrate: 0,
            language: None,
            description: None,
        }
    }
}

impl EsFormat {
    /// Creates a new [`EsFormat`] with the given stream category and FourCC codec.
    pub fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            ..Self::default()
        }
    }
}

/// Input demux source descriptor bound to an [`EsOutSource`] (`input_source_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputSource {
    pub id: u64,
    pub mrl: String,
    pub auto_selected: bool,
    pub meta: VlcMeta,
}

impl InputSource {
    /// Creates a new [`InputSource`] with a unique identifier and MRL.
    pub fn new(id: u64, mrl: impl Into<String>) -> Self {
        Self {
            id,
            mrl: mrl.into(),
            auto_selected: false,
            meta: VlcMeta::new(),
        }
    }
}

/// Standard `es_out` control queries (`enum es_out_query_e`).
#[derive(Debug, Clone, PartialEq)]
pub enum EsOutQuery {
    SetEs(EsOutId),
    UnsetEs(EsOutId),
    RestartEs(EsOutId),
    SetEsDefault(EsOutId),
    SetEsState { id: EsOutId, enabled: bool },
    GetEsState { id: EsOutId },
    SetEsCatPolicy { cat: EsCategory, policy: EsOutPolicy },
    SetGroup(i32),
    SetPcr(VlcTick),
    SetGroupPcr { group: i32, pcr: VlcTick },
    ResetPcr,
    SetEsFmt { id: EsOutId, fmt: Box<EsFormat> },
    SetNextDisplayTime(VlcTick),
    SetGroupMeta { group: i32, meta: VlcMeta },
    DelGroup(i32),
    SetEsScrambledState { group: i32, id: EsOutId },
    Drain,
    IsEmpty,
    SetMeta(VlcMeta),
    Custom { query: i32, arg: VlcValue },
}

/// Private `vlc_input_es_out` control queries (`enum es_out_query_private_e`).
#[derive(Debug, Clone, PartialEq)]
pub enum EsOutPrivQuery {
    SetMode(EsOutMode),
    SetEs(EsOutId),
    UnsetEs(EsOutId),
    RestartEs(EsOutId),
    GetWakeUp,
    SetEsList {
        cat: EsCategory,
        ids: Vec<EsOutId>,
    },
    SetEsCatIds {
        cat: EsCategory,
        str_ids: String,
    },
    StopAllEs,
    StartAllEs(Vec<EsOutId>),
    GetBuffering,
    SetEsDelay {
        id: EsOutId,
        delay: VlcTick,
    },
    SetDelay {
        cat: EsCategory,
        delay: VlcTick,
    },
    SetRecordState {
        record: bool,
        dir_path: Option<String>,
    },
    SetPauseState {
        source_paused: bool,
        paused: bool,
        date: VlcTick,
    },
    SetRebufferState {
        rebuffering: bool,
        date: VlcTick,
    },
    SetRate {
        source_rate: f64,
        rate: f64,
    },
    ResetPcrFramePrev {
        buffering_duration: VlcTick,
    },
    SetFrameNext,
    SetFramePrevious,
    SetTimes {
        position: f64,
        time: VlcTick,
        normal_time: VlcTick,
        length: VlcTick,
        live: bool,
    },
    SetJitter {
        pts_delay: VlcTick,
        pts_jitter: VlcTick,
        cr_average: i32,
    },
    GetGroupForced,
    SetEos,
    FadeOut,
    SetVbiPage {
        id: EsOutId,
        page: u32,
    },
    SetVbiTransparency {
        id: EsOutId,
        enabled: bool,
    },
    Custom {
        query: i32,
        arg: VlcValue,
    },
}

/// Public elementary-stream output interface (`es_out_t` + `struct es_out_callbacks`).
pub trait EsOut {
    /// Registers a new elementary stream with optional source context (`es_out_callbacks.add`).
    fn add(&mut self, source: Option<&InputSource>, fmt: &EsFormat) -> VlcResult<EsOutId>;

    /// Sends a media frame/packet for an elementary stream (`es_out_callbacks.send`).
    fn send(&mut self, es: EsOutId, frame: VlcFrame) -> VlcResult<()>;

    /// Removes a previously added elementary stream (`es_out_callbacks.del`).
    fn del(&mut self, es: EsOutId) -> VlcResult<()>;

    /// Executes a public `es_out` control query (`es_out_callbacks.control`).
    fn control(
        &mut self,
        source: Option<&InputSource>,
        query: EsOutQuery,
    ) -> VlcResult<VlcValue>;

    /// Releases resources associated with this `es_out` (`es_out_callbacks.destroy`).
    fn destroy(&mut self);
}

/// Extended input elementary-stream output interface (`struct vlc_input_es_out`).
pub trait VlcInputEsOut: EsOut {
    /// Executes a private `vlc_input_es_out` control query (`vlc_input_es_out_ops.priv_control`).
    fn priv_control(
        &mut self,
        source: Option<&InputSource>,
        query: EsOutPrivQuery,
    ) -> VlcResult<VlcValue>;
}

impl<T: EsOut + ?Sized> EsOut for Box<T> {
    fn add(&mut self, source: Option<&InputSource>, fmt: &EsFormat) -> VlcResult<EsOutId> {
        (**self).add(source, fmt)
    }

    fn send(&mut self, es: EsOutId, frame: VlcFrame) -> VlcResult<()> {
        (**self).send(es, frame)
    }

    fn del(&mut self, es: EsOutId) -> VlcResult<()> {
        (**self).del(es)
    }

    fn control(
        &mut self,
        source: Option<&InputSource>,
        query: EsOutQuery,
    ) -> VlcResult<VlcValue> {
        (**self).control(source, query)
    }

    fn destroy(&mut self) {
        (**self).destroy();
    }
}

impl<T: VlcInputEsOut + ?Sized> VlcInputEsOut for Box<T> {
    fn priv_control(
        &mut self,
        source: Option<&InputSource>,
        query: EsOutPrivQuery,
    ) -> VlcResult<VlcValue> {
        (**self).priv_control(source, query)
    }
}

/// Per-source `vlc_input_es_out` proxy (`struct es_out_source` in `src/input/es_out_source.c`).
///
/// Binds an [`InputSource`] to a parent [`VlcInputEsOut`] so that `add`, `control`, and
/// `priv_control` calls made without a source (`source == None`, matching `in == NULL` in C)
/// automatically inject `self.source` when forwarding to `parent_out`.
#[derive(Debug)]
pub struct EsOutSource<P> {
    source: Arc<InputSource>,
    parent_out: P,
    destroyed: bool,
}

impl<P: VlcInputEsOut> EsOutSource<P> {
    /// Constructs a new [`EsOutSource`] wrapping `parent_out` and binding `source`
    /// (`input_EsOutSourceNew`).
    pub fn new(parent_out: P, source: Arc<InputSource>) -> Self {
        Self {
            source,
            parent_out,
            destroyed: false,
        }
    }

    /// Returns the bound [`InputSource`] (`sys->in`).
    pub fn source(&self) -> &InputSource {
        &self.source
    }

    /// Returns a shared handle to the bound [`InputSource`].
    pub fn source_arc(&self) -> &Arc<InputSource> {
        &self.source
    }

    /// Returns a reference to the parent [`VlcInputEsOut`] (`sys->parent_out`).
    pub fn parent_out(&self) -> &P {
        &self.parent_out
    }

    /// Returns a mutable reference to the parent [`VlcInputEsOut`] (`sys->parent_out`).
    pub fn parent_out_mut(&mut self) -> &mut P {
        &mut self.parent_out
    }

    /// Returns `true` if [`EsOut::destroy`] has been called on this handle.
    pub fn is_destroyed(&self) -> bool {
        self.destroyed
    }

    /// Consumes this wrapper and returns the underlying parent [`VlcInputEsOut`].
    pub fn into_parent(self) -> P {
        self.parent_out
    }

    fn ensure_alive(&self) -> VlcResult<()> {
        if self.destroyed {
            Err(VlcError::NoObj)
        } else {
            Ok(())
        }
    }
}

/// Creates a new per-source `vlc_input_es_out` handle (`input_EsOutSourceNew` in
/// `src/input/es_out_source.c`).
pub fn input_es_out_source_new<P: VlcInputEsOut>(
    parent_out: P,
    source: Arc<InputSource>,
) -> EsOutSource<P> {
    EsOutSource::new(parent_out, source)
}

impl<P: VlcInputEsOut> EsOut for EsOutSource<P> {
    /// Port of `EsOutSourceAdd`: requires `source.is_none()` (mirroring `assert(in == NULL)`)
    /// and forwards to `parent_out.add(Some(&self.source), fmt)`.
    fn add(&mut self, source: Option<&InputSource>, fmt: &EsFormat) -> VlcResult<EsOutId> {
        self.ensure_alive()?;
        if source.is_some() {
            return Err(VlcError::InvalidArg(
                "EsOutSource::add requires source to be None".into(),
            ));
        }
        self.parent_out.add(Some(&self.source), fmt)
    }

    /// Port of `EsOutSourceSend`: forwards to `parent_out.send(es, frame)`.
    fn send(&mut self, es: EsOutId, frame: VlcFrame) -> VlcResult<()> {
        self.ensure_alive()?;
        self.parent_out.send(es, frame)
    }

    /// Port of `EsOutSourceDel`: forwards to `parent_out.del(es)`.
    fn del(&mut self, es: EsOutId) -> VlcResult<()> {
        self.ensure_alive()?;
        self.parent_out.del(es)
    }

    /// Port of `EsOutSourceControl`: requires `source.is_none()` (mirroring `assert(in == NULL)`)
    /// and forwards to `parent_out.control(Some(&self.source), query)`.
    fn control(
        &mut self,
        source: Option<&InputSource>,
        query: EsOutQuery,
    ) -> VlcResult<VlcValue> {
        self.ensure_alive()?;
        if source.is_some() {
            return Err(VlcError::InvalidArg(
                "EsOutSource::control requires source to be None".into(),
            ));
        }
        self.parent_out.control(Some(&self.source), query)
    }

    /// Port of `EsOutSourceDestroy`: marks this source wrapper as destroyed.
    fn destroy(&mut self) {
        self.destroyed = true;
    }
}

impl<P: VlcInputEsOut> VlcInputEsOut for EsOutSource<P> {
    /// Port of `EsOutSourcePrivControl`: requires `source.is_none()` (mirroring
    /// `assert(in == NULL)`) and forwards to `parent_out.priv_control(Some(&self.source), query)`.
    fn priv_control(
        &mut self,
        source: Option<&InputSource>,
        query: EsOutPrivQuery,
    ) -> VlcResult<VlcValue> {
        self.ensure_alive()?;
        if source.is_some() {
            return Err(VlcError::InvalidArg(
                "EsOutSource::priv_control requires source to be None".into(),
            ));
        }
        self.parent_out.priv_control(Some(&self.source), query)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockParentEsOut {
        next_id: u64,
        added: Vec<(Option<u64>, EsFormat)>,
        sent: Vec<(EsOutId, VlcFrame)>,
        deleted: Vec<EsOutId>,
        controls: Vec<(Option<u64>, EsOutQuery)>,
        priv_controls: Vec<(Option<u64>, EsOutPrivQuery)>,
        parent_destroyed: bool,
    }

    impl EsOut for MockParentEsOut {
        fn add(&mut self, source: Option<&InputSource>, fmt: &EsFormat) -> VlcResult<EsOutId> {
            self.next_id += 1;
            let id = EsOutId(self.next_id);
            self.added.push((source.map(|s| s.id), fmt.clone()));
            Ok(id)
        }

        fn send(&mut self, es: EsOutId, frame: VlcFrame) -> VlcResult<()> {
            self.sent.push((es, frame));
            Ok(())
        }

        fn del(&mut self, es: EsOutId) -> VlcResult<()> {
            self.deleted.push(es);
            Ok(())
        }

        fn control(
            &mut self,
            source: Option<&InputSource>,
            query: EsOutQuery,
        ) -> VlcResult<VlcValue> {
            let reply = match &query {
                EsOutQuery::IsEmpty => VlcValue::Bool(self.sent.is_empty()),
                _ => VlcValue::Void,
            };
            self.controls.push((source.map(|s| s.id), query));
            Ok(reply)
        }

        fn destroy(&mut self) {
            self.parent_destroyed = true;
        }
    }

    impl VlcInputEsOut for MockParentEsOut {
        fn priv_control(
            &mut self,
            source: Option<&InputSource>,
            query: EsOutPrivQuery,
        ) -> VlcResult<VlcValue> {
            let reply = match &query {
                EsOutPrivQuery::GetWakeUp => VlcValue::Int(vlc_tick_from_ms(250)),
                EsOutPrivQuery::GetBuffering => VlcValue::Bool(false),
                _ => VlcValue::Void,
            };
            self.priv_controls.push((source.map(|s| s.id), query));
            Ok(reply)
        }
    }

    #[test]
    fn source_binds_input_source_on_add_and_forwards_send_del() {
        let src = Arc::new(InputSource::new(42, "file:///movie.mkv"));
        let mut out = input_es_out_source_new(MockParentEsOut::default(), Arc::clone(&src));

        let fmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        let id = out.add(None, &fmt).expect("add should succeed");
        assert_eq!(id, EsOutId(1));

        let mut frame = VlcFrame::new(vec![0x00, 0x00, 0x01, 0x65]);
        frame.pts = VLC_TICK_0 + vlc_tick_from_sec(1);
        out.send(id, frame.clone()).expect("send should succeed");
        out.del(id).expect("del should succeed");

        let parent = out.parent_out();
        assert_eq!(parent.added, vec![(Some(42), fmt)]);
        assert_eq!(parent.sent, vec![(id, frame)]);
        assert_eq!(parent.deleted, vec![id]);
    }

    #[test]
    fn source_rejects_explicit_input_source_on_add_and_controls() {
        let bound = Arc::new(InputSource::new(7, "file:///main.mp4"));
        let other = InputSource::new(99, "file:///other.mp4");
        let mut out = input_es_out_source_new(MockParentEsOut::default(), bound);

        let fmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        assert!(matches!(
            out.add(Some(&other), &fmt),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            out.control(Some(&other), EsOutQuery::ResetPcr),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            out.priv_control(Some(&other), EsOutPrivQuery::SetMode(EsOutMode::Auto)),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(out.parent_out().added.is_empty());
        assert!(out.parent_out().controls.is_empty());
        assert!(out.parent_out().priv_controls.is_empty());
    }

    #[test]
    fn source_forwards_control_and_priv_control_with_bound_source() {
        let src = Arc::new(InputSource::new(11, "srt://example.invalid:9000"));
        let mut out = input_es_out_source_new(MockParentEsOut::default(), src);

        let empty = out
            .control(None, EsOutQuery::IsEmpty)
            .expect("control should succeed");
        assert_eq!(empty, VlcValue::Bool(true));

        let pcr = vlc_tick_from_ms(1_500);
        out.control(None, EsOutQuery::SetPcr(pcr))
            .expect("set pcr should succeed");

        let wakeup = out
            .priv_control(None, EsOutPrivQuery::GetWakeUp)
            .expect("priv_control should succeed");
        assert_eq!(wakeup, VlcValue::Int(vlc_tick_from_ms(250)));

        out.priv_control(None, EsOutPrivQuery::SetMode(EsOutMode::Auto))
            .expect("set mode should succeed");

        let parent = out.parent_out();
        assert_eq!(parent.controls.len(), 2);
        assert_eq!(parent.controls[0].0, Some(11));
        assert_eq!(parent.controls[1], (Some(11), EsOutQuery::SetPcr(pcr)));
        assert_eq!(parent.priv_controls.len(), 2);
        assert_eq!(parent.priv_controls[0].0, Some(11));
        assert_eq!(
            parent.priv_controls[1],
            (Some(11), EsOutPrivQuery::SetMode(EsOutMode::Auto))
        );
    }

    #[test]
    fn source_destroy_marks_destroyed_without_destroying_parent() {
        let src = Arc::new(InputSource::new(5, "file:///sub.srt"));
        let mut out = input_es_out_source_new(MockParentEsOut::default(), src);

        assert!(!out.is_destroyed());
        out.destroy();
        assert!(out.is_destroyed());
        assert!(!out.parent_out().parent_destroyed);

        let fmt = EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"subt"));
        assert_eq!(out.add(None, &fmt), Err(VlcError::NoObj));
        assert_eq!(
            out.send(EsOutId(1), VlcFrame::new(vec![1, 2, 3])),
            Err(VlcError::NoObj)
        );
        assert_eq!(out.del(EsOutId(1)), Err(VlcError::NoObj));
        assert_eq!(out.control(None, EsOutQuery::Drain), Err(VlcError::NoObj));
        assert_eq!(
            out.priv_control(None, EsOutPrivQuery::SetEos),
            Err(VlcError::NoObj)
        );
    }
}
