//! Pure-Rust port of `videolan/vlc` `modules/demux/timestamps_filter.h`.
//!
//! Copyright © 2018 VideoLabs, VideoLAN, VLC authors
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), consistent with upstream `videolan/vlc` provenance.

use crate::prelude::*;

/// First private `es_out_query_e` value (`ES_OUT_PRIVATE_START` from `vlc_es_out.h`).
pub const ES_OUT_PRIVATE_START: u32 = 0x10000;

/// Private control query: retrieve the current contiguous filter time (`VlcTick`).
pub const ES_OUT_TF_FILTER_GET_TIME: u32 = ES_OUT_PRIVATE_START + 1;

/// Private control query: mark an explicit stream discontinuity.
pub const ES_OUT_TF_FILTER_DISCONTINUITY: u32 = ES_OUT_PRIVATE_START + 2;

/// Private control query: reset filter state without forwarding downstream.
pub const ES_OUT_TF_FILTER_RESET: u32 = ES_OUT_PRIVATE_START + 3;

/// Number of packet slots retained in the moving-average window (`MVA_PACKETS`).
pub const MVA_PACKETS: usize = 6;

/// Single packet timing entry inside [`MovingAverage`] (`struct mva_packet_s`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct MvaPacket {
    pub duration: VlcTick,
    pub dts: VlcTick,
    pub diff: VlcTick,
}

/// Sliding-window trimmed moving average helper (`struct moving_average_s`).
///
/// Mirrors `modules/demux/moving_avg.h` so this module stays self-contained.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MovingAverage {
    pub packets: [MvaPacket; MVA_PACKETS],
    pub i_packet: u32,
}

impl Default for MovingAverage {
    fn default() -> Self {
        Self::new()
    }
}

impl MovingAverage {
    /// Creates an empty moving average window.
    pub const fn new() -> Self {
        Self {
            packets: [MvaPacket {
                duration: 0,
                dts: 0,
                diff: 0,
            }; MVA_PACKETS],
            i_packet: 0,
        }
    }

    /// Resets the packet counter (`mva_init`).
    pub fn init(&mut self) {
        self.i_packet = 0;
    }

    /// Appends a packet timestamp and duration (`mva_add`).
    pub fn add(&mut self, dts: VlcTick, duration: VlcTick) {
        let slot = (self.i_packet as usize) % MVA_PACKETS;
        self.packets[slot].dts = dts;
        self.packets[slot].duration = duration;
        self.packets[slot].diff = duration;
        self.i_packet = self.i_packet.wrapping_add(1);
    }

    /// Computes the trimmed mean of packet diffs in the current window (`mva_get`).
    ///
    /// When at least `MVA_PACKETS` samples have been recorded, the single minimum
    /// and single maximum slots are excluded before averaging.
    pub fn get(&self) -> VlcTick {
        let total = self.i_packet as usize;
        let window = MVA_PACKETS;
        let mut min_slot: Option<usize> = None;
        let mut max_slot: Option<usize> = None;

        let start = if total >= window {
            let s = total - window;
            for i in s..total {
                let slot = i % MVA_PACKETS;
                let diff = self.packets[slot].diff;
                if min_slot.map_or(true, |m| diff < self.packets[m].diff) {
                    min_slot = Some(slot);
                }
                if max_slot.map_or(true, |m| diff > self.packets[m].diff) {
                    max_slot = Some(slot);
                }
            }
            s
        } else {
            0
        };

        let mut count: i64 = 0;
        let mut avgdiff: i64 = 0;
        for i in start..total {
            let slot = i % MVA_PACKETS;
            if min_slot == Some(slot) || max_slot == Some(slot) {
                continue;
            }
            let diff = self.packets[slot].diff;
            if diff != 0 || (i + 1) < total {
                avgdiff += diff;
                count += 1;
            }
        }

        if count > 0 {
            avgdiff / count
        } else {
            0
        }
    }

    /// Returns a reference to the most recently added packet (`mva_getLastPacket`).
    pub fn last_packet(&self) -> Option<&MvaPacket> {
        if self.i_packet > 0 {
            Some(&self.packets[((self.i_packet - 1) as usize) % MVA_PACKETS])
        } else {
            None
        }
    }

    /// Returns a mutable reference to the most recently added packet.
    pub fn last_packet_mut(&mut self) -> Option<&mut MvaPacket> {
        if self.i_packet > 0 {
            Some(&mut self.packets[((self.i_packet - 1) as usize) % MVA_PACKETS])
        } else {
            None
        }
    }

    /// Returns the DTS of the most recently added packet, or `0` if empty (`mva_getLastDTS`).
    pub fn last_dts(&self) -> VlcTick {
        self.last_packet().map_or(0, |p| p.dts)
    }
}

/// Sync point mapping between raw stream time and contiguous output time.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct TimestampsSync {
    pub stream: VlcTick,
    pub contiguous: VlcTick,
}

/// Per-stream or PCR seamless timestamps filter state (`struct timestamps_filter_s`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TimestampsFilter {
    pub mva: MovingAverage,
    pub sequence_offset: VlcTick,
    pub contiguous_last: VlcTick,
    pub sync: TimestampsSync,
    pub sequence: u32,
}

impl Default for TimestampsFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl TimestampsFilter {
    /// Creates an initialized timestamps filter (`sequence = u32::MAX`, matching `(unsigned)-1`).
    pub const fn new() -> Self {
        Self {
            mva: MovingAverage::new(),
            sequence_offset: 0,
            contiguous_last: 0,
            sync: TimestampsSync {
                stream: 0,
                contiguous: 0,
            },
            sequence: u32::MAX,
        }
    }

    /// Resets the timestamps filter to its initial state (`timestamps_filter_init`).
    pub fn init(&mut self) {
        self.mva.init();
        self.sequence_offset = 0;
        self.contiguous_last = 0;
        self.sync.stream = 0;
        self.sync.contiguous = 0;
        self.sequence = u32::MAX;
    }

    /// Pushes a timestamp sample into the filter and detects timeline desyncs
    /// (`timestamps_filter_push`).
    ///
    /// Returns `true` when a discontinuity/desync caused `sequence_offset` to be
    /// recomputed.
    pub fn push(
        &mut self,
        _label: &str,
        dts: VlcTick,
        length: VlcTick,
        discontinuity: bool,
        contiguous: bool,
    ) -> bool {
        let mut b_desync = false;
        if dts == 0 && length == 0 {
            return false;
        }

        if let Some(prev_dts) = self.mva.last_packet().map(|p| p.dts) {
            if prev_dts == dts {
                return false;
            }

            if contiguous {
                let mut i_maxdiff: i64 = 0;
                if self.mva.i_packet > MVA_PACKETS as u32 {
                    i_maxdiff = self.mva.get().saturating_mul(2);
                }
                if i_maxdiff < CLOCK_FREQ {
                    i_maxdiff = CLOCK_FREQ;
                }

                if dts.abs_diff(prev_dts) > i_maxdiff as u64 || discontinuity {
                    let avg = self.mva.get();
                    if let Some(prev) = self.mva.last_packet_mut() {
                        prev.diff = avg;
                    }
                    self.sync.stream = dts;
                    self.sync.contiguous = self.contiguous_last + avg;
                    self.sequence_offset = self.sync.contiguous - self.sync.stream;
                    b_desync = true;
                } else {
                    let diff = dts - prev_dts;
                    if let Some(prev) = self.mva.last_packet_mut() {
                        prev.diff = diff;
                    }
                }
            }
        }

        self.contiguous_last = dts + self.sequence_offset;
        self.mva.add(dts, length);
        b_desync
    }
}

/// Opaque elementary stream output handle (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct EsOutId(pub usize);

/// Minimal elementary stream format descriptor (`es_format_t` subset).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
}

impl EsFormat {
    /// Creates a new elementary stream format descriptor.
    pub const fn new(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self { cat, codec }
    }
}

/// Control queries routed through `es_out_t::control` (`enum es_out_query_e` + private controls).
#[derive(Debug)]
pub enum EsOutControl<'a> {
    SetPcr { pcr: VlcTick },
    SetGroupPcr { group: i32, pcr: VlcTick },
    ResetPcr,
    SetEsFmt { id: EsOutId, fmt: &'a EsFormat },
    TfFilterGetTime { time: &'a mut VlcTick },
    TfFilterDiscontinuity,
    TfFilterReset,
    Custom { query: u32 },
}

/// Downstream `es_out_t` interface wrapped by [`TfEsOut`].
pub trait EsOut {
    fn add(&mut self, fmt: &EsFormat) -> VlcResult<EsOutId>;
    fn send(&mut self, id: EsOutId, block: VlcFrame) -> VlcResult<()>;
    fn del(&mut self, id: EsOutId) -> VlcResult<()>;
    fn control(&mut self, query: EsOutControl<'_>) -> VlcResult<()>;
}

/// Per-ES tracking state maintained by [`TfEsOut`] (`struct tf_es_out_id_s`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TfEsOutId {
    pub id: EsOutId,
    pub fourcc: VlcFourcc,
    pub tf: TimestampsFilter,
    pub pcrdiff: VlcTick,
    pub pcrpacket: u32,
    pub sequence: u32,
    pub contiguous: bool,
}

/// Seamless timestamps-filtering `es_out` wrapper (`struct tf_es_out_s`).
#[derive(Debug, Clone)]
pub struct TfEsOut<O: EsOut> {
    original_es_out: O,
    es_list: Vec<TfEsOutId>,
    pcrtf: TimestampsFilter,
    b_discontinuity: bool,
}

impl<O: EsOut> TfEsOut<O> {
    /// Creates a new timestamps filter wrapping `original_es_out` (`timestamps_filter_es_out_New`).
    pub fn new(original_es_out: O) -> Self {
        Self {
            original_es_out,
            es_list: Vec::new(),
            pcrtf: TimestampsFilter::new(),
            b_discontinuity: false,
        }
    }

    /// Returns a shared reference to the wrapped downstream `EsOut`.
    pub fn original(&self) -> &O {
        &self.original_es_out
    }

    /// Returns a mutable reference to the wrapped downstream `EsOut`.
    pub fn original_mut(&mut self) -> &mut O {
        &mut self.original_es_out
    }

    /// Consumes the filter and returns the wrapped downstream `EsOut`.
    pub fn into_inner(self) -> O {
        self.original_es_out
    }

    /// Returns the active tracked elementary stream entries.
    pub fn streams(&self) -> &[TfEsOutId] {
        &self.es_list
    }

    /// Returns the PCR timestamps filter state.
    pub fn pcr_filter(&self) -> &TimestampsFilter {
        &self.pcrtf
    }

    /// Returns whether the sticky discontinuity flag is currently armed.
    pub fn has_discontinuity(&self) -> bool {
        self.b_discontinuity
    }

    /// Returns the last contiguous PCR time (`ES_OUT_TF_FILTER_GET_TIME`).
    pub fn get_time(&self) -> VlcTick {
        self.pcrtf.contiguous_last
    }

    /// Arms the discontinuity flag (`ES_OUT_TF_FILTER_DISCONTINUITY`).
    pub fn set_discontinuity(&mut self) {
        self.b_discontinuity = true;
    }

    /// Resets all per-ES filters, the PCR filter, and the discontinuity flag
    /// (`timestamps_filter_es_out_Reset`).
    pub fn reset(&mut self) {
        for cur in &mut self.es_list {
            cur.tf.init();
        }
        self.pcrtf.init();
        self.b_discontinuity = false;
    }

    fn get_id_mut(&mut self, id: EsOutId) -> Option<&mut TfEsOutId> {
        self.es_list.iter_mut().find(|cur| cur.id == id)
    }

    fn handle_set_pcr(&mut self, pcr: VlcTick, group: Option<i32>) -> VlcResult<()> {
        if self
            .pcrtf
            .push("PCR ", pcr, 0, self.b_discontinuity, true)
        {
            self.pcrtf.sequence = self.pcrtf.sequence.wrapping_add(1);
            // Handle special start case when there was only 1 single PCR before.
            if self.pcrtf.mva.i_packet == 2 {
                let mut max: VlcTick = 0;
                for cur in &self.es_list {
                    if cur.contiguous && cur.tf.contiguous_last != 0 {
                        max = max.max(cur.tf.contiguous_last);
                    }
                }
                if max != 0 {
                    self.pcrtf.sync.stream = pcr;
                    self.pcrtf.sync.contiguous = max;
                    self.pcrtf.sequence_offset = max - pcr;
                }
            }
        }

        let adjusted_pcr = pcr + self.pcrtf.sequence_offset;
        match group {
            Some(g) => self.original_es_out.control(EsOutControl::SetGroupPcr {
                group: g,
                pcr: adjusted_pcr,
            }),
            None => self
                .original_es_out
                .control(EsOutControl::SetPcr { pcr: adjusted_pcr }),
        }
    }
}

impl<O: EsOut> EsOut for TfEsOut<O> {
    /// Registers a new elementary stream (`timestamps_filter_es_out_Add`).
    fn add(&mut self, fmt: &EsFormat) -> VlcResult<EsOutId> {
        let id = self.original_es_out.add(fmt)?;
        self.es_list.push(TfEsOutId {
            id,
            fourcc: fmt.codec,
            tf: TimestampsFilter::new(),
            pcrdiff: 0,
            pcrpacket: u32::MAX,
            sequence: u32::MAX,
            contiguous: matches!(fmt.cat, EsCategory::Video | EsCategory::Audio),
        });
        Ok(id)
    }

    /// Filters and forwards a frame (`timestamps_filter_es_out_Send`).
    fn send(&mut self, id: EsOutId, mut block: VlcFrame) -> VlcResult<()> {
        let b_discontinuity = self.b_discontinuity;
        let pcrtf_sequence = self.pcrtf.sequence;
        let pcrtf_i_packet = self.pcrtf.mva.i_packet;
        let pcrtf_last_dts = self.pcrtf.mva.last_dts();
        let pcrtf_sequence_offset = self.pcrtf.sequence_offset;
        let pcrtf_sync = self.pcrtf.sync;

        if let Some(cur) = self.get_id_mut(id) {
            let label_bytes = cur.fourcc.to_bytes();
            let label = std::str::from_utf8(&label_bytes).unwrap_or("????");
            cur.tf.push(
                label,
                block.dts,
                block.length,
                b_discontinuity,
                cur.contiguous,
            );

            if cur.tf.sequence == pcrtf_sequence {
                // Still in the same timestamps segment as PCR: record diff with last PCR.
                if pcrtf_i_packet > 0 && pcrtf_i_packet != cur.pcrpacket {
                    cur.pcrdiff = cur.tf.mva.last_dts() - pcrtf_last_dts;
                    let i_offsetdiff = cur.tf.sequence_offset - pcrtf_sequence_offset;
                    if i_offsetdiff != 0 {
                        cur.tf.sequence_offset -= i_offsetdiff;
                    }
                }
            } else if cur.tf.mva.i_packet == 1 || !cur.contiguous {
                // PCR had a discontinuity and we entered a new segment.
                cur.tf.sync = pcrtf_sync;
                cur.tf.sequence_offset = cur.tf.sync.contiguous - cur.tf.sync.stream;
            }

            if pcrtf_i_packet > 0 {
                cur.pcrpacket = pcrtf_i_packet;
                cur.tf.sequence = pcrtf_sequence;
            }

            if block.dts != VLC_TICK_INVALID {
                block.dts += cur.tf.sequence_offset;
            }
            if block.pts != VLC_TICK_INVALID {
                block.pts += cur.tf.sequence_offset;
            }
        }

        self.original_es_out.send(id, block)
    }

    /// Removes an elementary stream (`timestamps_filter_es_out_Del`).
    fn del(&mut self, id: EsOutId) -> VlcResult<()> {
        let res = self.original_es_out.del(id);
        if let Some(pos) = self.es_list.iter().position(|cur| cur.id == id) {
            self.es_list.remove(pos);
        }
        res
    }

    /// Handles PCR, format, and private timestamps-filter controls
    /// (`timestamps_filter_es_out_Control`).
    fn control(&mut self, query: EsOutControl<'_>) -> VlcResult<()> {
        match query {
            EsOutControl::SetPcr { pcr } => self.handle_set_pcr(pcr, None),
            EsOutControl::SetGroupPcr { group, pcr } => self.handle_set_pcr(pcr, Some(group)),
            EsOutControl::ResetPcr => {
                self.reset();
                self.original_es_out.control(EsOutControl::ResetPcr)
            }
            EsOutControl::SetEsFmt { id, fmt } => {
                if let Some(cur) = self.get_id_mut(id) {
                    cur.fourcc = fmt.codec;
                }
                self.original_es_out
                    .control(EsOutControl::SetEsFmt { id, fmt })
            }
            // Private controls, never forwarded downstream.
            EsOutControl::TfFilterGetTime { time } => {
                *time = self.pcrtf.contiguous_last;
                Ok(())
            }
            EsOutControl::TfFilterDiscontinuity => {
                self.b_discontinuity = true;
                Ok(())
            }
            EsOutControl::TfFilterReset => {
                self.reset();
                Ok(())
            }
            other @ EsOutControl::Custom { .. } => self.original_es_out.control(other),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockEsOut {
        next_id: usize,
        pcrs: Vec<(Option<i32>, VlcTick)>,
        sent: Vec<(EsOutId, VlcTick, VlcTick)>,
        deleted: Vec<EsOutId>,
        reset_pcr_count: usize,
        updated_fmts: Vec<(EsOutId, VlcFourcc)>,
        custom_queries: Vec<u32>,
    }

    impl EsOut for MockEsOut {
        fn add(&mut self, _fmt: &EsFormat) -> VlcResult<EsOutId> {
            let id = EsOutId(self.next_id);
            self.next_id += 1;
            Ok(id)
        }

        fn send(&mut self, id: EsOutId, block: VlcFrame) -> VlcResult<()> {
            self.sent.push((id, block.dts, block.pts));
            Ok(())
        }

        fn del(&mut self, id: EsOutId) -> VlcResult<()> {
            self.deleted.push(id);
            Ok(())
        }

        fn control(&mut self, query: EsOutControl<'_>) -> VlcResult<()> {
            match query {
                EsOutControl::SetPcr { pcr } => self.pcrs.push((None, pcr)),
                EsOutControl::SetGroupPcr { group, pcr } => self.pcrs.push((Some(group), pcr)),
                EsOutControl::ResetPcr => self.reset_pcr_count += 1,
                EsOutControl::SetEsFmt { id, fmt } => self.updated_fmts.push((id, fmt.codec)),
                EsOutControl::Custom { query } => self.custom_queries.push(query),
                EsOutControl::TfFilterGetTime { .. }
                | EsOutControl::TfFilterDiscontinuity
                | EsOutControl::TfFilterReset => {
                    return Err(VlcError::Unsupported(
                        "private tf control must not be forwarded".to_string(),
                    ));
                }
            }
            Ok(())
        }
    }

    #[test]
    fn moving_average_excludes_extremes_and_trailing_zero() {
        let mut mva = MovingAverage::new();
        assert_eq!(mva.get(), 0);
        assert_eq!(mva.last_dts(), 0);

        let dts_start = vlc_tick_from_sec(1);
        // Fewer than MVA_PACKETS: trailing zero-duration packet is ignored.
        mva.add(dts_start, 40_000);
        mva.add(dts_start + 40_000, 0);
        assert_eq!(mva.get(), 40_000);

        // Fill 6 packets: diffs are [40_000, 10_000 (min), 40_000, 40_000, 90_000 (max), 40_000].
        mva.init();
        mva.add(dts_start, 40_000);
        mva.add(dts_start + 40_000, 10_000);
        mva.add(dts_start + 50_000, 40_000);
        mva.add(dts_start + 90_000, 40_000);
        mva.add(dts_start + 130_000, 90_000);
        mva.add(dts_start + 220_000, 40_000);

        // Remaining slots: four 40_000 entries -> average is 40_000.
        assert_eq!(mva.get(), 40_000);
        assert_eq!(mva.last_dts(), dts_start + 220_000);
    }

    #[test]
    fn timestamps_filter_ignores_duplicates_and_bridges_jump() {
        let mut tf = TimestampsFilter::new();
        assert_eq!(tf.sequence, u32::MAX);

        // Zero DTS + zero length is ignored.
        assert!(!tf.push("VIDE", 0, 0, false, true));
        assert_eq!(tf.mva.i_packet, 0);

        let base = vlc_tick_from_sec(10);
        let step = 40_000;
        for i in 0..8 {
            let desync = tf.push("VIDE", base + i * step, step, false, true);
            assert!(!desync);
        }
        // Duplicate DTS is ignored.
        assert!(!tf.push("VIDE", base + 7 * step, step, false, true));
        assert_eq!(tf.mva.i_packet, 8);
        assert_eq!(tf.sequence_offset, 0);
        assert_eq!(tf.contiguous_last, base + 7 * step);

        // Jump backward by > CLOCK_FREQ triggers seamless offset recalculation.
        let new_stream_dts = vlc_tick_from_sec(1);
        assert!(tf.push("VIDE", new_stream_dts, step, false, true));
        assert_eq!(tf.contiguous_last, base + 8 * step);
        assert_eq!(new_stream_dts + tf.sequence_offset, base + 8 * step);
    }

    #[test]
    fn tf_es_out_handles_pcr_splice_and_private_controls() {
        let mut tf = TfEsOut::new(MockEsOut::default());
        let vfmt = EsFormat::new(EsCategory::Video, VlcFourcc::from_bytes(*b"h264"));
        let sfmt = EsFormat::new(EsCategory::Spu, VlcFourcc::from_bytes(*b"subt"));
        let vid = tf.add(&vfmt).expect("add video");
        let sid = tf.add(&sfmt).expect("add spu");
        assert!(tf.streams()[0].contiguous);
        assert!(!tf.streams()[1].contiguous);

        let t0 = vlc_tick_from_sec(10);
        tf.control(EsOutControl::SetPcr { pcr: t0 }).unwrap();

        let mut f1 = VlcFrame::new(vec![1]);
        f1.dts = t0 + 40_000;
        f1.pts = t0 + 80_000;
        f1.length = 40_000;
        tf.send(vid, f1).unwrap();

        // Backward PCR splice triggers special 1-PCR start case using video contiguous_last.
        let t_splice = vlc_tick_from_sec(2);
        tf.control(EsOutControl::SetGroupPcr {
            group: 1,
            pcr: t_splice,
        })
        .unwrap();
        assert_eq!(tf.pcr_filter().sequence, 0);
        assert_eq!(tf.original().pcrs, vec![(None, t0), (Some(1), t0 + 40_000)]);

        // SPU (non-contiguous) adopts PCR sync offset across segments.
        let mut spu = VlcFrame::new(vec![2]);
        spu.dts = t_splice + 10_000;
        spu.pts = t_splice + 10_000;
        tf.send(sid, spu).unwrap();
        assert_eq!(
            tf.original().sent[1],
            (sid, t0 + 50_000, t0 + 50_000)
        );

        // Private controls update/query filter without forwarding downstream.
        let mut time = 0;
        tf.control(EsOutControl::TfFilterGetTime { time: &mut time })
            .unwrap();
        assert_eq!(time, t0);
        tf.control(EsOutControl::TfFilterDiscontinuity).unwrap();
        assert!(tf.has_discontinuity());
        tf.control(EsOutControl::TfFilterReset).unwrap();
        assert!(!tf.has_discontinuity());
        assert_eq!(tf.original().reset_pcr_count, 0);

        // ES_OUT_RESET_PCR resets filter AND forwards downstream.
        tf.control(EsOutControl::ResetPcr).unwrap();
        assert_eq!(tf.original().reset_pcr_count, 1);
    }

    #[test]
    fn tf_es_out_updates_format_and_deletes_stream() {
        let mut tf = TfEsOut::new(MockEsOut::default());
        let afmt = EsFormat::new(EsCategory::Audio, VlcFourcc::from_bytes(*b"mp4a"));
        let aid = tf.add(&afmt).unwrap();

        let new_codec = VlcFourcc::from_bytes(*b"opus");
        let new_fmt = EsFormat::new(EsCategory::Audio, new_codec);
        tf.control(EsOutControl::SetEsFmt {
            id: aid,
            fmt: &new_fmt,
        })
        .unwrap();
        assert_eq!(tf.streams()[0].fourcc, new_codec);
        assert_eq!(tf.original().updated_fmts, vec![(aid, new_codec)]);

        tf.del(aid).unwrap();
        assert!(tf.streams().is_empty());
        assert_eq!(tf.original().deleted, vec![aid]);
    }
}
