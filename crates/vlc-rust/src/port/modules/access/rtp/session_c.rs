//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/session.c` (and shared
//! RTP session declarations from `modules/access/rtp/rtp.h`).
//!
//! Upstream provenance:
//! - Source file: `modules/access/rtp/session.c` (Copyright © 2008 Rémi Denis-Courmont)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later) as distributed by VideoLAN.

use std::any::Any;
use std::collections::VecDeque;
use std::sync::OnceLock;
use std::time::Instant;

use crate::prelude::*;

/// Default maximum simultaneous RTP sources (`RTP_MAX_SRC_DEFAULT`).
pub const RTP_MAX_SRC_DEFAULT: u8 = 1;
/// Default maximum forward sequence jump before dropout/resync (`RTP_MAX_DROPOUT_DEFAULT`).
pub const RTP_MAX_DROPOUT_DEFAULT: u16 = 3000;
/// Default source inactivity timeout (`RTP_MAX_TIMEOUT_DEFAULT`).
pub const RTP_MAX_TIMEOUT_DEFAULT: VlcTick = 5;
/// Default maximum backward misordering (`RTP_MAX_MISORDER_DEFAULT`).
pub const RTP_MAX_MISORDER_DEFAULT: u16 = 100;

/// Minimum RTP header length in bytes (RFC 3550).
pub const RTP_MIN_HEADER_SIZE: usize = 12;
/// Minimum de-jitter wait duration in milliseconds before declaring packet loss.
pub const RTP_MIN_JITTER_WAIT_MS: i64 = 25;

/// Frame flag indicating a sequence discontinuity (`VLC_FRAME_FLAG_DISCONTINUITY` / `BLOCK_FLAG_DISCONTINUITY`).
pub const VLC_FRAME_FLAG_DISCONTINUITY: u32 = 0x0001;
/// Maximum representable VLC tick (`VLC_TICK_MAX`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;

static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

/// Returns a monotonic timestamp in `VlcTick` units (`CLOCK_FREQ` = 1 MHz),
/// matching `vlc_tick_now()`.
pub fn vlc_tick_now() -> VlcTick {
    let epoch = MONOTONIC_EPOCH.get_or_init(Instant::now);
    let elapsed_us = epoch.elapsed().as_micros();
    let ticks = elapsed_us.min(i64::MAX as u128 - VLC_TICK_0 as u128) as i64;
    VLC_TICK_0.saturating_add(ticks)
}

/// Converts a sample count at `samp_rate` Hz into `VlcTick` (`vlc_tick_from_samples`).
///
/// Uses 128-bit intermediate arithmetic to avoid spurious overflow before division.
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128 * samples as i128) / (samp_rate as i128)) as VlcTick
}

/// Converts a `VlcTick` duration into samples at `samp_rate` Hz (`samples_from_vlc_tick`).
///
/// Uses 128-bit intermediate arithmetic to avoid spurious overflow before division.
pub const fn samples_from_vlc_tick(t: VlcTick, samp_rate: u32) -> i64 {
    ((t as i128 * samp_rate as i128) / (CLOCK_FREQ as i128)) as i64
}

/// Extracts the 16-bit big-endian RTP sequence number (`rtp_seq`).
///
/// # Panics
/// Panics if `block.data.len() < 4`.
pub fn rtp_seq(block: &VlcFrame) -> u16 {
    assert!(block.data.len() >= 4, "RTP packet too short for sequence number");
    u16::from_be_bytes([block.data[2], block.data[3]])
}

/// Extracts the 32-bit big-endian RTP timestamp (`rtp_timestamp`).
///
/// # Panics
/// Panics if `block.data.len() < 12`.
pub fn rtp_timestamp(block: &VlcFrame) -> u32 {
    assert!(block.data.len() >= 12, "RTP packet too short for timestamp");
    u32::from_be_bytes([block.data[4], block.data[5], block.data[6], block.data[7]])
}

/// Extracts the 7-bit RTP payload type (`rtp_ptype`).
///
/// # Panics
/// Panics if `block.data.len() < 2`.
pub fn rtp_ptype(block: &VlcFrame) -> u8 {
    assert!(block.data.len() >= 2, "RTP packet too short for payload type");
    block.data[1] & 0x7F
}

/// Extracts the 32-bit big-endian RTP SSRC identifier.
///
/// # Panics
/// Panics if `block.data.len() < 12`.
pub fn rtp_ssrc(block: &VlcFrame) -> u32 {
    assert!(block.data.len() >= 12, "RTP packet too short for SSRC");
    u32::from_be_bytes([block.data[8], block.data[9], block.data[10], block.data[11]])
}

/// Log severity corresponding to `vlc_debug` and `vlc_warning` calls in `session.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RtpLogLevel {
    Debug,
    Warning,
}

/// Logger sink replacing `struct vlc_logger *`.
pub trait RtpLogger {
    fn log(&mut self, level: RtpLogLevel, msg: &str);
}

/// No-op logger that discards all diagnostic messages.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopLogger;

impl RtpLogger for NoopLogger {
    fn log(&mut self, _level: RtpLogLevel, _msg: &str) {}
}

/// RTP packet header info passed to payload decoders (`struct vlc_rtp_pktinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct RtpPktInfo {
    /// M (marker) bit from the RTP header.
    pub m: bool,
}

/// Static metadata for an RTP payload type (`struct vlc_rtp_pt` fields).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct RtpPtMeta {
    /// RTP clock rate in Hz (must be > 0).
    pub frequency: u32,
    /// RTP payload type number within the session (`0..=127`).
    pub number: u8,
    /// Channel count (`0` if unspecified).
    pub channel_count: u8,
}

/// Operations implemented by an RTP payload format handler (`struct vlc_rtp_pt_operations`).
pub trait RtpPtOps {
    /// Initializes per-source resources (`vlc_rtp_pt_begin`).
    fn init(&mut self, pt: &RtpPtMeta) -> Box<dyn Any>;

    /// Releases per-source resources (`vlc_rtp_pt_end`).
    fn destroy(&mut self, _pt: &RtpPtMeta, _data: Box<dyn Any>) {}

    /// Processes a decoded RTP payload packet (`vlc_rtp_pt_decode`).
    fn decode(
        &mut self,
        pt: &RtpPtMeta,
        data: &mut dyn Any,
        block: VlcFrame,
        info: &RtpPktInfo,
    );

    /// Releases payload-type-wide resources (`vlc_rtp_pt_release`).
    fn release(&mut self) {}
}

/// Registered RTP payload type (`rtp_pt_t` / `struct vlc_rtp_pt`).
pub struct RtpPt {
    pub meta: RtpPtMeta,
    pub ops: Box<dyn RtpPtOps>,
}

impl RtpPt {
    pub fn new(frequency: u32, number: u8, channel_count: u8, ops: Box<dyn RtpPtOps>) -> Self {
        Self {
            meta: RtpPtMeta {
                frequency,
                number,
                channel_count,
            },
            ops,
        }
    }
}

/// State for a single RTP SSRC source (`struct rtp_source_t`).
pub struct RtpSource {
    ssrc: u32,
    jitter: u32,
    last_rx: VlcTick,
    last_ts: u32,

    ref_rtp: u32,
    ref_ntp: VlcTick,

    bad_seq: u16,
    max_seq: u16,
    last_seq: u16,

    blocks: VecDeque<VlcFrame>,
    pt_index: Option<usize>,
    pt_opaque: Option<Box<dyn Any>>,
}

impl RtpSource {
    fn new(logger: &mut dyn RtpLogger, ssrc: u32, init_seq: u16) -> Self {
        logger.log(RtpLogLevel::Debug, &format!("added RTP source ({ssrc:08x})"));
        Self {
            ssrc,
            jitter: 0,
            last_rx: 0,
            last_ts: 0,
            ref_rtp: 0,
            ref_ntp: 1_i64 << 51,
            bad_seq: init_seq,
            max_seq: init_seq,
            last_seq: init_seq.wrapping_sub(1),
            blocks: VecDeque::new(),
            pt_index: None,
            pt_opaque: None,
        }
    }

    /// Returns the 32-bit SSRC identifier for this source.
    pub fn ssrc(&self) -> u32 {
        self.ssrc
    }

    /// Returns the current RFC 3550 interarrival delay jitter estimate (in RTP timestamp units).
    pub fn jitter(&self) -> u32 {
        self.jitter
    }

    /// Returns the reception timestamp of the last queued packet.
    pub fn last_rx(&self) -> VlcTick {
        self.last_rx
    }

    /// Returns the RTP timestamp of the last queued packet.
    pub fn last_ts(&self) -> u32 {
        self.last_ts
    }

    /// Returns the next expected RTP sequence number.
    pub fn max_seq(&self) -> u16 {
        self.max_seq
    }

    /// Returns the sequence number of the last dequeued packet.
    pub fn last_seq(&self) -> u16 {
        self.last_seq
    }

    /// Returns the number of packets currently buffered in the reordering queue.
    pub fn queued_len(&self) -> usize {
        self.blocks.len()
    }
}

/// State for an RTP session (`struct rtp_session_t`).
pub struct RtpSession {
    srcv: Vec<RtpSource>,
    ptv: Vec<RtpPt>,
    timeout: VlcTick,
    max_dropout: u16,
    /// Stored as two's complement `0u16.wrapping_sub(max_misorder)` to match upstream
    /// `session->max_misorder = -1 * max_misorder` for unsigned wraparound comparisons.
    max_misorder: u16,
    max_src: u8,
}

impl Default for RtpSession {
    fn default() -> Self {
        Self::new()
    }
}

impl RtpSession {
    /// Creates a new RTP session with default parameters (`rtp_session_create`).
    pub fn new() -> Self {
        Self::with_params(
            RTP_MAX_DROPOUT_DEFAULT,
            RTP_MAX_MISORDER_DEFAULT,
            RTP_MAX_SRC_DEFAULT,
            RTP_MAX_TIMEOUT_DEFAULT,
        )
    }

    /// Creates a new RTP session with custom reordering and source parameters
    /// (`rtp_session_create_custom`).
    pub fn with_params(
        max_dropout: u16,
        max_misorder: u16,
        max_src: u8,
        timeout: VlcTick,
    ) -> Self {
        Self {
            srcv: Vec::new(),
            ptv: Vec::new(),
            timeout,
            max_dropout,
            max_misorder: max_misorder.wrapping_neg(),
            max_src,
        }
    }

    /// Destroys the RTP session, releasing all active sources and payload types
    /// (`rtp_session_destroy`).
    pub fn destroy(mut self, logger: &mut dyn RtpLogger) {
        self.cleanup(logger);
    }

    fn cleanup(&mut self, logger: &mut dyn RtpLogger) {
        let mut sources = std::mem::take(&mut self.srcv);
        for src in sources.drain(..) {
            destroy_source(logger, &mut self.ptv, src);
        }
        for mut pt in self.ptv.drain(..) {
            pt.ops.release();
        }
    }

    /// Adds a payload type to the RTP session (`rtp_add_type`).
    ///
    /// Returns an error if `pt.meta.frequency == 0` or if sources are already active (`EBUSY`).
    pub fn add_type(&mut self, pt: RtpPt) -> VlcResult<()> {
        if pt.meta.frequency == 0 {
            return Err(VlcError::InvalidArg(
                "RTP payload clock frequency must be greater than 0".to_owned(),
            ));
        }
        if !self.srcv.is_empty() {
            return Err(VlcError::Generic(
                "EBUSY: cannot add RTP payload type while sources are active".to_owned(),
            ));
        }
        self.ptv.push(pt);
        Ok(())
    }

    /// Returns the number of active RTP sources.
    pub fn source_count(&self) -> usize {
        self.srcv.len()
    }

    /// Returns the number of registered RTP payload types.
    pub fn payload_type_count(&self) -> usize {
        self.ptv.len()
    }

    /// Returns a slice of currently active RTP sources.
    pub fn sources(&self) -> &[RtpSource] {
        &self.srcv
    }

    /// Returns the configured maximum forward dropout threshold.
    pub fn max_dropout(&self) -> u16 {
        self.max_dropout
    }

    /// Returns the configured raw `max_misorder` wraparound threshold.
    pub fn max_misorder_raw(&self) -> u16 {
        self.max_misorder
    }

    /// Returns the configured maximum simultaneous RTP sources.
    pub fn max_src(&self) -> u8 {
        self.max_src
    }

    /// Returns the configured source inactivity timeout.
    pub fn timeout(&self) -> VlcTick {
        self.timeout
    }

    /// Receives an RTP packet and queues it using the current monotonic clock (`rtp_queue`).
    pub fn queue(&mut self, logger: &mut dyn RtpLogger, block: VlcFrame) {
        let now = vlc_tick_now();
        self.queue_at(logger, block, now);
    }

    /// Receives an RTP packet and queues it using an explicit monotonic timestamp `now`.
    pub fn queue_at(&mut self, logger: &mut dyn RtpLogger, mut block: VlcFrame, now: VlcTick) {
        /* RTP header sanity checks (see RFC 3550) */
        if block.data.len() < RTP_MIN_HEADER_SIZE {
            return;
        }
        if (block.data[0] >> 6) != 2 {
            /* RTP version number */
            return;
        }

        /* Remove padding if present */
        if (block.data[0] & 0x20) != 0 {
            let padding = block.data[block.data.len() - 1] as usize;
            if padding == 0 || block.data.len() < RTP_MIN_HEADER_SIZE + padding {
                return; /* illegal value */
            }
            block.data.truncate(block.data.len() - padding);
        }

        let seq = rtp_seq(&block);
        let ssrc = rtp_ssrc(&block);

        /* In most cases, we know this source already */
        let mut src_idx: Option<usize> = None;
        let mut i = 0;
        while i < self.srcv.len() {
            if self.srcv[i].ssrc == ssrc {
                src_idx = Some(i);
                break;
            }

            /* RTP source garbage collection */
            if self.srcv[i].last_rx.saturating_add(self.timeout) < now {
                let expired = self.srcv.swap_remove(i);
                destroy_source(logger, &mut self.ptv, expired);
                continue;
            }
            i += 1;
        }

        let idx = match src_idx {
            None => {
                /* New source */
                if self.srcv.len() >= self.max_src as usize {
                    logger.log(RtpLogLevel::Warning, "too many RTP sessions");
                    return;
                }
                let src = RtpSource::new(logger, ssrc, seq);
                self.srcv.push(src);
                self.srcv.len() - 1
                /* Cannot compute jitter yet */
            }
            Some(idx) => {
                if let Some(pt_idx) = find_ptype_index(&self.ptv, &block) {
                    /* Recompute jitter estimate.
                     * That is computed from the RTP timestamps and the system clock.
                     * It is independent of RTP sequence. */
                    let freq = self.ptv[pt_idx].meta.frequency;
                    let ts = rtp_timestamp(&block) as i64;
                    let src = &mut self.srcv[idx];
                    let mut d = samples_from_vlc_tick(now.saturating_sub(src.last_rx), freq);
                    d -= ts - (src.last_ts as i64);
                    if d < 0 {
                        d = d.wrapping_neg();
                    }
                    let delta = ((d - (src.jitter as i64)) + 8) >> 4;
                    src.jitter = ((src.jitter as i64) + delta) as u32;
                }
                idx
            }
        };

        let src = &mut self.srcv[idx];
        src.last_rx = now;
        block.pts = now; /* store reception time until dequeued */
        src.last_ts = rtp_timestamp(&block);

        /* Check sequence number.
         * NOTE: the sequence number is per-source,
         * but is independent from the payload type. */
        let delta_u = seq.wrapping_sub(src.max_seq);
        let delta_s = delta_u as i16;
        let out_of_window = if delta_s >= 0 {
            delta_u > self.max_dropout
        } else {
            delta_u < self.max_misorder
        };

        if out_of_window {
            logger.log(
                RtpLogLevel::Debug,
                &format!("sequence discontinuity (got: {seq}, expected: {})", src.max_seq),
            );
            if seq == src.bad_seq {
                let next = seq.wrapping_add(1);
                src.max_seq = next;
                src.bad_seq = next;
                /* Matches C: uint16_t last_seq = seq - 0x7fffe (truncated to u16) */
                src.last_seq = (seq as u32).wrapping_sub(0x7fffe) as u16;
                logger.log(RtpLogLevel::Warning, "sequence resynchronized");
                src.blocks.clear();
            } else {
                src.bad_seq = seq.wrapping_add(1);
                return;
            }
        } else if delta_s >= 0 {
            src.max_seq = seq.wrapping_add(1);
        }

        /* Queues the block in sequence order,
         * hence there is a single queue for all payload types. */
        let mut insert_pos = src.blocks.len();
        for (pos, prev) in src.blocks.iter().enumerate() {
            let cmp = seq.wrapping_sub(rtp_seq(prev)) as i16;
            if cmp < 0 {
                insert_pos = pos;
                break;
            }
            if cmp == 0 {
                logger.log(
                    RtpLogLevel::Debug,
                    &format!("duplicate packet (sequence: {seq})"),
                );
                return; /* duplicate */
            }
        }
        src.blocks.insert(insert_pos, block);
    }

    /// Dequeues RTP packets ready at `now` and passes them to payload decoders (`rtp_dequeue`).
    ///
    /// Returns `Some(deadline)` with the earliest pending packet deadline if any packets remain
    /// buffered, or `None` if all queues are empty.
    pub fn dequeue(&mut self, logger: &mut dyn RtpLogger, now: VlcTick) -> Option<VlcTick> {
        let mut earliest_deadline = VLC_TICK_MAX;
        let mut pending = false;
        let min_wait = vlc_tick_from_ms(RTP_MIN_JITTER_WAIT_MS);

        for src in &mut self.srcv {
            while let Some(block) = src.blocks.front() {
                let next_expected = src.last_seq.wrapping_add(1);
                let seq_diff = rtp_seq(block).wrapping_sub(next_expected) as i16;
                if seq_diff <= 0 {
                    /* Next (or earlier) block ready, no need to wait */
                    decode_packet(logger, &mut self.ptv, src);
                    continue;
                }

                /* Wait for 3 times the inter-arrival delay variance (about 99.7%
                 * match for random gaussian jitter). */
                let mut deadline = match find_ptype_index(&self.ptv, block) {
                    Some(pt_idx) => {
                        let freq = self.ptv[pt_idx].meta.frequency;
                        vlc_tick_from_samples(3_i64 * (src.jitter as i64), freq)
                    }
                    None => 0, /* no jitter estimate with no frequency :( */
                };

                /* Make sure we wait at least for 25 msec */
                if deadline < min_wait {
                    deadline = min_wait;
                }

                /* Block reception time was stored in block.pts */
                deadline = deadline.saturating_add(block.pts);
                if now >= deadline {
                    decode_packet(logger, &mut self.ptv, src);
                    continue;
                }

                if earliest_deadline > deadline {
                    earliest_deadline = deadline;
                }
                pending = true; /* packet pending in buffer */
                break;
            }
        }

        if pending {
            Some(earliest_deadline)
        } else {
            None
        }
    }

    /// C-compatible wrapper around [`RtpSession::dequeue`] matching `bool rtp_dequeue(...)`.
    pub fn rtp_dequeue(
        &mut self,
        logger: &mut dyn RtpLogger,
        now: VlcTick,
        deadlinep: &mut VlcTick,
    ) -> bool {
        match self.dequeue(logger, now) {
            Some(deadline) => {
                *deadlinep = deadline;
                true
            }
            None => {
                *deadlinep = VLC_TICK_MAX;
                false
            }
        }
    }
}

impl Drop for RtpSession {
    fn drop(&mut self) {
        if !self.srcv.is_empty() || !self.ptv.is_empty() {
            let mut noop = NoopLogger;
            self.cleanup(&mut noop);
        }
    }
}

fn find_ptype_index(ptv: &[RtpPt], block: &VlcFrame) -> Option<usize> {
    let ptype = rtp_ptype(block);
    ptv.iter().position(|pt| pt.meta.number == ptype)
}

fn destroy_source(logger: &mut dyn RtpLogger, ptv: &mut [RtpPt], mut source: RtpSource) {
    logger.log(
        RtpLogLevel::Debug,
        &format!("removing RTP source ({:08x})", source.ssrc),
    );
    if let (Some(idx), Some(opaque)) = (source.pt_index.take(), source.pt_opaque.take()) {
        if let Some(pt) = ptv.get_mut(idx) {
            pt.ops.destroy(&pt.meta, opaque);
        }
    }
    source.blocks.clear();
}

/// Decodes one RTP packet from the head of `src.blocks` (`rtp_decode`).
fn decode_packet(logger: &mut dyn RtpLogger, ptv: &mut [RtpPt], src: &mut RtpSource) {
    let mut block = match src.blocks.pop_front() {
        Some(b) => b,
        None => return,
    };

    /* Discontinuity detection */
    let seq = rtp_seq(&block);
    let delta_seq = seq.wrapping_sub(src.last_seq.wrapping_add(1));
    if delta_seq != 0 {
        if delta_seq >= 0x8000 {
            /* Trash too late packets (and PIM Assert duplicates) */
            logger.log(
                RtpLogLevel::Debug,
                &format!("ignoring late packet (sequence: {seq})"),
            );
            return;
        }
        logger.log(RtpLogLevel::Warning, &format!("{delta_seq} packet(s) lost"));
        block.flags |= VLC_FRAME_FLAG_DISCONTINUITY;
    }
    src.last_seq = seq;

    /* Match the payload type */
    let pt_idx = match find_ptype_index(ptv, &block) {
        Some(idx) => idx,
        None => {
            logger.log(
                RtpLogLevel::Debug,
                &format!("unknown payload ({})", rtp_ptype(&block)),
            );
            return;
        }
    };

    if src.pt_index != Some(pt_idx) {
        /* Change the active payload type for this source. */
        if let (Some(old_idx), Some(old_opaque)) = (src.pt_index.take(), src.pt_opaque.take()) {
            if let Some(old_pt) = ptv.get_mut(old_idx) {
                old_pt.ops.destroy(&old_pt.meta, old_opaque);
            }
        }

        let new_opaque = ptv[pt_idx].ops.init(&ptv[pt_idx].meta);
        src.pt_index = Some(pt_idx);
        src.pt_opaque = Some(new_opaque);
    }

    /* Computes the PTS from the RTP timestamp and payload RTP frequency.
     * DTS is unknown. Also, while the clock frequency depends on the payload
     * format, a single source MUST only use payloads of a chosen frequency.
     * Otherwise it would be impossible to compute consistent timestamps. */
    let timestamp = rtp_timestamp(&block);
    let ts_delta = timestamp.wrapping_sub(src.ref_rtp) as i32;
    let ticks = vlc_tick_from_samples(ts_delta as i64, ptv[pt_idx].meta.frequency);

    block.pts = src.ref_ntp.wrapping_add(ticks);
    /* TODO: proper inter-medias/sessions sync (using RTCP-SR) */
    src.ref_ntp = block.pts;
    src.ref_rtp = timestamp;

    /* CSRC count */
    let mut skip = RTP_MIN_HEADER_SIZE + ((block.data[0] & 0x0F) as usize) * 4;

    /* Extension header (ignored for now) */
    if (block.data[0] & 0x10) != 0 {
        skip += 4;
        if block.data.len() < skip {
            return;
        }
        let ext_len_words =
            u16::from_be_bytes([block.data[skip - 2], block.data[skip - 1]]) as usize;
        skip += 4 * ext_len_words;
    }

    if block.data.len() < skip {
        return;
    }

    let pktinfo = RtpPktInfo {
        m: (block.data[1] >> 7) != 0,
    };

    block.data.drain(..skip);

    let pt = &mut ptv[pt_idx];
    if let Some(opaque) = src.pt_opaque.as_deref_mut() {
        pt.ops.decode(&pt.meta, opaque, block, &pktinfo);
    }
}

/// Top-level C-named wrapper for [`RtpSession::new`].
pub fn rtp_session_create() -> RtpSession {
    RtpSession::new()
}

/// Top-level C-named wrapper for [`RtpSession::with_params`].
pub fn rtp_session_create_custom(
    max_dropout: u16,
    max_misorder: u16,
    max_src: u8,
    timeout: VlcTick,
) -> RtpSession {
    RtpSession::with_params(max_dropout, max_misorder, max_src, timeout)
}

/// Top-level C-named wrapper for [`RtpSession::destroy`].
pub fn rtp_session_destroy(logger: &mut dyn RtpLogger, session: RtpSession) {
    session.destroy(logger);
}

/// Top-level C-named wrapper for [`RtpSession::add_type`].
pub fn rtp_add_type(ses: &mut RtpSession, pt: RtpPt) -> VlcResult<()> {
    ses.add_type(pt)
}

/// Top-level C-named wrapper for [`RtpSession::queue`].
pub fn rtp_queue(logger: &mut dyn RtpLogger, session: &mut RtpSession, block: VlcFrame) {
    session.queue(logger, block);
}

/// Top-level C-named wrapper for [`RtpSession::rtp_dequeue`].
pub fn rtp_dequeue(
    logger: &mut dyn RtpLogger,
    session: &mut RtpSession,
    now: VlcTick,
    deadlinep: &mut VlcTick,
) -> bool {
    session.rtp_dequeue(logger, now, deadlinep)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct TestLogger {
        entries: Vec<(RtpLogLevel, String)>,
    }

    impl RtpLogger for TestLogger {
        fn log(&mut self, level: RtpLogLevel, msg: &str) {
            self.entries.push((level, msg.to_owned()));
        }
    }

    #[derive(Default)]
    struct RecorderState {
        inits: usize,
        destroys: usize,
        releases: usize,
        decoded: Vec<(u8, VlcFrame, RtpPktInfo)>,
    }

    struct RecordingPtOps {
        state: Rc<RefCell<RecorderState>>,
        id: u8,
    }

    impl RtpPtOps for RecordingPtOps {
        fn init(&mut self, _pt: &RtpPtMeta) -> Box<dyn Any> {
            self.state.borrow_mut().inits += 1;
            Box::new(self.id)
        }

        fn destroy(&mut self, _pt: &RtpPtMeta, _data: Box<dyn Any>) {
            self.state.borrow_mut().destroys += 1;
        }

        fn decode(
            &mut self,
            _pt: &RtpPtMeta,
            data: &mut dyn Any,
            block: VlcFrame,
            info: &RtpPktInfo,
        ) {
            let instance_id = *data.downcast_ref::<u8>().unwrap_or(&self.id);
            self.state
                .borrow_mut()
                .decoded
                .push((instance_id, block, *info));
        }

        fn release(&mut self) {
            self.state.borrow_mut().releases += 1;
        }
    }

    fn make_rtp_packet(
        version: u8,
        padding: bool,
        extension: bool,
        csrc_count: u8,
        marker: bool,
        ptype: u8,
        seq: u16,
        ts: u32,
        ssrc: u32,
        payload: &[u8],
    ) -> VlcFrame {
        let mut buf = Vec::with_capacity(12 + payload.len());
        let b0 = (version << 6)
            | (u8::from(padding) << 5)
            | (u8::from(extension) << 4)
            | (csrc_count & 0x0F);
        let b1 = (u8::from(marker) << 7) | (ptype & 0x7F);
        buf.push(b0);
        buf.push(b1);
        buf.extend_from_slice(&seq.to_be_bytes());
        buf.extend_from_slice(&ts.to_be_bytes());
        buf.extend_from_slice(&ssrc.to_be_bytes());
        buf.extend_from_slice(payload);
        VlcFrame::new(buf)
    }

    #[test]
    fn test_session_creation_and_add_type_validation() {
        let mut ses = rtp_session_create();
        assert_eq!(ses.max_dropout(), RTP_MAX_DROPOUT_DEFAULT);
        assert_eq!(ses.max_misorder_raw(), RTP_MAX_MISORDER_DEFAULT.wrapping_neg());
        assert_eq!(ses.max_src(), RTP_MAX_SRC_DEFAULT);
        assert_eq!(ses.timeout(), RTP_MAX_TIMEOUT_DEFAULT);

        let state = Rc::new(RefCell::new(RecorderState::default()));
        let bad_pt = RtpPt::new(
            0,
            96,
            0,
            Box::new(RecordingPtOps {
                state: Rc::clone(&state),
                id: 1,
            }),
        );
        assert!(matches!(rtp_add_type(&mut ses, bad_pt), Err(VlcError::InvalidArg(_))));

        let good_pt = RtpPt::new(
            90_000,
            96,
            0,
            Box::new(RecordingPtOps {
                state: Rc::clone(&state),
                id: 1,
            }),
        );
        assert!(rtp_add_type(&mut ses, good_pt).is_ok());
        assert_eq!(ses.payload_type_count(), 1);

        let mut logger = TestLogger::default();
        let pkt = make_rtp_packet(2, false, false, 0, false, 96, 1, 1000, 0x1234_5678, b"abc");
        ses.queue_at(&mut logger, pkt, 1_000_000);
        assert_eq!(ses.source_count(), 1);

        let second_pt = RtpPt::new(
            48_000,
            97,
            2,
            Box::new(RecordingPtOps {
                state: Rc::clone(&state),
                id: 2,
            }),
        );
        assert!(matches!(
            rtp_add_type(&mut ses, second_pt),
            Err(VlcError::Generic(_))
        ));
    }

    #[test]
    fn test_queue_validation_padding_and_duplicate() {
        let state = Rc::new(RefCell::new(RecorderState::default()));
        let mut ses = rtp_session_create_custom(3000, 100, 1, vlc_tick_from_sec(5));
        ses.add_type(RtpPt::new(
            90_000,
            96,
            0,
            Box::new(RecordingPtOps {
                state: Rc::clone(&state),
                id: 1,
            }),
        ))
        .unwrap();

        let mut logger = TestLogger::default();
        let t0 = 10_000_000;

        // Too short (< 12 bytes)
        ses.queue_at(&mut logger, VlcFrame::new(vec![0x80; 11]), t0);
        assert_eq!(ses.source_count(), 0);

        // Wrong RTP version (version 1)
        let bad_ver = make_rtp_packet(1, false, false, 0, false, 96, 10, 100, 0xAA, b"x");
        ses.queue_at(&mut logger, bad_ver, t0);
        assert_eq!(ses.source_count(), 0);

        // Illegal padding == 0
        let bad_pad0 = make_rtp_packet(2, true, false, 0, false, 96, 10, 100, 0xAA, &[1, 2, 0]);
        ses.queue_at(&mut logger, bad_pad0, t0);
        assert_eq!(ses.source_count(), 0);

        // Valid padding = 2 bytes stripped -> payload "hi"
        let good_pad = make_rtp_packet(2, true, false, 0, true, 96, 10, 100, 0xAA, &[b'h', b'i', 0, 2]);
        ses.queue_at(&mut logger, good_pad, t0);
        assert_eq!(ses.source_count(), 1);
        assert_eq!(ses.sources()[0].queued_len(), 1);

        // Duplicate sequence 10 is dropped
        let dup = make_rtp_packet(2, false, false, 0, false, 96, 10, 100, 0xAA, b"dup");
        ses.queue_at(&mut logger, dup, t0 + 1_000);
        assert_eq!(ses.sources()[0].queued_len(), 1);

        // Second SSRC exceeds max_src = 1
        let extra_src = make_rtp_packet(2, false, false, 0, false, 96, 1, 100, 0xBB, b"z");
        ses.queue_at(&mut logger, extra_src, t0 + 2_000);
        assert_eq!(ses.source_count(), 1);

        let mut deadline = 0;
        assert!(!rtp_dequeue(&mut logger, &mut ses, t0 + 2_000, &mut deadline));
        assert_eq!(deadline, VLC_TICK_MAX);
        let decoded = &state.borrow().decoded;
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].1.data, b"hi");
        assert!(decoded[0].2.m);
    }

    #[test]
    fn test_reordering_loss_timeout_and_resync() {
        let state = Rc::new(RefCell::new(RecorderState::default()));
        let mut ses = rtp_session_create_custom(100, 20, 2, vlc_tick_from_sec(5));
        ses.add_type(RtpPt::new(
            90_000,
            96,
            0,
            Box::new(RecordingPtOps {
                state: Rc::clone(&state),
                id: 1,
            }),
        ))
        .unwrap();

        let mut logger = TestLogger::default();
        let t0 = 5_000_000;
        let ssrc = 0x1122_3344;

        // Receive 100, 102, 101 -> should reorder cleanly into 100, 101, 102
        ses.queue_at(
            &mut logger,
            make_rtp_packet(2, false, false, 0, false, 96, 100, 90_000, ssrc, b"p100"),
            t0,
        );
        ses.queue_at(
            &mut logger,
            make_rtp_packet(2, false, false, 0, false, 96, 102, 93_000, ssrc, b"p102"),
            t0 + 1_000,
        );
        ses.queue_at(
            &mut logger,
            make_rtp_packet(2, false, false, 0, false, 96, 101, 91_500, ssrc, b"p101"),
            t0 + 2_000,
        );

        let mut deadline = 0;
        assert!(!rtp_dequeue(&mut logger, &mut ses, t0 + 2_000, &mut deadline));
        assert_eq!(state.borrow().decoded.len(), 3);
        assert_eq!(state.borrow().decoded[0].1.data, b"p100");
        assert_eq!(state.borrow().decoded[1].1.data, b"p101");
        assert_eq!(state.borrow().decoded[2].1.data, b"p102");
        assert_eq!(state.borrow().decoded[2].1.flags & VLC_FRAME_FLAG_DISCONTINUITY, 0);

        // Skip 103, send 104: must wait >= 25ms before declaring loss
        let t_gap = t0 + 10_000;
        ses.queue_at(
            &mut logger,
            make_rtp_packet(2, false, false, 0, false, 96, 104, 96_000, ssrc, b"p104"),
            t_gap,
        );
        assert!(rtp_dequeue(&mut logger, &mut ses, t_gap + vlc_tick_from_ms(10), &mut deadline));
        assert!(deadline >= t_gap + vlc_tick_from_ms(25));
        assert_eq!(state.borrow().decoded.len(), 3);

        assert!(!rtp_dequeue(&mut logger, &mut ses, deadline, &mut deadline));
        assert_eq!(state.borrow().decoded.len(), 4);
        assert_eq!(state.borrow().decoded[3].1.data, b"p104");
        assert_ne!(
            state.borrow().decoded[3].1.flags & VLC_FRAME_FLAG_DISCONTINUITY,
            0
        );

        // Forward jump beyond max_dropout=100: 5000 dropped (sets bad_seq=5001), 5001 resyncs
        ses.queue_at(
            &mut logger,
            make_rtp_packet(2, false, false, 0, false, 96, 5000, 200_000, ssrc, b"bad1"),
            t_gap + 50_000,
        );
        assert_eq!(ses.sources()[0].queued_len(), 0);
        ses.queue_at(
            &mut logger,
            make_rtp_packet(2, false, false, 0, false, 96, 5001, 203_000, ssrc, b"resync"),
            t_gap + 51_000,
        );
        assert_eq!(ses.sources()[0].queued_len(), 1);
    }

    #[test]
    fn test_header_extension_csrc_and_pts_progression() {
        let state = Rc::new(RefCell::new(RecorderState::default()));
        let mut ses = rtp_session_create();
        ses.add_type(RtpPt::new(
            90_000,
            96,
            0,
            Box::new(RecordingPtOps {
                state: Rc::clone(&state),
                id: 1,
            }),
        ))
        .unwrap();

        let mut logger = TestLogger::default();
        let t0 = 1_000_000;
        let ssrc = 0xCAFE_BABE;

        // First packet at RTP ts = 90_000
        ses.queue_at(
            &mut logger,
            make_rtp_packet(2, false, false, 0, false, 96, 1, 90_000, ssrc, b"one"),
            t0,
        );

        // Second packet with 1 CSRC (4 bytes) + 1-word extension header (4 + 4 bytes), RTP ts = 99_000 (+100 ms)
        let mut ext_payload = Vec::new();
        ext_payload.extend_from_slice(&0xDEAD_BEEF_u32.to_be_bytes()); // 1 CSRC
        ext_payload.extend_from_slice(&0xBEDE_u16.to_be_bytes()); // extension profile
        ext_payload.extend_from_slice(&1_u16.to_be_bytes()); // 1 x 32-bit extension word
        ext_payload.extend_from_slice(&0x1122_3344_u32.to_be_bytes()); // extension data
        ext_payload.extend_from_slice(b"two");
        ses.queue_at(
            &mut logger,
            make_rtp_packet(2, false, true, 1, true, 96, 2, 99_000, ssrc, &ext_payload),
            t0 + 100_000,
        );

        assert!(ses.dequeue(&mut logger, t0 + 100_000).is_none());
        let st = state.borrow();
        assert_eq!(st.decoded.len(), 2);
        assert_eq!(st.decoded[0].1.data, b"one");
        assert_eq!(st.decoded[1].1.data, b"two");
        assert!(st.decoded[1].2.m);
        assert_eq!(
            st.decoded[1].1.pts - st.decoded[0].1.pts,
            vlc_tick_from_ms(100)
        );
    }

    #[test]
    fn test_source_gc_payload_switch_and_destroy() {
        let state = Rc::new(RefCell::new(RecorderState::default()));
        let mut ses = rtp_session_create_custom(3000, 100, 1, vlc_tick_from_sec(2));
        ses.add_type(RtpPt::new(
            90_000,
            96,
            0,
            Box::new(RecordingPtOps {
                state: Rc::clone(&state),
                id: 1,
            }),
        ))
        .unwrap();
        ses.add_type(RtpPt::new(
            90_000,
            97,
            0,
            Box::new(RecordingPtOps {
                state: Rc::clone(&state),
                id: 2,
            }),
        ))
        .unwrap();

        let mut logger = TestLogger::default();
        let t0 = 1_000_000;

        // Source 1 uses PT 96 then switches to PT 97
        ses.queue_at(
            &mut logger,
            make_rtp_packet(2, false, false, 0, false, 96, 1, 1000, 0x01, b"a"),
            t0,
        );
        ses.queue_at(
            &mut logger,
            make_rtp_packet(2, false, false, 0, false, 97, 2, 2000, 0x01, b"b"),
            t0 + 10_000,
        );
        assert!(ses.dequeue(&mut logger, t0 + 10_000).is_none());
        assert_eq!(state.borrow().inits, 2);
        assert_eq!(state.borrow().destroys, 1);
        assert_eq!(state.borrow().decoded[0].0, 1);
        assert_eq!(state.borrow().decoded[1].0, 2);

        // After timeout (> 2s), SSRC 0x01 is garbage-collected when SSRC 0x02 arrives
        ses.queue_at(
            &mut logger,
            make_rtp_packet(2, false, false, 0, false, 96, 5, 3000, 0x02, b"c"),
            t0 + 3_000_000,
        );
        assert_eq!(ses.source_count(), 1);
        assert_eq!(ses.sources()[0].ssrc(), 0x02);
        assert_eq!(state.borrow().destroys, 2);

        assert!(ses.dequeue(&mut logger, t0 + 3_000_000).is_none());
        assert_eq!(state.borrow().inits, 3);

        rtp_session_destroy(&mut logger, ses);
        assert_eq!(state.borrow().destroys, 3);
        assert_eq!(state.borrow().releases, 2);
    }
}
