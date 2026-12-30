//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_hotfixes.h`:
//! MPEG-TS PAT/PMT-less stream probing and synthetic table fixup interfaces.
//!
//! Upstream provenance:
//! - File: `modules/demux/mpeg/ts_hotfixes.h`
//! - Copyright (C) 2014-2016 - VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Minimum elapsed DTS interval before a stream without a PAT is flagged as
/// missing its Program Association Table (`MIN_PAT_INTERVAL`, DVB is 500 ms).
pub const MIN_PAT_INTERVAL: VlcTick = vlc_tick_from_sec(1);

/// Default synthetic program number assigned by `MissingPATPMTFixup`.
pub const HOTFIX_DEFAULT_PROGRAM_NUMBER: u16 = 1234;

/// Preferred synthetic PMT PID assigned by `MissingPATPMTFixup` when free.
pub const HOTFIX_DEFAULT_PROGRAM_PID: u16 = 1337;

/// Minimum elementary stream PID searched when selecting a fallback PMT PID.
pub const HOTFIX_MIN_ES_PID: u16 = 0x0020;

/// Maximum elementary stream PID searched when selecting a fallback PMT PID.
pub const HOTFIX_MAX_ES_PID: u16 = 0x1FFE;

/// Null/invalid 13-bit MPEG-TS PID sentinel (`0x1FFF`).
pub const HOTFIX_NULL_PID: u16 = 0x1FFF;

const CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
const CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
const CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
const CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
const CODEC_ADTS: VlcFourcc = VlcFourcc::from_bytes(*b"ADTS");
const CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
const CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");

/// PAT detection state tracked during PES probing (`patfix_t::status`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PatFixStatus {
    /// Waiting to observe either a PAT or more than [`MIN_PAT_INTERVAL`] of DTS progress.
    #[default]
    Waiting,
    /// No PAT arrived within [`MIN_PAT_INTERVAL`]; synthetic PAT/PMT fixup is needed.
    Missing,
    /// A valid PAT was observed or synthetic fixup completed.
    Detected,
}

/// Demuxer state tracking missing-PAT detection and synthetic PCR selection (`patfix`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PatFixState {
    /// Current PAT detection status.
    pub status: PatFixStatus,
    /// First observed DTS on `timesource_pid`.
    pub first_dts: VlcTick,
    /// PID used as the DTS clock reference while waiting for a PAT (`0` if unset).
    pub timesource_pid: u16,
    /// True when the chosen PCR PID has no adaptation-field PCRs (`b_pcrhasnopcrfield`).
    pub pcr_has_no_pcr_field: bool,
}

impl PatFixState {
    /// Creates an initialized `PatFixState` in [`PatFixStatus::Waiting`].
    pub const fn new() -> Self {
        Self {
            status: PatFixStatus::Waiting,
            first_dts: VLC_TICK_INVALID,
            timesource_pid: 0,
            pcr_has_no_pcr_field: false,
        }
    }

    /// Updates PAT-missing detection from a valid DTS observed on `pid`.
    pub fn track_dts(&mut self, pid: u16, dts: VlcTick) {
        if dts == VLC_TICK_INVALID {
            return;
        }
        if self.timesource_pid == 0 {
            self.first_dts = dts;
            self.timesource_pid = pid;
        } else if self.timesource_pid == pid && self.status == PatFixStatus::Waiting {
            if dts.saturating_sub(self.first_dts) > MIN_PAT_INTERVAL {
                self.status = PatFixStatus::Missing;
            }
        }
    }
}

/// Codec and timing metadata discovered by probing PES payloads (`ts_pid_t::probed`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ProbedPesInfo {
    /// Detected VLC codec fourcc (`i_fourcc`), or `VlcFourcc(0)` if unknown.
    pub fourcc: VlcFourcc,
    /// Original container/framing fourcc (`i_original_fourcc`, e.g. `ADTS`).
    pub original_fourcc: VlcFourcc,
    /// Elementary stream category (`i_cat`).
    pub category: EsCategory,
    /// PES `stream_id` byte (`i_stream_id`).
    pub stream_id: u8,
    /// Number of adaptation-field PCR timestamps seen on this PID.
    pub pcr_count: u32,
    /// Number of PES DTS timestamps seen on this PID.
    pub dts_count: u32,
}

/// Self-contained PID descriptor used by [`probe_pes`] and [`missing_pat_pmt_fixup`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct HotfixPid {
    /// 13-bit MPEG-TS PID value (`i_pid`).
    pub pid: u16,
    /// Whether packets for this PID have been observed (`SEEN(pid)`).
    pub seen: bool,
    /// Whether this PID has already been assigned as a PMT PID (`TYPE_PMT`).
    pub is_pmt: bool,
    /// Probed elementary stream metadata (`probed`).
    pub probed: ProbedPesInfo,
}

impl HotfixPid {
    /// Constructs a new [`HotfixPid`] for a 13-bit PID number.
    pub const fn new(pid: u16) -> Self {
        Self {
            pid: pid & HOTFIX_NULL_PID,
            seen: false,
            is_pmt: false,
            probed: ProbedPesInfo {
                fourcc: VlcFourcc(0),
                original_fourcc: VlcFourcc(0),
                category: EsCategory::Unknown,
                stream_id: 0,
                pcr_count: 0,
                dts_count: 0,
            },
        }
    }
}

/// Synthetic PAT/PMT layout computed by [`missing_pat_pmt_fixup`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SyntheticPatPmtFixup {
    /// Assigned MPEG program number.
    pub program_number: u16,
    /// Assigned PMT PID.
    pub program_pid: u16,
    /// Selected PCR PID (or [`HOTFIX_NULL_PID`] if none available).
    pub pcr_pid: u16,
    /// Whether the selected PCR PID lacks adaptation-field PCRs.
    pub pcr_has_no_pcr_field: bool,
    /// Probed ES PIDs included in the synthetic PMT.
    pub es_pids: Vec<u16>,
}

/// Self-contained demuxer context for MPEG-TS PAT/PMT hotfix operations (`demux_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TsHotfixContext {
    /// Tracked TS PIDs (`p_sys->pids`).
    pub pids: Vec<HotfixPid>,
    /// PAT-missing state machine (`p_sys->patfix`).
    pub patfix: PatFixState,
}

impl TsHotfixContext {
    /// Creates an empty [`TsHotfixContext`].
    pub fn new() -> Self {
        Self {
            pids: Vec::new(),
            patfix: PatFixState::new(),
        }
    }

    /// Finds a PID entry by 13-bit PID number.
    pub fn get_pid(&self, pid: u16) -> Option<&HotfixPid> {
        let masked = pid & HOTFIX_NULL_PID;
        self.pids.iter().find(|entry| entry.pid == masked)
    }

    /// Finds a mutable PID entry by 13-bit PID number, or inserts one if absent.
    pub fn get_or_insert_pid(&mut self, pid: u16) -> &mut HotfixPid {
        let masked = pid & HOTFIX_NULL_PID;
        if let Some(idx) = self.pids.iter().position(|entry| entry.pid == masked) {
            return &mut self.pids[idx];
        }
        self.pids.push(HotfixPid::new(masked));
        let last = self.pids.len() - 1;
        &mut self.pids[last]
    }
}

/// Trait mirror of the C header interface in `modules/demux/mpeg/ts_hotfixes.h`.
pub trait TsHotfixes {
    /// Probes a single TS packet's PES header and payload on `pid` (`ProbePES`).
    fn probe_pes(&mut self, pid: &mut HotfixPid, pkt: &VlcFrame);

    /// Synthesizes a PAT and PMT from probed PIDs when the stream lacks them
    /// (`MissingPATPMTFixup`).
    fn missing_pat_pmt_fixup(&mut self) -> VlcResult<()>;
}

impl TsHotfixes for TsHotfixContext {
    fn probe_pes(&mut self, pid: &mut HotfixPid, pkt: &VlcFrame) {
        probe_pes(self, pid, pkt);
    }

    fn missing_pat_pmt_fixup(&mut self) -> VlcResult<()> {
        let _ = missing_pat_pmt_fixup(self);
        Ok(())
    }
}

/// Parses a 33-bit PES PTS/DTS timestamp field encoded across 5 bytes.
fn parse_pes_timestamp(bytes: &[u8]) -> Option<VlcTick> {
    if bytes.len() < 5 {
        return None;
    }
    if (bytes[0] & 0x01) == 0 || (bytes[2] & 0x01) == 0 || (bytes[4] & 0x01) == 0 {
        return None;
    }
    let ts90khz = (((bytes[0] as i64 >> 1) & 0x07) << 30)
        | ((bytes[1] as i64) << 22)
        | (((bytes[2] as i64 >> 1) & 0x7F) << 15)
        | ((bytes[3] as i64) << 7)
        | ((bytes[4] as i64 >> 1) & 0x7F);
    Some(VLC_TICK_0.saturating_add((ts90khz.saturating_mul(100)) / 9))
}

/// Computes `(payload_offset, has_pcr)` for an MPEG-TS packet buffer.
fn ts_header_and_af_size(pkt: &[u8]) -> Option<(usize, bool)> {
    if pkt.len() < 4 || pkt[0] != 0x47 {
        return None;
    }
    let afc = (pkt[3] >> 4) & 0x03;
    match afc {
        0x01 => Some((4, false)),
        0x03 => {
            if pkt.len() < 5 {
                return None;
            }
            let af_len = pkt[4] as usize;
            let has_pcr = af_len >= 7 && pkt.len() >= 12 && (pkt[5] & 0x10) != 0;
            let skip = 5usize.saturating_add(af_len);
            if skip <= pkt.len() {
                Some((skip, has_pcr))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Probes a TS packet's PES header and elementary stream signature to populate
/// `pid.probed` and advance `ctx.patfix` (`ProbePES`).
pub fn probe_pes(ctx: &mut TsHotfixContext, pid: &mut HotfixPid, pkt: &VlcFrame) {
    let buf = pkt.data.as_slice();
    let Some((skip, has_pcr)) = ts_header_and_af_size(buf) else {
        return;
    };

    pid.seen = true;
    if has_pcr {
        pid.probed.pcr_count = pid.probed.pcr_count.saturating_add(1);
    }

    let pes = &buf[skip..];
    // Minimum PES start code + stream_id + packet_length + optional header flags.
    if pes.len() < 9 || pes[0] != 0x00 || pes[1] != 0x00 || pes[2] != 0x01 {
        return;
    }

    let stream_id = pes[3];
    // Require MPEG-2 PES header marker bits (`10xxxxxx`).
    if (pes[6] & 0xC0) != 0x80 {
        return;
    }
    let pts_dts_flags = (pes[7] >> 6) & 0x03;
    let header_data_len = pes[8] as usize;
    let pes_header_size = 9usize.saturating_add(header_data_len);
    if pes.len() < pes_header_size {
        return;
    }

    let mut dts = pkt.dts;
    if pts_dts_flags == 0x03 && header_data_len >= 10 {
        if let Some(parsed_dts) = parse_pes_timestamp(&pes[14..19]) {
            dts = parsed_dts;
        }
    } else if pts_dts_flags == 0x02 && header_data_len >= 5 && dts == VLC_TICK_INVALID {
        if let Some(parsed_pts) = parse_pes_timestamp(&pes[9..14]) {
            dts = parsed_pts;
        }
    }

    if dts != VLC_TICK_INVALID {
        pid.probed.dts_count = pid.probed.dts_count.saturating_add(1);
    }

    if pid.probed.fourcc == VlcFourcc(0) {
        if pes.len() < pes_header_size + 4 {
            return;
        }
        let payload = &pes[pes_header_size..];
        pid.probed.stream_id = stream_id;

        if stream_id == 0xBD {
            if payload.starts_with(b"\x7F\xFE\x80\x01") {
                pid.probed.fourcc = CODEC_DTS;
                pid.probed.category = EsCategory::Audio;
            } else if payload.starts_with(b"\x0B\x77") {
                pid.probed.fourcc = CODEC_EAC3;
                pid.probed.category = EsCategory::Audio;
            }
        } else if (0xC0..=0xDF).contains(&stream_id) {
            pid.probed.category = EsCategory::Audio;
            if payload[0] == 0xFF
                && (payload[1] & 0xE0) == 0xE0
                && (payload[1] & 0x18) != 0x08
                && (payload[1] & 0x06) != 0x00
            {
                pid.probed.fourcc = CODEC_MPGA;
            } else if payload[0] == 0xFF && (payload[1] & 0xF6) == 0xF0 {
                pid.probed.fourcc = CODEC_MP4A;
                pid.probed.original_fourcc = CODEC_ADTS;
            }
        } else if (0xE0..=0xEF).contains(&stream_id) {
            pid.probed.category = EsCategory::Video;
            if payload.starts_with(b"\x00\x00\x00\x01") {
                pid.probed.fourcc = CODEC_H264;
            } else if payload.starts_with(b"\x00\x00\x01") {
                pid.probed.fourcc = CODEC_MPGV;
            }
        }
    }

    ctx.patfix.track_dts(pid.pid, dts);
}

/// C-compatible alias for [`probe_pes`] (`ProbePES`).
#[allow(non_snake_case)]
pub fn ProbePES(ctx: &mut TsHotfixContext, pid: &mut HotfixPid, pkt: &VlcFrame) {
    probe_pes(ctx, pid, pkt);
}

/// Selects a free PMT PID, picks the best PCR PID candidate from probed ES
/// streams, and marks the synthetic PMT PID in `ctx` (`MissingPATPMTFixup`).
///
/// Returns `None` if no seen PID has a probed codec fourcc.
pub fn missing_pat_pmt_fixup(ctx: &mut TsHotfixContext) -> Option<SyntheticPatPmtFixup> {
    let mut program_pid = HOTFIX_DEFAULT_PROGRAM_PID;
    if ctx.get_pid(program_pid).is_some_and(|p| p.seen) {
        let found = (HOTFIX_MIN_ES_PID..=HOTFIX_MAX_ES_PID)
            .find(|&candidate| !ctx.get_pid(candidate).is_some_and(|p| p.seen));
        program_pid = found.unwrap_or(HOTFIX_MAX_ES_PID);
    }

    let mut cand_audio: Option<&HotfixPid> = None;
    let mut cand_dts: Option<&HotfixPid> = None;
    let mut cand_any: Option<&HotfixPid> = None;
    let mut es_pids = Vec::new();

    for pid in &ctx.pids {
        if !pid.seen || pid.probed.fourcc == VlcFourcc(0) {
            continue;
        }
        if pid.probed.category == EsCategory::Audio
            && cand_audio
                .map(|best| best.probed.dts_count > pid.probed.dts_count)
                .unwrap_or(true)
        {
            cand_audio = Some(pid);
        }
        if cand_dts.is_none()
            && cand_audio.is_none_or(|best| best.pid != pid.pid)
            && pid.probed.dts_count > 0
        {
            cand_dts = Some(pid);
        }
        if cand_any.is_none() {
            cand_any = Some(pid);
        }
        es_pids.push(pid.pid);
    }

    if es_pids.is_empty() {
        return None;
    }

    let chosen = cand_audio.or(cand_dts).or(cand_any)?;
    let pcr_pid = chosen.pid;
    let pcr_has_no_pcr_field = chosen.probed.pcr_count < 1;

    ctx.patfix.pcr_has_no_pcr_field = pcr_has_no_pcr_field;
    ctx.patfix.status = PatFixStatus::Detected;

    let pmt_entry = ctx.get_or_insert_pid(program_pid);
    pmt_entry.is_pmt = true;

    Some(SyntheticPatPmtFixup {
        program_number: HOTFIX_DEFAULT_PROGRAM_NUMBER,
        program_pid,
        pcr_pid,
        pcr_has_no_pcr_field,
        es_pids,
    })
}

/// C-compatible alias for [`missing_pat_pmt_fixup`] (`MissingPATPMTFixup`).
#[allow(non_snake_case)]
pub fn MissingPATPMTFixup(ctx: &mut TsHotfixContext) -> Option<SyntheticPatPmtFixup> {
    missing_pat_pmt_fixup(ctx)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ts_pes_packet(pid: u16, stream_id: u8, dts_90khz: Option<i64>, es_payload: &[u8]) -> VlcFrame {
        let mut pkt = vec![0x47, ((pid >> 8) as u8 & 0x1F) | 0x40, (pid & 0xFF) as u8, 0x10];
        pkt.extend_from_slice(&[0x00, 0x00, 0x01, stream_id, 0x00, 0x00, 0x80]);
        if let Some(dts) = dts_90khz {
            pkt.push(0xC0); // PTS + DTS
            pkt.push(10);
            let mut ts = [0u8; 5];
            ts[0] = 0x31 | (((dts >> 30) as u8 & 0x07) << 1);
            ts[1] = ((dts >> 22) & 0xFF) as u8;
            ts[2] = 0x01 | (((dts >> 15) as u8 & 0x7F) << 1);
            ts[3] = ((dts >> 7) & 0xFF) as u8;
            ts[4] = 0x01 | (((dts as u8) & 0x7F) << 1);
            pkt.extend_from_slice(&ts);
            ts[0] = (ts[0] & 0x0F) | 0x10;
            pkt.extend_from_slice(&ts);
        } else {
            pkt.push(0x00);
            pkt.push(0);
        }
        pkt.extend_from_slice(es_payload);
        VlcFrame::new(pkt)
    }

    #[test]
    fn min_pat_interval_is_one_second() {
        assert_eq!(MIN_PAT_INTERVAL, CLOCK_FREQ);
        assert_eq!(ms_from_vlc_tick(MIN_PAT_INTERVAL), 1_000);
    }

    #[test]
    fn probe_pes_detects_h264_and_triggers_missing_pat_after_interval() {
        let mut ctx = TsHotfixContext::new();
        let mut pid = HotfixPid::new(0x0100);

        let pkt1 = make_ts_pes_packet(0x0100, 0xE0, Some(90_000), b"\x00\x00\x00\x01\x67\x42");
        ProbePES(&mut ctx, &mut pid, &pkt1);

        assert!(pid.seen);
        assert_eq!(pid.probed.category, EsCategory::Video);
        assert_eq!(pid.probed.fourcc, CODEC_H264);
        assert_eq!(pid.probed.dts_count, 1);
        assert_eq!(ctx.patfix.status, PatFixStatus::Waiting);

        let pkt2 = make_ts_pes_packet(0x0100, 0xE0, Some(270_000), b"\x00\x00\x00\x01\x65");
        ProbePES(&mut ctx, &mut pid, &pkt2);

        assert_eq!(pid.probed.dts_count, 2);
        assert_eq!(ctx.patfix.status, PatFixStatus::Missing);
    }

    #[test]
    fn probe_pes_detects_adts_aac_audio() {
        let mut ctx = TsHotfixContext::new();
        let mut pid = HotfixPid::new(0x0101);

        let pkt = make_ts_pes_packet(0x0101, 0xC0, Some(45_000), &[0xFF, 0xF1, 0x50, 0x80]);
        probe_pes(&mut ctx, &mut pid, &pkt);

        assert_eq!(pid.probed.category, EsCategory::Audio);
        assert_eq!(pid.probed.fourcc, CODEC_MP4A);
        assert_eq!(pid.probed.original_fourcc, CODEC_ADTS);
        assert_eq!(pid.probed.stream_id, 0xC0);
    }

    #[test]
    fn missing_pat_pmt_fixup_selects_audio_pcr_and_avoids_seen_pmt_pid() {
        let mut ctx = TsHotfixContext::new();

        let mut collision = HotfixPid::new(HOTFIX_DEFAULT_PROGRAM_PID);
        collision.seen = true;
        ctx.pids.push(collision);

        let mut video = HotfixPid::new(0x0100);
        let v_pkt = make_ts_pes_packet(0x0100, 0xE0, Some(90_000), b"\x00\x00\x00\x01\x67");
        probe_pes(&mut ctx, &mut video, &v_pkt);
        ctx.pids.push(video);

        let mut audio = HotfixPid::new(0x0101);
        let a_pkt = make_ts_pes_packet(0x0101, 0xBD, Some(90_000), b"\x0B\x77\x00\x00");
        probe_pes(&mut ctx, &mut audio, &a_pkt);
        ctx.pids.push(audio);

        let fixup = MissingPATPMTFixup(&mut ctx).expect("expected synthetic PAT/PMT plan");
        assert_eq!(fixup.program_number, HOTFIX_DEFAULT_PROGRAM_NUMBER);
        assert_eq!(fixup.program_pid, HOTFIX_MIN_ES_PID);
        assert_eq!(fixup.pcr_pid, 0x0101);
        assert!(fixup.pcr_has_no_pcr_field);
        assert_eq!(fixup.es_pids, vec![0x0100, 0x0101]);
        assert!(ctx.get_pid(fixup.program_pid).is_some_and(|p| p.is_pmt));
    }
}
