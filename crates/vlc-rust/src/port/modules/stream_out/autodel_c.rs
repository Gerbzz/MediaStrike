//! Pure-Rust port of `videolan/vlc` `modules/stream_out/autodel.c`.
//!
//! Original C header & provenance:
//! - File: `modules/stream_out/autodel.c` ("monitor mux inputs and automatically add/delete streams")
//! - Copyright (C) 2006 VLC authors and VideoLAN
//! - Author: Christophe Massiot `<massiot@via.ecp.fr>`
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! The `autodel` stream-output filter removes inactive or late audio/video
//! tracks relative to the PCR and defers adding elementary streams downstream
//! until they receive at least one frame.

use std::collections::BTreeMap;

use crate::prelude::*;

/// Configuration option prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-autodel-";

/// Short option name for the drop delay parameter.
pub const DROP_DELAY_OPTION: &str = "drop-delay";

/// Full VLC variable name (`SOUT_CFG_PREFIX "drop-delay"`).
pub const DROP_DELAY_VAR: &str = "sout-autodel-drop-delay";

/// Module short name (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Autodel";

/// Module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Automatically add/delete input streams";

/// Module capability (`set_capability`).
pub const MODULE_CAPABILITY: &str = "sout filter";

/// Module capability priority (`set_capability` score).
pub const MODULE_SCORE: i32 = 50;

/// Module shortcut (`add_shortcut`).
pub const MODULE_SHORTCUT: &str = "autodel";

/// Option label (`DROP_DELAY_TEXT`).
pub const DROP_DELAY_TEXT: &str = "Delay (ms) before track deletion";

/// Option help description (`DROP_DELAY_LONGTEXT`).
pub const DROP_DELAY_LONGTEXT: &str = "Specify a delay (ms) applied to incoming frame timestamps \
    when we choose whether they should be dropped or not. Tweak this parameter if you believe \
    your tracks are deleted too early.";

/// Elementary stream descriptor mirroring the fields of `es_format_t`
/// inspected and forwarded by `autodel.c`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    /// Stream identifier (`i_id`).
    pub id: i32,
    /// Elementary stream category (`i_cat`).
    pub cat: EsCategory,
    /// Codec fourcc (`i_codec`).
    pub codec: VlcFourcc,
    /// ES group (`i_group`).
    pub group: i32,
    /// ES priority (`i_priority`).
    pub priority: i32,
    /// Optional ISO language string (`psz_language`).
    pub language: Option<String>,
    /// Optional human-readable description (`psz_description`).
    pub description: Option<String>,
}

impl EsFormat {
    /// Creates a minimal `EsFormat` with the given identifier, category, and codec.
    pub fn new(id: i32, cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            id,
            cat,
            codec,
            group: 0,
            priority: 0,
            language: None,
            description: None,
        }
    }
}

/// Opaque handle returned by [`AutodelStream::add`] representing a tracked ES
/// (`sout_stream_id_sys_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct TrackHandle(u64);

impl TrackHandle {
    /// Returns the raw numeric handle value.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Downstream `sout_stream_t` operations invoked by `autodel.c`
/// (`sout_StreamIdAdd`, `sout_StreamIdDel`, `sout_StreamIdSend`, `sout_StreamSetPCR`).
pub trait SoutStreamBackend {
    /// Downstream stream-ID handle type.
    type Id: Copy + Eq;

    /// Adds a new elementary stream to the next filter/muxer in the chain.
    /// Returning `None` signals downstream creation failure.
    fn add_id(&mut self, fmt: &EsFormat, es_id: Option<&str>) -> Option<Self::Id>;

    /// Removes a previously added elementary stream from downstream.
    fn del_id(&mut self, id: Self::Id);

    /// Sends a frame/buffer to the downstream elementary stream.
    fn send(&mut self, id: Self::Id, frame: VlcFrame) -> VlcResult<()>;

    /// Forwards the current Program Clock Reference (PCR) downstream.
    fn set_pcr(&mut self, pcr: VlcTick);
}

/// Configuration for [`AutodelStream`], matching `sout-autodel-drop-delay`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AutodelConfig {
    /// Delay in milliseconds before an inactive audio/video track is deleted.
    pub drop_delay_ms: i64,
}

impl AutodelConfig {
    /// Creates a new configuration with the specified `drop-delay` in milliseconds.
    pub const fn new(drop_delay_ms: i64) -> Self {
        Self { drop_delay_ms }
    }

    /// Parses module options (`drop-delay` or `sout-autodel-drop-delay`),
    /// mirroring `config_ChainParse` + `var_GetInteger` in `Open()`.
    pub fn from_options<'a>(
        options: impl IntoIterator<Item = (&'a str, &'a VlcValue)>,
    ) -> VlcResult<Self> {
        let mut cfg = Self::default();
        for (key, value) in options {
            if key == DROP_DELAY_OPTION || key == DROP_DELAY_VAR {
                match value {
                    VlcValue::Int(ms) => cfg.drop_delay_ms = *ms,
                    _ => return Err(VlcError::BadVar),
                }
            }
        }
        Ok(cfg)
    }
}

/// Per-track state corresponding to `struct sout_stream_id_sys_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackState<Id> {
    /// Handle identifying this track within [`AutodelStream`].
    pub handle: TrackHandle,
    /// Active downstream stream identifier (`id`), if currently added.
    pub downstream_id: Option<Id>,
    /// Copied elementary stream format (`fmt`).
    pub fmt: EsFormat,
    /// Optional elementary stream identifier string (`es_id`).
    pub es_id: Option<String>,
    /// Timestamp of the last forwarded packet (`i_last`).
    pub last: VlcTick,
    /// Whether downstream creation previously failed (`b_error`).
    pub error: bool,
}

/// Stream-output filter state corresponding to `sout_stream_sys_t`.
#[derive(Debug, Clone)]
pub struct AutodelStream<Id> {
    last_pcr: VlcTick,
    drop_delay: VlcTick,
    next_handle: u64,
    ids: BTreeMap<TrackHandle, TrackState<Id>>,
    errors: Vec<String>,
}

impl<Id: Copy + Eq> AutodelStream<Id> {
    /// Initializes an `autodel` stream filter (`Open`).
    pub fn open(config: AutodelConfig) -> Self {
        Self {
            last_pcr: VLC_TICK_INVALID,
            drop_delay: vlc_tick_from_ms(config.drop_delay_ms),
            next_handle: 1,
            ids: BTreeMap::new(),
            errors: Vec::new(),
        }
    }

    /// Registers a new elementary stream (`Add`).
    ///
    /// Note that downstream creation is deferred until [`Self::send`] receives
    /// at least one frame for this track.
    pub fn add(&mut self, fmt: EsFormat, es_id: Option<String>) -> TrackHandle {
        let handle = TrackHandle(self.next_handle);
        self.next_handle = self.next_handle.saturating_add(1);

        let track = TrackState {
            handle,
            downstream_id: None,
            fmt,
            es_id,
            last: VLC_TICK_INVALID,
            error: false,
        };
        self.ids.insert(handle, track);
        handle
    }

    /// Removes a tracked elementary stream (`Del`), deleting its downstream ID
    /// first if it is currently active.
    pub fn del<B: SoutStreamBackend<Id = Id>>(
        &mut self,
        downstream: &mut B,
        handle: TrackHandle,
    ) -> VlcResult<()> {
        let track = self
            .ids
            .remove(&handle)
            .ok_or_else(|| VlcError::NotFound(format!("unknown track handle {}", handle.0)))?;

        if let Some(id) = track.downstream_id {
            downstream.del_id(id);
        }
        Ok(())
    }

    /// Processes an incoming frame for `handle` (`Send`).
    ///
    /// 1. Updates `i_last` from `frame.dts` (or `last_pcr` if `dts == VLC_TICK_INVALID`).
    /// 2. Lazily creates the downstream stream ID on first frame unless `b_error` is set.
    /// 3. Forwards the frame downstream when `!b_error` (otherwise drops/releases it).
    /// 4. Scans all tracked streams and deletes downstream IDs for active `Video` or
    ///    `Audio` tracks whose `i_last + drop_delay < last_pcr`.
    pub fn send<B: SoutStreamBackend<Id = Id>>(
        &mut self,
        downstream: &mut B,
        handle: TrackHandle,
        frame: VlcFrame,
    ) -> VlcResult<()> {
        let last_pcr = self.last_pcr;
        let (downstream_id, error_msg) = {
            let track = self
                .ids
                .get_mut(&handle)
                .ok_or_else(|| VlcError::NotFound(format!("unknown track handle {}", handle.0)))?;

            track.last = if frame.dts != VLC_TICK_INVALID {
                frame.dts
            } else {
                last_pcr
            };

            let mut msg = None;
            if track.downstream_id.is_none() && !track.error {
                match downstream.add_id(&track.fmt, track.es_id.as_deref()) {
                    Some(id) => track.downstream_id = Some(id),
                    None => {
                        track.error = true;
                        msg = Some(format!("couldn't create chain for id {}", track.fmt.id));
                    }
                }
            }

            let target = if !track.error { track.downstream_id } else { None };
            (target, msg)
        };

        if let Some(msg) = error_msg {
            self.errors.push(msg);
        }

        if let Some(id) = downstream_id {
            // Mirrors `sout_StreamIdSend` in `autodel.c` (frame is consumed whether or not downstream errors).
            let _ = downstream.send(id, frame);
        } else {
            // Mirrors `block_ChainRelease(p_buffer)` when `b_error` is true.
            drop(frame);
        }

        for track in self.ids.values_mut() {
            if let Some(id) = track.downstream_id
                && (track.fmt.cat == EsCategory::Video || track.fmt.cat == EsCategory::Audio)
                && track.last.saturating_add(self.drop_delay) < self.last_pcr
            {
                downstream.del_id(id);
                track.downstream_id = None;
            }
        }

        Ok(())
    }

    /// Updates the current PCR and forwards it downstream (`SetPCR`).
    pub fn set_pcr<B: SoutStreamBackend<Id = Id>>(
        &mut self,
        downstream: &mut B,
        pcr: VlcTick,
    ) {
        self.last_pcr = pcr;
        downstream.set_pcr(pcr);
    }

    /// Returns the most recently observed PCR timestamp.
    pub const fn last_pcr(&self) -> VlcTick {
        self.last_pcr
    }

    /// Returns the configured drop delay in `VlcTick` units.
    pub const fn drop_delay(&self) -> VlcTick {
        self.drop_delay
    }

    /// Returns the state for a tracked stream, if present.
    pub fn track(&self, handle: TrackHandle) -> Option<&TrackState<Id>> {
        self.ids.get(&handle)
    }

    /// Returns the total number of registered tracks (active or dormant).
    pub fn track_count(&self) -> usize {
        self.ids.len()
    }

    /// Returns the number of tracks currently instantiated downstream.
    pub fn active_track_count(&self) -> usize {
        self.ids
            .values()
            .filter(|t| t.downstream_id.is_some())
            .count()
    }

    /// Returns any chain-creation error messages recorded by `Send`.
    pub fn errors(&self) -> &[String] {
        &self.errors
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockBackend {
        next_id: usize,
        fail_for_es_id: Option<i32>,
        added: Vec<(usize, i32, Option<String>)>,
        deleted: Vec<usize>,
        sent: Vec<(usize, VlcTick)>,
        pcrs: Vec<VlcTick>,
    }

    impl SoutStreamBackend for MockBackend {
        type Id = usize;

        fn add_id(&mut self, fmt: &EsFormat, es_id: Option<&str>) -> Option<Self::Id> {
            if self.fail_for_es_id == Some(fmt.id) {
                return None;
            }
            self.next_id += 1;
            let id = self.next_id;
            self.added.push((id, fmt.id, es_id.map(str::to_owned)));
            Some(id)
        }

        fn del_id(&mut self, id: Self::Id) {
            self.deleted.push(id);
        }

        fn send(&mut self, id: Self::Id, frame: VlcFrame) -> VlcResult<()> {
            self.sent.push((id, frame.dts));
            Ok(())
        }

        fn set_pcr(&mut self, pcr: VlcTick) {
            self.pcrs.push(pcr);
        }
    }

    #[test]
    fn defers_downstream_add_until_first_frame_and_uses_pcr_fallback() {
        let mut backend = MockBackend::default();
        let mut autodel = AutodelStream::open(AutodelConfig::new(0));

        let video_fmt = EsFormat::new(1, EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        let handle = autodel.add(video_fmt, Some("video/0".to_string()));

        assert!(backend.added.is_empty());
        assert_eq!(autodel.active_track_count(), 0);

        let pcr = VLC_TICK_0 + vlc_tick_from_ms(100);
        autodel.set_pcr(&mut backend, pcr);
        assert_eq!(backend.pcrs, vec![pcr]);

        // Frame with invalid DTS should fall back to `last_pcr`.
        let frame = VlcFrame::new(vec![0xAA, 0xBB]);
        autodel.send(&mut backend, handle, frame).unwrap();

        assert_eq!(backend.added, vec![(1, 1, Some("video/0".to_string()))]);
        assert_eq!(backend.sent, vec![(1, VLC_TICK_INVALID)]);
        assert_eq!(autodel.track(handle).unwrap().last, pcr);
        assert_eq!(autodel.active_track_count(), 1);
    }

    #[test]
    fn deletes_late_audio_video_tracks_but_keeps_spu_and_readds_on_new_frame() {
        let mut backend = MockBackend::default();
        let cfg = AutodelConfig::from_options([(DROP_DELAY_VAR, &VlcValue::Int(50))]).unwrap();
        let mut autodel = AutodelStream::open(cfg);
        assert_eq!(autodel.drop_delay(), vlc_tick_from_ms(50));

        let video = autodel.add(
            EsFormat::new(1, EsCategory::Video, VlcFourcc::from_bytes(*b"mp4v")),
            None,
        );
        let spu = autodel.add(
            EsFormat::new(2, EsCategory::Spu, VlcFourcc::from_bytes(*b"subt")),
            None,
        );
        let audio = autodel.add(
            EsFormat::new(3, EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a")),
            None,
        );

        let t0 = VLC_TICK_0 + vlc_tick_from_ms(100);
        autodel.set_pcr(&mut backend, t0);

        let mut f_vid = VlcFrame::new(vec![1]);
        f_vid.dts = t0;
        autodel.send(&mut backend, video, f_vid).unwrap();

        let mut f_spu = VlcFrame::new(vec![2]);
        f_spu.dts = t0;
        autodel.send(&mut backend, spu, f_spu).unwrap();

        // Advance PCR beyond t0 + 50ms and send on audio track to trigger sweep.
        let t1 = t0 + vlc_tick_from_ms(60);
        autodel.set_pcr(&mut backend, t1);
        let mut f_aud = VlcFrame::new(vec![3]);
        f_aud.dts = t1;
        autodel.send(&mut backend, audio, f_aud).unwrap();

        // Video (id 1) expired (100 + 50 < 160), SPU (id 2) must remain active.
        assert_eq!(backend.deleted, vec![1]);
        assert!(autodel.track(video).unwrap().downstream_id.is_none());
        assert_eq!(autodel.track(spu).unwrap().downstream_id, Some(2));
        assert_eq!(autodel.track(audio).unwrap().downstream_id, Some(3));

        // Sending a fresh frame on video re-creates its downstream ID.
        let mut f_vid2 = VlcFrame::new(vec![4]);
        f_vid2.dts = t1;
        autodel.send(&mut backend, video, f_vid2).unwrap();
        assert_eq!(autodel.track(video).unwrap().downstream_id, Some(4));

        // Explicit Del cleans up active downstream stream and removes track.
        autodel.del(&mut backend, spu).unwrap();
        assert_eq!(backend.deleted, vec![1, 2]);
        assert_eq!(autodel.track_count(), 2);
    }

    #[test]
    fn latches_downstream_add_error_and_drops_subsequent_frames() {
        let mut backend = MockBackend {
            fail_for_es_id: Some(99),
            ..MockBackend::default()
        };
        let mut autodel = AutodelStream::open(AutodelConfig::default());
        let bad_track = autodel.add(
            EsFormat::new(99, EsCategory::Audio, VlcFourcc::from_bytes(*b"s16l")),
            None,
        );

        let mut f1 = VlcFrame::new(vec![0; 4]);
        f1.dts = VLC_TICK_0 + 1000;
        autodel.send(&mut backend, bad_track, f1).unwrap();

        let track_state = autodel.track(bad_track).unwrap();
        assert!(track_state.error);
        assert!(track_state.downstream_id.is_none());
        assert_eq!(autodel.errors(), &["couldn't create chain for id 99"]);

        // Subsequent frames must not retry add_id or forward to backend.
        backend.fail_for_es_id = None;
        let mut f2 = VlcFrame::new(vec![1; 4]);
        f2.dts = VLC_TICK_0 + 2000;
        autodel.send(&mut backend, bad_track, f2).unwrap();

        assert!(backend.added.is_empty());
        assert!(backend.sent.is_empty());

        // Del on errored track does not call del_id.
        autodel.del(&mut backend, bad_track).unwrap();
        assert!(backend.deleted.is_empty());
    }

    #[test]
    fn rejects_wrong_option_type_for_drop_delay() {
        let res = AutodelConfig::from_options([(
            DROP_DELAY_OPTION,
            &VlcValue::String("not-an-int".to_string()),
        )]);
        assert_eq!(res, Err(VlcError::BadVar));
    }
}
