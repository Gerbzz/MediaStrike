//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_scte.h`
//! ("TS Demux SCTE section decoders/handlers").
//!
//! Upstream provenance:
//! - Original file: `modules/demux/mpeg/ts_scte.h` (including constants and
//!   priority helper from `#include "../../codec/scte18.h"`, and callback
//!   contracts implemented in `modules/demux/mpeg/ts_scte.c`)
//! - Copyright (C) 2004-2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later as distributed in `videolan/vlc`.

use std::fmt;

use crate::prelude::*;

/// SCTE-18 Emergency Alert System (EAS) SI base PID (`SCTE18_SI_BASE_PID`).
pub const SCTE18_SI_BASE_PID: u16 = 0x1FFB;

/// SCTE-18 Cable Emergency Alert table ID (`SCTE18_TABLE_ID`).
pub const SCTE18_TABLE_ID: u8 = 0xD8;

/// Human-readable SCTE-18 description (`SCTE18_DESCRIPTION`).
pub const SCTE18_DESCRIPTION: &str = "Emergency Alert Messaging for Cable";

/// SCTE-18 FourCC codec identifier (`VLC_CODEC_SCTE_18`).
pub const VLC_CODEC_SCTE_18: VlcFourcc = VlcFourcc::from_bytes(*b"SC18");

/// SCTE-27 subtitling FourCC codec identifier (`VLC_CODEC_SCTE_27`).
pub const VLC_CODEC_SCTE_27: VlcFourcc = VlcFourcc::from_bytes(*b"SC27");

/// SCTE-18 EAS priority: test message (`EAS_PRIORITY_TEST`).
pub const EAS_PRIORITY_TEST: u8 = 0;
/// SCTE-18 EAS priority: low (`EAS_PRIORITY_LOW`).
pub const EAS_PRIORITY_LOW: u8 = 3;
/// SCTE-18 EAS priority: medium (`EAS_PRIORITY_MEDIUM`).
pub const EAS_PRIORITY_MEDIUM: u8 = 7;
/// SCTE-18 EAS priority: high (`EAS_PRIORITY_HIGH`).
pub const EAS_PRIORITY_HIGH: u8 = 11;
/// SCTE-18 EAS priority: maximum (`EAS_PRIORITY_MAX`).
pub const EAS_PRIORITY_MAX: u8 = 15;

/// Minimum SCTE-18 payload length inspected by `scte18_get_EAS_priority`.
pub const SCTE18_MIN_BUFFER_SIZE: usize = 17;

/// SCTE-18 Emergency Alert System priority classification (`codec/scte18.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum EasPriority {
    Test,
    Low,
    Medium,
    High,
    Max,
    Other(u8),
}

impl EasPriority {
    /// Converts a 4-bit SCTE-18 `alert_priority` value into [`EasPriority`].
    pub const fn from_u8(value: u8) -> Self {
        match value & 0x0F {
            EAS_PRIORITY_TEST => Self::Test,
            EAS_PRIORITY_LOW => Self::Low,
            EAS_PRIORITY_MEDIUM => Self::Medium,
            EAS_PRIORITY_HIGH => Self::High,
            EAS_PRIORITY_MAX => Self::Max,
            other => Self::Other(other),
        }
    }

    /// Returns the raw 4-bit priority value.
    pub const fn as_u8(self) -> u8 {
        match self {
            Self::Test => EAS_PRIORITY_TEST,
            Self::Low => EAS_PRIORITY_LOW,
            Self::Medium => EAS_PRIORITY_MEDIUM,
            Self::High => EAS_PRIORITY_HIGH,
            Self::Max => EAS_PRIORITY_MAX,
            Self::Other(v) => v & 0x0F,
        }
    }

    /// Returns `true` if this priority triggers TS demux EAS forwarding
    /// (`EAS_PRIORITY_HIGH` or `EAS_PRIORITY_MAX`).
    pub const fn is_urgent(self) -> bool {
        matches!(self, Self::High | Self::Max)
    }
}

impl fmt::Display for EasPriority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Test => f.write_str("test (0)"),
            Self::Low => f.write_str("low (3)"),
            Self::Medium => f.write_str("medium (7)"),
            Self::High => f.write_str("high (11)"),
            Self::Max => f.write_str("max (15)"),
            Self::Other(v) => write!(f, "other ({v})"),
        }
    }
}

/// Extracts the 4-bit EAS alert priority from a raw SCTE-18 section payload
/// without full decoding (`scte18_get_EAS_priority`).
///
/// Returns `None` if `buffer` is shorter than 17 bytes, has a non-zero
/// `protocol_version` (`buffer[0] != 0`), or is truncated before the priority
/// field.
pub fn scte18_get_eas_priority(buffer: &[u8]) -> Option<u8> {
    if buffer.len() < SCTE18_MIN_BUFFER_SIZE || buffer[0] != 0 {
        return None;
    }

    let mut offset: usize = 6;
    let eas_code_len = usize::from(*buffer.get(offset)?);
    offset = offset.checked_add(eas_code_len + 1)?;
    if offset >= buffer.len() {
        return None;
    }

    let noa_len = usize::from(buffer[offset]);
    offset = offset.checked_add(noa_len + 1)?;
    offset = offset.checked_add(1 + 4 + 2 + 1)?;
    if offset >= buffer.len() {
        return None;
    }

    Some(buffer[offset] & 0x0F)
}

/// C-compatible alias for [`scte18_get_eas_priority`] returning `-1` on error
/// (`scte18_get_EAS_priority`).
#[allow(non_snake_case)]
pub fn scte18_get_EAS_priority(buffer: &[u8]) -> i32 {
    match scte18_get_eas_priority(buffer) {
        Some(priority) => i32::from(priority),
        None => -1,
    }
}

/// Decoded PSI section chain node passed to [`SCTE18_Section_Callback`]
/// (`dvbpsi_psi_section_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SctePsiSection {
    /// Section payload slice (`p_payload_start..p_payload_end`).
    pub payload: Vec<u8>,
    /// Next section in the table chain (`p_next`).
    pub next: Option<Box<SctePsiSection>>,
}

impl SctePsiSection {
    /// Creates a single PSI section node from its payload bytes.
    pub fn new(payload: Vec<u8>) -> Self {
        Self {
            payload,
            next: None,
        }
    }

    /// Creates a PSI section node chained to `next`.
    pub fn with_next(payload: Vec<u8>, next: SctePsiSection) -> Self {
        Self {
            payload,
            next: Some(Box::new(next)),
        }
    }

    /// Iterates over this section and all following sections in `next` order.
    pub fn iter(&self) -> SctePsiSectionIter<'_> {
        SctePsiSectionIter {
            current: Some(self),
        }
    }
}

/// Iterator over linked [`SctePsiSection`] nodes.
pub struct SctePsiSectionIter<'a> {
    current: Option<&'a SctePsiSection>,
}

impl<'a> Iterator for SctePsiSectionIter<'a> {
    type Item = &'a SctePsiSection;

    fn next(&mut self) -> Option<Self::Item> {
        let node = self.current?;
        self.current = node.next.as_deref();
        Some(node)
    }
}

/// PID classification relevant to [`SCTE18_Section_Callback`] (`ts_pid_t::type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SctePidType {
    /// PSIP PID carrying ATSC/SCTE tables (`TYPE_PSIP`).
    Psip,
    /// Any non-PSIP PID.
    #[default]
    Other,
}

/// Elementary stream entry attached to a PSIP PID (`ts_es_t` in `p_psip->p_eas_es`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scte18EsEntry {
    /// Registered `es_out_id_t` handle (`p_es->id`), `None` before `es_out_Add`.
    pub es_id: Option<u64>,
    /// Elementary stream codec (`p_es->fmt.i_codec`), typically [`VLC_CODEC_SCTE_18`].
    pub codec: VlcFourcc,
    /// Elementary stream category (`p_es->fmt.i_cat`).
    pub category: EsCategory,
    /// Current program PCR (`p_es->p_program->pcr.i_current`).
    pub pcr_current: VlcTick,
    /// Whether this ES has been activated via `ES_OUT_SET_ES_STATE`.
    pub enabled: bool,
}

impl Scte18EsEntry {
    /// Creates a new un-registered SCTE-18 EAS elementary stream entry.
    pub const fn new(pcr_current: VlcTick) -> Self {
        Self {
            es_id: None,
            codec: VLC_CODEC_SCTE_18,
            category: EsCategory::Data,
            pcr_current,
            enabled: false,
        }
    }
}

/// PSIP PID state passed as `p_cb_data` (`ts_pid_t *p_base_pid`) to
/// [`SCTE18_Section_Callback`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scte18BasePid {
    /// PID type (`p_pid->type`); must be [`SctePidType::Psip`] for EAS handling.
    pub pid_type: SctePidType,
    /// List of EAS elementary streams (`p_psip->p_eas_es`).
    pub eas_es: Vec<Scte18EsEntry>,
}

/// Output sink interface representing `demux_t::out` (`es_out_t`) and logging
/// for [`SCTE18_Section_Callback`] and [`SCTE27_Section_Callback`].
pub trait ScteDemuxOut {
    /// Registers an elementary stream (`es_out_Add`) and returns its handle.
    fn add_es(&mut self, es_index: usize, codec: VlcFourcc, category: EsCategory) -> Option<u64>;

    /// Enables or disables an elementary stream (`ES_OUT_SET_ES_STATE`).
    fn set_es_state(&mut self, es_id: u64, enabled: bool);

    /// Emits a demuxed SCTE frame (`es_out_Send`).
    fn send_frame(&mut self, es_id: u64, frame: VlcFrame);

    /// Optional debug message sink (`msg_Dbg`).
    fn log_debug(&mut self, _msg: &str) {}
}

/// Converts a 90 kHz timestamp to `VlcTick` without `VLC_TICK_0` offset (`FROM_SCALE_NZ`).
#[inline]
const fn from_scale_nz(x: i64) -> VlcTick {
    ((x as i128 * 100) / 9) as VlcTick
}

/// Converts a 90 kHz timestamp to `VlcTick` anchored at `VLC_TICK_0` (`FROM_SCALE`).
#[inline]
const fn from_scale(x: i64) -> VlcTick {
    VLC_TICK_0.saturating_add(from_scale_nz(x))
}

/// SCTE-18 section callback (`SCTE18_Section_Callback` in `modules/demux/mpeg/ts_scte.h`).
///
/// Processes chained PSI sections on a PSIP PID, checks each section's
/// priority via [`scte18_get_EAS_priority`], forwards alerts with
/// [`EAS_PRIORITY_HIGH`] or [`EAS_PRIORITY_MAX`] to every EAS ES in `base_pid`,
/// lazily registers unregistered ES handles, activates their ES state, and tags
/// emitted frames with `pcr_current`.
///
/// Returns the total number of frames forwarded to `out`.
pub fn scte18_section_callback<O: ScteDemuxOut>(
    out: &mut O,
    section: Option<&SctePsiSection>,
    base_pid: &mut Scte18BasePid,
) -> usize {
    if base_pid.pid_type != SctePidType::Psip || base_pid.eas_es.is_empty() {
        return 0;
    }

    let Some(first_section) = section else {
        return 0;
    };

    let mut sent_count = 0usize;
    for sec in first_section.iter() {
        let priority = scte18_get_EAS_priority(&sec.payload);
        out.log_debug(&format!("Received EAS Alert with priority {priority}"));

        if priority != i32::from(EAS_PRIORITY_HIGH) && priority != i32::from(EAS_PRIORITY_MAX) {
            continue;
        }

        for (idx, es) in base_pid.eas_es.iter_mut().enumerate() {
            let es_id = match es.es_id {
                Some(id) => id,
                None => match out.add_es(idx, es.codec, es.category) {
                    Some(id) => {
                        es.es_id = Some(id);
                        id
                    }
                    None => continue,
                },
            };

            let mut frame = VlcFrame::new(sec.payload.clone());
            frame.pts = es.pcr_current;
            frame.dts = es.pcr_current;

            out.set_es_state(es_id, true);
            es.enabled = true;
            out.send_frame(es_id, frame);
            sent_count += 1;
        }
    }

    sent_count
}

/// C-compatible symbol alias for [`scte18_section_callback`] (`SCTE18_Section_Callback`).
#[allow(non_snake_case)]
pub fn SCTE18_Section_Callback<O: ScteDemuxOut>(
    out: &mut O,
    section: Option<&SctePsiSection>,
    base_pid: &mut Scte18BasePid,
) -> usize {
    scte18_section_callback(out, section, base_pid)
}

/// Stream state passed as `p_pes_cb_data` (`ts_stream_t *`) to
/// [`SCTE27_Section_Callback`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scte27StreamContext {
    /// Registered `es_out_id_t` handle (`p_pes->p_es->id`).
    pub es_id: Option<u64>,
    /// Elementary stream codec (`p_pes->p_es->fmt.i_codec`), must be [`VLC_CODEC_SCTE_27`].
    pub codec: VlcFourcc,
    /// Current program PCR (`p_pes->p_es->p_program->pcr.i_current`).
    pub pcr_current: VlcTick,
}

impl Scte27StreamContext {
    /// Creates a new SCTE-27 stream context with [`VLC_CODEC_SCTE_27`].
    pub const fn new(es_id: Option<u64>, pcr_current: VlcTick) -> Self {
        Self {
            es_id,
            codec: VLC_CODEC_SCTE_27,
            pcr_current,
        }
    }
}

/// Extracts the SCTE-27 display timestamp from `section_data`, falling back to
/// `pcr_current` for immediate messages, non-zero segments, or truncated headers.
///
/// Mirrors the truncated 32-bit 90 kHz PTS extraction and rollover adjustment
/// (`display_in + FROM_SCALE_NZ(1 << 32)`) from `modules/demux/mpeg/ts_scte.c`.
pub fn scte27_extract_pts(section_data: &[u8], pcr_current: VlcTick) -> VlcTick {
    let mut date = pcr_current;
    if section_data.len() < 4 {
        return date;
    }

    let mut index: u16 = 0;
    let mut offset: usize = 4;

    if (section_data[3] & 0x40) != 0 {
        if section_data.len() <= 8 {
            return date;
        }
        index = (u16::from(section_data[7] & 0x0F) << 8) | u16::from(section_data[8]);
        offset += 5;
    }

    if index == 0 && section_data.len() > offset + 8 {
        let is_immediate = (section_data[offset + 3] & 0x40) != 0;
        if !is_immediate {
            let pts_raw = u32::from_be_bytes([
                section_data[offset + 4],
                section_data[offset + 5],
                section_data[offset + 6],
                section_data[offset + 7],
            ]);
            let display_in = from_scale(i64::from(pts_raw));
            if display_in < date {
                date = display_in.saturating_add(from_scale_nz(1_i64 << 32));
            } else {
                date = display_in;
            }
        }
    }

    date
}

/// SCTE-27 section callback (`SCTE27_Section_Callback` in `modules/demux/mpeg/ts_scte.h`).
///
/// Validates that `stream.codec == VLC_CODEC_SCTE_27`, extracts the embedded
/// display timestamp via [`scte27_extract_pts`], and sends `section_data` as a
/// `VlcFrame` (`pts == dts`) if `section_data` is non-empty and `stream.es_id`
/// is assigned.
///
/// Returns `Ok(true)` if a frame was sent, `Ok(false)` if skipped (empty
/// section or unassigned ES), or `Err(VlcError::InvalidArg)` if the stream codec
/// is not [`VLC_CODEC_SCTE_27`].
pub fn scte27_section_callback<O: ScteDemuxOut>(
    out: &mut O,
    section_data: &[u8],
    payload_data: &[u8],
    stream: &Scte27StreamContext,
) -> VlcResult<bool> {
    let _ = payload_data;
    if stream.codec != VLC_CODEC_SCTE_27 {
        return Err(VlcError::InvalidArg(format!(
            "SCTE27_Section_Callback expected codec {}, got {}",
            VLC_CODEC_SCTE_27, stream.codec
        )));
    }

    let Some(es_id) = stream.es_id else {
        return Ok(false);
    };
    if section_data.is_empty() {
        return Ok(false);
    }

    let date = scte27_extract_pts(section_data, stream.pcr_current);
    let mut frame = VlcFrame::new(section_data.to_vec());
    frame.pts = date;
    frame.dts = date;
    out.send_frame(es_id, frame);
    Ok(true)
}

/// C-compatible symbol alias for [`scte27_section_callback`] (`SCTE27_Section_Callback`).
#[allow(non_snake_case)]
pub fn SCTE27_Section_Callback<O: ScteDemuxOut>(
    out: &mut O,
    section_data: &[u8],
    payload_data: &[u8],
    stream: &Scte27StreamContext,
) -> VlcResult<bool> {
    scte27_section_callback(out, section_data, payload_data, stream)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct MockDemuxOut {
        next_id: u64,
        fail_add: bool,
        added: Vec<(usize, VlcFourcc, EsCategory)>,
        states: Vec<(u64, bool)>,
        sent: Vec<(u64, VlcFrame)>,
        logs: Vec<String>,
    }

    impl ScteDemuxOut for MockDemuxOut {
        fn add_es(&mut self, es_index: usize, codec: VlcFourcc, category: EsCategory) -> Option<u64> {
            self.added.push((es_index, codec, category));
            if self.fail_add {
                return None;
            }
            self.next_id += 1;
            Some(self.next_id)
        }

        fn set_es_state(&mut self, es_id: u64, enabled: bool) {
            self.states.push((es_id, enabled));
        }

        fn send_frame(&mut self, es_id: u64, frame: VlcFrame) {
            self.sent.push((es_id, frame));
        }

        fn log_debug(&mut self, msg: &str) {
            self.logs.push(msg.to_string());
        }
    }

    fn build_scte18_payload(eas_code: &[u8], noa_text: &[u8], priority: u8) -> Vec<u8> {
        let mut buf = vec![0u8; 6];
        buf.push(eas_code.len() as u8);
        buf.extend_from_slice(eas_code);
        buf.push(noa_text.len() as u8);
        buf.extend_from_slice(noa_text);
        buf.extend_from_slice(&[0u8; 8]); // 1 + 4 + 2 + 1 bytes before priority
        buf.push(0xA0 | (priority & 0x0F));
        while buf.len() < SCTE18_MIN_BUFFER_SIZE {
            buf.push(0);
        }
        buf
    }

    #[test]
    fn test_scte18_constants_and_priority_parser() {
        assert_eq!(SCTE18_SI_BASE_PID, 0x1FFB);
        assert_eq!(SCTE18_TABLE_ID, 0xD8);
        assert_eq!(VLC_CODEC_SCTE_18, VlcFourcc::from_bytes(*b"SC18"));
        assert_eq!(VLC_CODEC_SCTE_27, VlcFourcc::from_bytes(*b"SC27"));

        let high = build_scte18_payload(b"TOR", b"Warning", EAS_PRIORITY_HIGH);
        assert_eq!(scte18_get_EAS_priority(&high), 11);
        assert!(EasPriority::from_u8(11).is_urgent());
        assert!(!EasPriority::from_u8(EAS_PRIORITY_MEDIUM).is_urgent());

        // Non-zero protocol version and truncated payloads must return -1 / None.
        let mut bad_proto = high.clone();
        bad_proto[0] = 1;
        assert_eq!(scte18_get_EAS_priority(&bad_proto), -1);
        assert_eq!(scte18_get_eas_priority(&high[..10]), None);
    }

    #[test]
    fn test_scte18_section_callback_filters_and_registers_es() {
        let mut out = MockDemuxOut::default();
        let low_sec = SctePsiSection::new(build_scte18_payload(b"EAN", b"Test", EAS_PRIORITY_LOW));
        let max_sec = SctePsiSection::new(build_scte18_payload(b"TOR", b"Alert", EAS_PRIORITY_MAX));
        let chain = SctePsiSection::with_next(low_sec.payload.clone(), max_sec.clone());

        // Non-PSIP PID is ignored.
        let mut non_psip = Scte18BasePid {
            pid_type: SctePidType::Other,
            eas_es: vec![Scte18EsEntry::new(5_000)],
        };
        assert_eq!(SCTE18_Section_Callback(&mut out, Some(&chain), &mut non_psip), 0);
        assert!(out.sent.is_empty());

        // When ES registration fails (`add_es` returns `None`), no frame is emitted.
        out.fail_add = true;
        let mut fail_psip = Scte18BasePid {
            pid_type: SctePidType::Psip,
            eas_es: vec![Scte18EsEntry::new(123_456)],
        };
        assert_eq!(SCTE18_Section_Callback(&mut out, Some(&chain), &mut fail_psip), 0);
        assert_eq!(fail_psip.eas_es[0].es_id, None);
        assert!(out.sent.is_empty());
        out.fail_add = false;
        out.added.clear();

        // PSIP PID filters out LOW and forwards MAX with lazy ES creation.
        let mut psip = Scte18BasePid {
            pid_type: SctePidType::Psip,
            eas_es: vec![Scte18EsEntry::new(123_456)],
        };
        let sent = SCTE18_Section_Callback(&mut out, Some(&chain), &mut psip);
        assert_eq!(sent, 1);
        assert_eq!(psip.eas_es[0].es_id, Some(1));
        assert!(psip.eas_es[0].enabled);
        assert_eq!(out.added, vec![(0, VLC_CODEC_SCTE_18, EsCategory::Data)]);
        assert_eq!(out.states, vec![(1, true)]);
        assert_eq!(out.sent.len(), 1);
        assert_eq!(out.sent[0].1.pts, 123_456);
        assert_eq!(out.sent[0].1.dts, 123_456);
        assert_eq!(out.sent[0].1.data, max_sec.payload);
        assert!(out.logs.iter().any(|m| m.contains("priority 15")));
    }

    #[test]
    fn test_scte27_immediate_and_non_segmented_pts() {
        let mut out = MockDemuxOut::default();
        let stream = Scte27StreamContext::new(Some(42), 1_000_000);

        // Non-segmented (section[3] & 0x40 == 0), offset = 4, immediate bit set (0x40).
        let mut immediate_sec = vec![0xC6, 0x00, 0x10, 0x00];
        immediate_sec.extend_from_slice(&[0x00, 0x00, 0x00, 0x40, 0x00, 0x00, 0x00, 0x01, 0xAA]);
        assert_eq!(
            SCTE27_Section_Callback(&mut out, &immediate_sec, &[], &stream),
            Ok(true)
        );
        assert_eq!(out.sent.len(), 1);
        assert_eq!(out.sent[0].1.pts, 1_000_000);

        // Non-immediate with 32-bit 90 kHz PTS = 180_000 (= 2 seconds -> 2_000_001 ticks).
        let mut timed_sec = vec![0xC6, 0x00, 0x10, 0x00];
        timed_sec.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
        timed_sec.extend_from_slice(&180_000u32.to_be_bytes());
        timed_sec.push(0xBB);
        assert_eq!(
            SCTE27_Section_Callback(&mut out, &timed_sec, &[], &stream),
            Ok(true)
        );
        assert_eq!(out.sent.len(), 2);
        assert_eq!(out.sent[1].1.pts, VLC_TICK_0 + 2_000_000);
        assert_eq!(out.sent[1].1.dts, VLC_TICK_0 + 2_000_000);
    }

    #[test]
    fn test_scte27_segmented_pts_and_32bit_wraparound() {
        let pcr = from_scale(0xFFFF_FFF0) + 1_000;
        // Segmented (0x40), segment 0 (bytes 7..=8 = 0x00, 0x00), offset = 9.
        let mut seg0 = vec![0xC6, 0x00, 0x20, 0x40, 0x00, 0x00, 0x00, 0x00, 0x00];
        seg0.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);
        seg0.extend_from_slice(&90_000u32.to_be_bytes()); // wrapped past 2^32
        seg0.push(0x01);

        let extracted = scte27_extract_pts(&seg0, pcr);
        assert_eq!(
            extracted,
            from_scale(90_000) + from_scale_nz(1_i64 << 32)
        );

        // Non-zero segment index (segment 1) keeps PCR current.
        let mut seg1 = seg0.clone();
        seg1[8] = 0x01;
        assert_eq!(scte27_extract_pts(&seg1, pcr), pcr);
    }

    #[test]
    fn test_scte27_callback_validation_and_empty_guards() {
        let mut out = MockDemuxOut::default();
        let bad_stream = Scte27StreamContext {
            es_id: Some(1),
            codec: VLC_CODEC_SCTE_18,
            pcr_current: 500,
        };
        assert!(matches!(
            SCTE27_Section_Callback(&mut out, &[0xC6, 0, 0, 0], &[], &bad_stream),
            Err(VlcError::InvalidArg(_))
        ));

        let no_es = Scte27StreamContext::new(None, 500);
        assert_eq!(
            SCTE27_Section_Callback(&mut out, &[0xC6, 0, 0, 0], &[], &no_es),
            Ok(false)
        );

        let valid = Scte27StreamContext::new(Some(7), 500);
        assert_eq!(SCTE27_Section_Callback(&mut out, &[], &[], &valid), Ok(false));
        assert!(out.sent.is_empty());
    }
}
