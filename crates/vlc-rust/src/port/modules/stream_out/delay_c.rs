//! Pure-Rust port of `videolan/vlc` `modules/stream_out/delay.c`.
//!
//! Original C header & provenance:
//! - File: `modules/stream_out/delay.c` ("delay a stream")
//! - Copyright (C) 2009-2011 VLC authors and VideoLAN
//! - Author: Christophe Massiot `<massiot@via.ecp.fr>`
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! The `delay` stream-output filter shifts timestamps (`pts` and `dts`) for a
//! selected elementary stream ID. Positive delays are added directly to the
//! selected ES, whereas negative delays (advances) are applied as a positive
//! offset to all *other* elementary streams to avoid negative timestamps.

use crate::prelude::*;

/// Configuration option prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-delay-";

/// Short option name for the elementary stream ID parameter.
pub const ID_OPTION: &str = "id";

/// Full VLC variable name for the ES ID (`SOUT_CFG_PREFIX "id"`).
pub const ID_VAR: &str = "sout-delay-id";

/// Short option name for the delay parameter (in milliseconds).
pub const DELAY_OPTION: &str = "delay";

/// Full VLC variable name for the delay (`SOUT_CFG_PREFIX "delay"`).
pub const DELAY_VAR: &str = "sout-delay-delay";

/// Accepted `sout` option names (`ppsz_sout_options`).
pub const SOUT_OPTIONS: &[&str] = &[ID_OPTION, DELAY_OPTION];

/// Module short name (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Delay";

/// Module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Delay a stream";

/// Module capability (`set_capability`).
pub const MODULE_CAPABILITY: &str = "sout filter";

/// Module capability priority (`set_capability` score).
pub const MODULE_SCORE: i32 = 50;

/// Module shortcut (`add_shortcut`).
pub const MODULE_SHORTCUT: &str = "delay";

/// Option label (`ID_TEXT`).
pub const ID_TEXT: &str = "Elementary Stream ID";

/// Option help description (`ID_LONGTEXT`).
pub const ID_LONGTEXT: &str = "Specify an identifier integer for this elementary stream";

/// Option label (`DELAY_TEXT`).
pub const DELAY_TEXT: &str = "Delay of the ES (ms)";

/// Option help description (`DELAY_LONGTEXT`).
pub const DELAY_LONGTEXT: &str = "Specify a delay (in ms) for this elementary stream. \
    Positive means delay and negative means advance.";

/// Elementary stream descriptor mirroring the fields of `es_format_t`
/// inspected and forwarded by `delay.c`.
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

/// Downstream `sout_stream_t` operations invoked by `delay.c`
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

/// Configuration for [`DelayStream`], matching `sout-delay-id` and `sout-delay-delay`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DelayConfig {
    /// Target elementary stream identifier (`sout-delay-id`).
    pub id: i32,
    /// Delay in milliseconds (`sout-delay-delay`). Positive delays the selected
    /// stream; negative advances it by delaying all other streams.
    pub delay_ms: i64,
}

impl DelayConfig {
    /// Creates a new configuration with the specified ES `id` and `delay_ms`.
    pub const fn new(id: i32, delay_ms: i64) -> Self {
        Self { id, delay_ms }
    }

    /// Parses module options (`id`/`sout-delay-id` and `delay`/`sout-delay-delay`),
    /// mirroring `config_ChainParse` + `var_GetInteger` in `Open()`.
    pub fn from_options<'a>(
        options: impl IntoIterator<Item = (&'a str, &'a VlcValue)>,
    ) -> VlcResult<Self> {
        let mut cfg = Self::default();
        for (key, value) in options {
            if key == ID_OPTION || key == ID_VAR {
                match value {
                    VlcValue::Int(v) => {
                        cfg.id = i32::try_from(*v).map_err(|_| VlcError::BadVar)?;
                    }
                    _ => return Err(VlcError::BadVar),
                }
            } else if key == DELAY_OPTION || key == DELAY_VAR {
                match value {
                    VlcValue::Int(ms) => cfg.delay_ms = *ms,
                    _ => return Err(VlcError::BadVar),
                }
            }
        }
        Ok(cfg)
    }
}

/// Applies `delay` to a single frame's `dts` and `pts` when valid
/// (`!= VLC_TICK_INVALID`).
pub fn block_apply_delay(frame: &mut VlcFrame, delay: VlcTick) {
    if frame.dts != VLC_TICK_INVALID {
        frame.dts = frame.dts.saturating_add(delay);
    }
    if frame.pts != VLC_TICK_INVALID {
        frame.pts = frame.pts.saturating_add(delay);
    }
}

/// Applies `delay` to every frame in a chain, mirroring `block_ChainApplyDelay`.
pub fn block_chain_apply_delay(chain: &mut [VlcFrame], delay: VlcTick) {
    for frame in chain {
        block_apply_delay(frame, delay);
    }
}

/// Stream-output filter state corresponding to `sout_stream_sys_t`.
#[derive(Debug, Clone)]
pub struct DelayStream<Id> {
    id: Option<Id>,
    target_id: i32,
    delay: VlcTick,
    debug_log: Vec<String>,
}

impl<Id: Copy + Eq> DelayStream<Id> {
    /// Initializes a `delay` stream filter (`Open`).
    pub fn open(config: DelayConfig) -> Self {
        Self {
            id: None,
            target_id: config.id,
            delay: vlc_tick_from_ms(config.delay_ms),
            debug_log: Vec::new(),
        }
    }

    /// Registers a new elementary stream (`Add`).
    ///
    /// When `fmt.id` matches the configured `target_id`, records the downstream
    /// handle so `send` can identify the selected ES.
    pub fn add<B: SoutStreamBackend<Id = Id>>(
        &mut self,
        downstream: &mut B,
        fmt: &EsFormat,
        es_id: Option<&str>,
    ) -> Option<Id> {
        if fmt.id == self.target_id {
            self.debug_log
                .push(format!("delaying ID {} by {}", self.target_id, self.delay));
            self.id = downstream.add_id(fmt, es_id);
            return self.id;
        }

        downstream.add_id(fmt, es_id)
    }

    /// Removes a downstream elementary stream (`Del`), clearing the stored
    /// selected handle if it matches `id`.
    pub fn del<B: SoutStreamBackend<Id = Id>>(&mut self, downstream: &mut B, id: Id) {
        if self.id == Some(id) {
            self.id = None;
        }
        downstream.del_id(id);
    }

    /// Computes the timestamp offset applied to frames for `id` according to
    /// `delay.c` rules:
    /// - `delay < 0` and `Some(id) != self.id`: returns `-delay` (positive offset).
    /// - `delay > 0` and `Some(id) == self.id`: returns `delay`.
    /// - Otherwise: returns `0`.
    pub fn effective_delay_for(&self, id: Id) -> VlcTick {
        if self.delay < 0 && self.id != Some(id) {
            self.delay.saturating_neg()
        } else if self.delay > 0 && self.id == Some(id) {
            self.delay
        } else {
            0
        }
    }

    /// Delays `frame` if applicable and forwards it downstream (`Send`).
    ///
    /// Positive delay is added to the selected ES timestamps while negative
    /// delay is added to every other ES except the selected one, avoiding
    /// negative timestamps.
    pub fn send<B: SoutStreamBackend<Id = Id>>(
        &mut self,
        downstream: &mut B,
        id: Id,
        mut frame: VlcFrame,
    ) -> VlcResult<()> {
        let offset = self.effective_delay_for(id);
        if offset != 0 {
            block_apply_delay(&mut frame, offset);
        }
        downstream.send(id, frame)
    }

    /// Delays every frame in `chain` (`block_ChainApplyDelay`) and forwards each
    /// frame downstream (`Send`).
    pub fn send_chain<B: SoutStreamBackend<Id = Id>>(
        &mut self,
        downstream: &mut B,
        id: Id,
        mut chain: Vec<VlcFrame>,
    ) -> VlcResult<()> {
        let offset = self.effective_delay_for(id);
        if offset != 0 {
            block_chain_apply_delay(&mut chain, offset);
        }
        for frame in chain {
            downstream.send(id, frame)?;
        }
        Ok(())
    }

    /// Forwards the Program Clock Reference downstream (`SetPCR`).
    pub fn set_pcr<B: SoutStreamBackend<Id = Id>>(&self, downstream: &mut B, pcr: VlcTick) {
        downstream.set_pcr(pcr);
    }

    /// Releases the filter state (`Close`).
    pub fn close(self) {
        drop(self);
    }

    /// Returns the configured target elementary stream ID (`i_id`).
    pub const fn target_id(&self) -> i32 {
        self.target_id
    }

    /// Returns the configured delay in `VlcTick` units (`i_delay`).
    pub const fn delay(&self) -> VlcTick {
        self.delay
    }

    /// Returns the downstream handle of the selected stream, if active.
    pub const fn selected_id(&self) -> Option<Id> {
        self.id
    }

    /// Returns debug messages emitted during [`Self::add`].
    pub fn debug_log(&self) -> &[String] {
        &self.debug_log
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockBackend {
        next_id: usize,
        added: Vec<(usize, i32, Option<String>)>,
        deleted: Vec<usize>,
        sent: Vec<(usize, VlcTick, VlcTick)>,
        pcrs: Vec<VlcTick>,
    }

    impl SoutStreamBackend for MockBackend {
        type Id = usize;

        fn add_id(&mut self, fmt: &EsFormat, es_id: Option<&str>) -> Option<Self::Id> {
            self.next_id += 1;
            let id = self.next_id;
            self.added.push((id, fmt.id, es_id.map(str::to_owned)));
            Some(id)
        }

        fn del_id(&mut self, id: Self::Id) {
            self.deleted.push(id);
        }

        fn send(&mut self, id: Self::Id, frame: VlcFrame) -> VlcResult<()> {
            self.sent.push((id, frame.dts, frame.pts));
            Ok(())
        }

        fn set_pcr(&mut self, pcr: VlcTick) {
            self.pcrs.push(pcr);
        }
    }

    #[test]
    fn positive_delay_shifts_only_selected_es_and_preserves_invalid_ticks() {
        let cfg = DelayConfig::from_options([
            (ID_VAR, &VlcValue::Int(2)),
            (DELAY_VAR, &VlcValue::Int(150)),
        ])
        .unwrap();
        assert_eq!(cfg, DelayConfig::new(2, 150));

        let mut backend = MockBackend::default();
        let mut stream = DelayStream::open(cfg);
        assert_eq!(stream.delay(), vlc_tick_from_ms(150));

        let audio = stream
            .add(
                &mut backend,
                &EsFormat::new(1, EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a")),
                Some("audio/0"),
            )
            .unwrap();
        let video = stream
            .add(
                &mut backend,
                &EsFormat::new(2, EsCategory::Video, VlcFourcc::from_bytes(*b"h264")),
                Some("video/0"),
            )
            .unwrap();

        assert_eq!(stream.selected_id(), Some(video));
        assert_eq!(
            stream.debug_log(),
            &[format!("delaying ID 2 by {}", vlc_tick_from_ms(150))]
        );

        let base = VLC_TICK_0 + vlc_tick_from_ms(1_000);
        let mut f_audio = VlcFrame::new(vec![1]);
        f_audio.dts = base;
        f_audio.pts = base;
        stream.send(&mut backend, audio, f_audio).unwrap();

        // Selected stream frame with valid PTS and invalid DTS: only PTS shifts.
        let mut f_video = VlcFrame::new(vec![2]);
        f_video.dts = VLC_TICK_INVALID;
        f_video.pts = base;
        stream.send(&mut backend, video, f_video).unwrap();

        stream.set_pcr(&mut backend, base);

        assert_eq!(
            backend.sent,
            vec![
                (audio, base, base),
                (video, VLC_TICK_INVALID, base + vlc_tick_from_ms(150)),
            ]
        );
        assert_eq!(backend.pcrs, vec![base]);
    }

    #[test]
    fn negative_delay_shifts_all_other_streams_by_positive_offset() {
        let cfg = DelayConfig::from_options([
            (ID_OPTION, &VlcValue::Int(10)),
            (DELAY_OPTION, &VlcValue::Int(-200)),
        ])
        .unwrap();
        let mut backend = MockBackend::default();
        let mut stream = DelayStream::open(cfg);

        let selected = stream
            .add(
                &mut backend,
                &EsFormat::new(10, EsCategory::Audio, VlcFourcc::from_bytes(*b"s16l")),
                None,
            )
            .unwrap();
        let other = stream
            .add(
                &mut backend,
                &EsFormat::new(20, EsCategory::Video, VlcFourcc::from_bytes(*b"mp4v")),
                None,
            )
            .unwrap();

        let base = VLC_TICK_0 + vlc_tick_from_ms(500);
        let mut f_sel = VlcFrame::new(vec![0xAA]);
        f_sel.dts = base;
        f_sel.pts = base;
        stream.send(&mut backend, selected, f_sel).unwrap();

        let mut f1 = VlcFrame::new(vec![0xBB]);
        f1.dts = base;
        f1.pts = base + 10;
        let mut f2 = VlcFrame::new(vec![0xCC]);
        f2.dts = base + 20;
        f2.pts = VLC_TICK_INVALID;
        stream.send_chain(&mut backend, other, vec![f1, f2]).unwrap();

        let shift = vlc_tick_from_ms(200);
        assert_eq!(
            backend.sent,
            vec![
                (selected, base, base),
                (other, base + shift, base + 10 + shift),
                (other, base + 20 + shift, VLC_TICK_INVALID),
            ]
        );
    }

    #[test]
    fn del_clears_selected_id_only_when_matching() {
        let mut backend = MockBackend::default();
        let mut stream = DelayStream::open(DelayConfig::new(5, 100));

        let id_selected = stream
            .add(
                &mut backend,
                &EsFormat::new(5, EsCategory::Video, VlcFourcc::from_bytes(*b"h264")),
                None,
            )
            .unwrap();
        let id_other = stream
            .add(
                &mut backend,
                &EsFormat::new(6, EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a")),
                None,
            )
            .unwrap();

        // Deleting a non-selected stream keeps selected_id intact.
        stream.del(&mut backend, id_other);
        assert_eq!(stream.selected_id(), Some(id_selected));

        // Deleting the selected stream clears selected_id.
        stream.del(&mut backend, id_selected);
        assert_eq!(stream.selected_id(), None);
        assert_eq!(backend.deleted, vec![id_other, id_selected]);

        stream.close();
    }

    #[test]
    fn rejects_invalid_option_types() {
        let bad_id = DelayConfig::from_options([(ID_OPTION, &VlcValue::Bool(true))]);
        assert_eq!(bad_id, Err(VlcError::BadVar));

        let bad_delay =
            DelayConfig::from_options([(DELAY_VAR, &VlcValue::String("100ms".to_string()))]);
        assert_eq!(bad_delay, Err(VlcError::BadVar));
    }
}
