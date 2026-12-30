//! Pure-Rust port of `videolan/vlc` `modules/stream_out/cycle.c` — cyclic stream output module.
//!
//! Upstream provenance:
//! - Source: `modules/stream_out/cycle.c` (Copyright (C) 2015 Rémi Denis-Courmont)
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (per upstream file header)
//!
//! The `cycle` stream output switches between configured downstream sout chains
//! according to a periodic schedule driven by packet DTS timestamps (`get_dts`).

use crate::prelude::*;

/// Maximum representable VLC tick (`VLC_TICK_MAX`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

/// Upstream module metadata (`vlc_module_begin` / `vlc_module_end`).
pub const MODULE_SHORTNAME: &str = "cycle";
pub const MODULE_DESCRIPTION: &str = "Cyclic stream output";
pub const MODULE_CAPABILITY_OUTPUT: &str = "sout output";
pub const MODULE_CAPABILITY_FILTER: &str = "sout filter";
pub const MODULE_SHORTCUT: &str = "cycle";

/// Elementary stream format descriptor (`es_format_t` subset needed by sout).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub id: i32,
    pub group: i32,
    pub priority: i32,
    pub bitrate: u32,
    pub extra: Vec<u8>,
}

impl EsFormat {
    /// Creates a new `EsFormat` for the given category and codec.
    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            ..Self::default()
        }
    }
}

/// Configuration key/value entry (`config_chain_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigOption {
    pub name: String,
    pub value: String,
}

impl ConfigOption {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
        }
    }
}

/// A single phase in the cyclic schedule (`sout_cycle_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoutCycle {
    pub offset: VlcTick,
    pub chain: String,
}

/// Opaque handle to a registered elementary stream in [`SoutCycleStream`].
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub struct StreamIdHandle(pub usize);

/// Per-elementary-stream tracking entry (`sout_stream_id_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoutStreamIdSys {
    pub handle: StreamIdHandle,
    pub fmt: EsFormat,
    pub es_id: Option<String>,
    pub sub_id: Option<usize>,
}

/// Clock extraction callback (`vlc_tick_t (*clock)(const block_t *)`).
pub type ClockFn = fn(&VlcFrame) -> VlcTick;

/// Default clock extractor returning the frame's decoding timestamp (`get_dts`).
pub fn get_dts(frame: &VlcFrame) -> VlcTick {
    frame.dts
}

/// Trait representing an active downstream sout stream chain instance.
pub trait SoutSubstream {
    /// Registers an elementary stream on the downstream chain (`sout_StreamIdAdd`).
    fn add_id(&mut self, fmt: &EsFormat, es_id: Option<&str>) -> Option<usize>;

    /// Removes an elementary stream from the downstream chain (`sout_StreamIdDel`).
    fn del_id(&mut self, sub_id: usize);

    /// Sends a frame to the downstream chain (`sout_StreamIdSend`).
    fn send(&mut self, sub_id: usize, frame: VlcFrame) -> VlcResult<()>;
}

/// Factory trait bridging `sout_StreamChainNew` and `sout_StreamChainDelete`.
pub trait SoutChainFactory {
    type Substream: SoutSubstream;

    /// Instantiates a downstream sout chain from a chain specification string.
    ///
    /// Returning `None` models an inactive/empty chain (e.g., `""`) or a chain
    /// that failed to open; packets arriving during that phase are dropped.
    fn new_chain(&mut self, chain: &str) -> Option<Self::Substream>;

    /// Destroys a previously created downstream sout chain.
    fn delete_chain(&mut self, substream: Self::Substream);
}

/// Parses a VLC `cycle` duration/offset string (`ParseTime`).
///
/// Mirrors `strtoull(str, &end, 0)` followed by unit suffix handling:
/// - `'w'`: weeks (`60 * 60 * 24 * 7` seconds)
/// - `'d'`: days (`60 * 60 * 24` seconds)
/// - `'h'`: hours (`60 * 60` seconds)
/// - `'m'`: minutes (`60` seconds)
/// - `'s'` or end-of-string: seconds
///
/// Returns `-1` on invalid suffix, negative value, or tick overflow.
pub fn parse_time(input: &str) -> VlcTick {
    let (u, rest, overflowed) = parse_c_u64_base0(input);
    if overflowed {
        return -1;
    }

    let suffix = rest.as_bytes().first().copied().unwrap_or(0);
    let unit_secs: u64 = match suffix {
        b'w' => 60 * 60 * 24 * 7,
        b'd' => 60 * 60 * 24,
        b'h' => 60 * 60,
        b'm' => 60,
        b's' | 0 => 1,
        _ => return -1,
    };

    let max_ticks = VLC_TICK_MAX as u64;
    let tick_per_unit = unit_secs.saturating_mul(CLOCK_FREQ as u64);
    if tick_per_unit == 0 {
        return -1;
    }

    if u < max_ticks / tick_per_unit {
        let secs = (unit_secs * u) as i64;
        vlc_tick_from_sec(secs)
    } else {
        -1
    }
}

/// Parses an unsigned 64-bit integer with C `strtoull(..., base = 0)` semantics.
///
/// Returns `(value, remaining_slice, overflowed)`.
fn parse_c_u64_base0(input: &str) -> (u64, &str, bool) {
    let s = input.trim_start();
    if let Some(after_sign) = s.strip_prefix('-') {
        // Negative inputs wrap in C `strtoull` to huge values that always fail
        // the `VLC_TICK_MAX` bound check unless no digits follow.
        let has_digit = after_sign
            .as_bytes()
            .first()
            .is_some_and(|b| b.is_ascii_digit());
        if has_digit {
            return (0, "", true);
        }
        return (0, s, false);
    }

    let s = s.strip_prefix('+').unwrap_or(s);
    let bytes = s.as_bytes();
    if bytes.is_empty() {
        return (0, s, false);
    }

    let (radix, digit_start): (u32, usize) = if (s.starts_with("0x") || s.starts_with("0X"))
        && bytes.get(2).is_some_and(|b| b.is_ascii_hexdigit())
    {
        (16, 2)
    } else if bytes[0] == b'0' {
        (8, 0)
    } else {
        (10, 0)
    };

    let mut acc: u64 = 0;
    let mut overflow = false;
    let mut idx = digit_start;

    while idx < bytes.len() {
        let c = bytes[idx] as char;
        let Some(d) = c.to_digit(radix) else {
            break;
        };
        if !overflow {
            match acc
                .checked_mul(radix as u64)
                .and_then(|v| v.checked_add(d as u64))
            {
                Some(next) => acc = next,
                None => overflow = true,
            }
        }
        idx += 1;
    }

    (acc, &s[idx..], overflow)
}

/// Cyclic stream output state (`sout_stream_sys_t` + `sout_stream_t` wrapper).
#[derive(Debug)]
pub struct SoutCycleStream<F: SoutChainFactory> {
    factory: F,
    stream: Option<F::Substream>,
    ids: Vec<SoutStreamIdSys>,
    next_handle: usize,
    phases: Vec<SoutCycle>,
    next_idx: usize,
    clock: ClockFn,
    period: VlcTick,
    diagnostics: Vec<String>,
}

impl<F: SoutChainFactory> SoutCycleStream<F> {
    /// Opens and configures a cyclic stream output (`Open`).
    ///
    /// Parses `dst`, `duration`, and `offset` options in order, building the
    /// phase table and total cycle `period`. Returns `VlcError::Generic` if
    /// no valid phase or non-zero period is configured.
    pub fn open<'a>(
        factory: F,
        options: impl IntoIterator<Item = &'a ConfigOption>,
    ) -> VlcResult<Self> {
        let mut phases: Vec<SoutCycle> = Vec::new();
        let mut offset: VlcTick = 0;
        let mut chain = String::new();
        let mut diagnostics = Vec::new();

        for cfg in options {
            match cfg.name.as_str() {
                "dst" => {
                    chain = cfg.value.clone();
                }
                "duration" => {
                    let t = parse_time(&cfg.value);
                    if t > 0 {
                        phases.push(SoutCycle {
                            offset,
                            chain: std::mem::take(&mut chain),
                        });
                        offset = offset.checked_add(t).ok_or_else(|| {
                            VlcError::Generic("cycle duration overflow".to_string())
                        })?;
                    } else {
                        chain.clear();
                    }
                }
                "offset" => {
                    let t = parse_time(&cfg.value);
                    if t > offset {
                        phases.push(SoutCycle {
                            offset,
                            chain: std::mem::take(&mut chain),
                        });
                        offset = t;
                    } else {
                        chain.clear();
                    }
                }
                unknown => {
                    diagnostics.push(format!("unknown option \"{unknown}\""));
                }
            }
        }

        if phases.is_empty() || offset == 0 {
            return Err(VlcError::Generic(
                "unknown or invalid cycle specification".to_string(),
            ));
        }

        Ok(Self {
            factory,
            stream: None,
            ids: Vec::new(),
            next_handle: 1,
            phases,
            next_idx: 0,
            clock: get_dts,
            period: offset,
            diagnostics,
        })
    }

    /// Overrides the clock extraction function (defaults to [`get_dts`]).
    pub fn set_clock(&mut self, clock: ClockFn) {
        self.clock = clock;
    }

    /// Returns the total cycle duration (`period`).
    pub fn period(&self) -> VlcTick {
        self.period
    }

    /// Returns the configured schedule phases with their current next-trigger offsets.
    pub fn phases(&self) -> &[SoutCycle] {
        &self.phases
    }

    /// Returns the index of the next phase scheduled to trigger.
    pub fn next_phase_index(&self) -> usize {
        self.next_idx
    }

    /// Returns diagnostic messages collected during `open` or phase transitions.
    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    /// Returns a reference to the currently active downstream substream, if any.
    pub fn active_stream(&self) -> Option<&F::Substream> {
        self.stream.as_ref()
    }

    /// Returns the registered elementary streams.
    pub fn registered_ids(&self) -> &[SoutStreamIdSys] {
        &self.ids
    }

    /// Registers a new elementary stream (`Add`).
    pub fn add(&mut self, fmt: EsFormat, es_id: Option<String>) -> StreamIdHandle {
        let handle = StreamIdHandle(self.next_handle);
        self.next_handle += 1;

        let sub_id = self
            .stream
            .as_mut()
            .and_then(|s| s.add_id(&fmt, es_id.as_deref()));

        self.ids.push(SoutStreamIdSys {
            handle,
            fmt,
            es_id,
            sub_id,
        });

        handle
    }

    /// Unregisters an elementary stream (`Del`).
    pub fn del(&mut self, handle: StreamIdHandle) -> bool {
        let Some(pos) = self.ids.iter().position(|entry| entry.handle == handle) else {
            return false;
        };

        let mut entry = self.ids.remove(pos);
        if let (Some(stream), Some(sub_id)) = (self.stream.as_mut(), entry.sub_id.take()) {
            stream.del_id(sub_id);
        }
        true
    }

    /// Opens a new downstream substream chain for `chain` (`AddStream`).
    fn add_stream(&mut self, chain: &str) -> bool {
        self.diagnostics
            .push(format!("starting new phase \"{chain}\""));

        let Some(mut substream) = self.factory.new_chain(chain) else {
            return false;
        };

        for entry in &mut self.ids {
            entry.sub_id = substream.add_id(&entry.fmt, entry.es_id.as_deref());
        }

        self.stream = Some(substream);
        true
    }

    /// Tears down the currently active downstream substream (`DelStream`).
    fn del_stream(&mut self) {
        let Some(mut substream) = self.stream.take() else {
            return;
        };

        for entry in &mut self.ids {
            if let Some(sub_id) = entry.sub_id.take() {
                substream.del_id(sub_id);
            }
        }

        self.factory.delete_chain(substream);
    }

    /// Sends a single frame through the cyclic output (`Send`).
    ///
    /// Advances through any phase boundaries whose offset is `<= clock(&frame)`,
    /// rotating the active downstream chain and advancing each triggered phase's
    /// offset by `period`. Drops the frame if no downstream chain is active.
    pub fn send(&mut self, handle: StreamIdHandle, frame: VlcFrame) -> VlcResult<()> {
        let timestamp = (self.clock)(&frame);

        while timestamp >= self.phases[self.next_idx].offset {
            self.del_stream();
            let chain = self.phases[self.next_idx].chain.clone();
            let _ = self.add_stream(&chain);

            self.phases[self.next_idx].offset = self.phases[self.next_idx]
                .offset
                .saturating_add(self.period);
            self.next_idx += 1;
            if self.next_idx >= self.phases.len() {
                self.next_idx = 0;
            }
        }

        let sub_id = self
            .ids
            .iter()
            .find(|entry| entry.handle == handle)
            .and_then(|entry| entry.sub_id);

        if let (Some(stream), Some(sid)) = (self.stream.as_mut(), sub_id) {
            stream.send(sid, frame)?;
        }
        // Otherwise the frame is dropped (matching `block_Release(block)`).
        Ok(())
    }

    /// Sends a chain/batch of frames in order (`Send` loop over `p_next`).
    pub fn send_chain(
        &mut self,
        handle: StreamIdHandle,
        frames: impl IntoIterator<Item = VlcFrame>,
    ) -> VlcResult<()> {
        for frame in frames {
            self.send(handle, frame)?;
        }
        Ok(())
    }

    /// Closes the cyclic stream output (`Close`).
    ///
    /// Verifies all elementary streams have been removed via [`Self::del`] before
    /// tearing down any active downstream chain.
    pub fn close(mut self) -> VlcResult<F> {
        if !self.ids.is_empty() {
            return Err(VlcError::Generic(
                "cannot close cycle stream while elementary streams remain registered".to_string(),
            ));
        }
        if let Some(substream) = self.stream.take() {
            self.factory.delete_chain(substream);
        }
        Ok(self.factory)
    }

    /// Consumes and closes the stream, deleting any open substream without asserting empty IDs.
    pub fn into_factory(mut self) -> F {
        self.del_stream();
        self.ids.clear();
        self.factory
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockSubstream {
        chain: String,
        next_sub_id: usize,
        active_ids: Vec<(usize, Option<String>)>,
        sent: Vec<(usize, VlcTick, Vec<u8>)>,
    }

    impl SoutSubstream for MockSubstream {
        fn add_id(&mut self, _fmt: &EsFormat, es_id: Option<&str>) -> Option<usize> {
            self.next_sub_id += 1;
            let id = self.next_sub_id;
            self.active_ids.push((id, es_id.map(str::to_string)));
            Some(id)
        }

        fn del_id(&mut self, sub_id: usize) {
            self.active_ids.retain(|(id, _)| *id != sub_id);
        }

        fn send(&mut self, sub_id: usize, frame: VlcFrame) -> VlcResult<()> {
            self.sent.push((sub_id, frame.dts, frame.data));
            Ok(())
        }
    }

    #[derive(Debug, Default)]
    struct MockFactory {
        opened: Vec<String>,
        closed: Vec<(String, Vec<(usize, VlcTick, Vec<u8>)>)>,
    }

    impl SoutChainFactory for MockFactory {
        type Substream = MockSubstream;

        fn new_chain(&mut self, chain: &str) -> Option<Self::Substream> {
            if chain.is_empty() {
                return None;
            }
            self.opened.push(chain.to_string());
            Some(MockSubstream {
                chain: chain.to_string(),
                ..Default::default()
            })
        }

        fn delete_chain(&mut self, substream: Self::Substream) {
            assert!(
                substream.active_ids.is_empty(),
                "all IDs must be deleted before deleting substream chain"
            );
            self.closed.push((substream.chain, substream.sent));
        }
    }

    #[test]
    fn parse_time_units_and_edge_cases() {
        assert_eq!(parse_time("0"), 0);
        assert_eq!(parse_time("10"), vlc_tick_from_sec(10));
        assert_eq!(parse_time("10s"), vlc_tick_from_sec(10));
        assert_eq!(parse_time("2m"), vlc_tick_from_sec(120));
        assert_eq!(parse_time("3h"), vlc_tick_from_sec(3 * 3600));
        assert_eq!(parse_time("2d"), vlc_tick_from_sec(2 * 86_400));
        assert_eq!(parse_time("1w"), vlc_tick_from_sec(604_800));
        assert_eq!(parse_time("0x10s"), vlc_tick_from_sec(16));
        assert_eq!(parse_time("010s"), vlc_tick_from_sec(8));
        assert_eq!(parse_time("  +5m"), vlc_tick_from_sec(300));

        assert_eq!(parse_time("5y"), -1);
        assert_eq!(parse_time("-5s"), -1);
        assert_eq!(parse_time("99999999999999w"), -1);
    }

    #[test]
    fn open_validates_options_and_builds_schedule() {
        let invalid = SoutCycleStream::open(
            MockFactory::default(),
            &[ConfigOption::new("dst", "std{}"), ConfigOption::new("duration", "0s")],
        );
        assert!(matches!(invalid, Err(VlcError::Generic(_))));

        let opts = vec![
            ConfigOption::new("unknown_key", "ignored"),
            ConfigOption::new("dst", "file{dst=a.ts}"),
            ConfigOption::new("duration", "10s"),
            ConfigOption::new("duration", "20s"),
            ConfigOption::new("dst", "file{dst=b.ts}"),
            ConfigOption::new("offset", "45s"),
        ];
        let cycle = SoutCycleStream::open(MockFactory::default(), &opts).expect("valid cycle");

        assert_eq!(cycle.period(), vlc_tick_from_sec(45));
        assert_eq!(
            cycle.phases(),
            &[
                SoutCycle {
                    offset: 0,
                    chain: "file{dst=a.ts}".to_string(),
                },
                SoutCycle {
                    offset: vlc_tick_from_sec(10),
                    chain: String::new(),
                },
                SoutCycle {
                    offset: vlc_tick_from_sec(30),
                    chain: "file{dst=b.ts}".to_string(),
                },
            ]
        );
        assert_eq!(cycle.diagnostics(), &["unknown option \"unknown_key\""]);
    }

    #[test]
    fn send_rotates_phases_across_multiple_periods_and_drops_empty_phase() {
        let opts = vec![
            ConfigOption::new("dst", "phase_a"),
            ConfigOption::new("duration", "5s"),
            ConfigOption::new("duration", "5s"),
        ];
        let mut cycle = SoutCycleStream::open(MockFactory::default(), &opts).expect("open");
        let es = cycle.add(
            EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264")),
            Some("video/0".to_string()),
        );

        let mk_frame = |sec: i64, tag: u8| -> VlcFrame {
            let mut f = VlcFrame::new(vec![tag]);
            f.dts = vlc_tick_from_sec(sec);
            f
        };

        // t=0s -> enters phase 0 ("phase_a"), next trigger shifts from 0s to 10s
        cycle.send(es, mk_frame(0, 1)).unwrap();
        // t=4s -> stays in phase 0
        cycle.send(es, mk_frame(4, 2)).unwrap();
        // t=5s -> enters phase 1 (""), closes "phase_a", drops frame
        cycle.send(es, mk_frame(5, 3)).unwrap();
        assert!(cycle.active_stream().is_none());
        // t=11s -> wraps back into phase 0 ("phase_a")
        cycle.send(es, mk_frame(11, 4)).unwrap();
        assert!(cycle.active_stream().is_some());

        assert!(cycle.del(es));
        let factory = cycle.close().expect("close succeeds after del");

        assert_eq!(factory.opened, vec!["phase_a", "phase_a"]);
        assert_eq!(factory.closed.len(), 2);
        assert_eq!(
            factory.closed[0].1,
            vec![
                (1, vlc_tick_from_sec(0), vec![1]),
                (1, vlc_tick_from_sec(4), vec![2]),
            ]
        );
        assert_eq!(
            factory.closed[1].1,
            vec![(1, vlc_tick_from_sec(11), vec![4])]
        );
    }

    #[test]
    fn close_rejects_unremoved_streams() {
        let opts = vec![
            ConfigOption::new("dst", "out"),
            ConfigOption::new("duration", "10s"),
        ];
        let mut cycle = SoutCycleStream::open(MockFactory::default(), &opts).expect("open");
        let _es = cycle.add(EsFormat::default(), None);
        assert!(matches!(cycle.close(), Err(VlcError::Generic(_))));
    }
}
