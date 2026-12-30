//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/ts_scte.c`
//! (with companion declarations from `modules/demux/mpeg/ts_scte.h`,
//! `modules/codec/scte18.h`, `modules/demux/mpeg/timestamps.h`,
//! `modules/demux/mpeg/ts_pid.h`, and `modules/demux/mpeg/ts_streams_private.h`).
//!
//! Transport Stream SCTE section decoders/handlers:
//! - SCTE-18 (Emergency Alert Messaging for Cable / EAS) PSI section callback
//!   that filters alerts by priority (`EAS_PRIORITY_HIGH` / `EAS_PRIORITY_MAX`),
//!   lazily registers elementary streams, enables ES output, and forwards
//!   payload frames timestamped with the program's current PCR.
//! - SCTE-27 (Subtitling / graphics) section callback that extracts the
//!   optional segmented truncated 32-bit 90 kHz PTS, handles 32-bit PTS
//!   wrap-around relative to the current PCR, and forwards the section frame.
//!
//! Upstream provenance:
//! - Source: `modules/demux/mpeg/ts_scte.c` (120 LOC), VideoLAN / VLC
//! - Copyright (C) 2004-2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// FourCC identifying SCTE-18 Emergency Alert System streams (`VLC_CODEC_SCTE_18`).
pub const VLC_CODEC_SCTE_18: VlcFourcc = VlcFourcc::from_bytes(*b"SC18");

/// FourCC identifying SCTE-27 subtitle/graphics streams (`VLC_CODEC_SCTE_27`).
pub const VLC_CODEC_SCTE_27: VlcFourcc = VlcFourcc::from_bytes(*b"SC27");

/// ATSC/SCTE-18 SI base PID (`SCTE18_SI_BASE_PID`).
pub const SCTE18_SI_BASE_PID: u16 = 0x1FFB;

/// SCTE-18 table ID (`SCTE18_TABLE_ID`).
pub const SCTE18_TABLE_ID: u8 = 0xD8;

/// Human-readable SCTE-18 description (`SCTE18_DESCRIPTION`).
pub const SCTE18_DESCRIPTION: &str = "Emergency Alert Messaging for Cable";

/// SCTE-18 EAS priority level: Test (`EAS_PRIORITY_TEST`).
pub const EAS_PRIORITY_TEST: i32 = 0;
/// SCTE-18 EAS priority level: Low (`EAS_PRIORITY_LOW`).
pub const EAS_PRIORITY_LOW: i32 = 3;
/// SCTE-18 EAS priority level: Medium (`EAS_PRIORITY_MEDIUM`).
pub const EAS_PRIORITY_MEDIUM: i32 = 7;
/// SCTE-18 EAS priority level: High (`EAS_PRIORITY_HIGH`).
pub const EAS_PRIORITY_HIGH: i32 = 11;
/// SCTE-18 EAS priority level: Maximum (`EAS_PRIORITY_MAX`).
pub const EAS_PRIORITY_MAX: i32 = 15;

/// Section header bit indicating multi-segment SCTE-27 section (`p_buffer[3] & 0x40`).
pub const SCTE27_SEGMENTATION_FLAG: u8 = 0x40;

/// SCTE-27 message flag indicating immediate display (`p_buffer[offset + 3] & 0x40`).
pub const SCTE27_IMMEDIATE_FLAG: u8 = 0x40;

/// 32-bit 90 kHz timestamp wrap period in `VlcTick` microseconds (`FROM_SCALE_NZ(1ll << 32)`).
pub const SCTE27_PTS_WRAP_NZ: VlcTick = from_scale_nz(1i64 << 32);

/// Converts a 90 kHz timestamp delta into `VlcTick` microseconds (`FROM_SCALE_NZ`).
pub const fn from_scale_nz(x: i64) -> VlcTick {
    x.saturating_mul(100) / 9
}

/// Converts a 90 kHz timestamp into a `VlcTick` anchored at `VLC_TICK_0` (`FROM_SCALE`).
pub const fn from_scale(x: i64) -> VlcTick {
    VLC_TICK_0.saturating_add(from_scale_nz(x))
}

/// Named SCTE-18 Emergency Alert System priority levels (`modules/codec/scte18.h`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum EasPriority {
    Test = 0,
    Low = 3,
    Medium = 7,
    High = 11,
    Max = 15,
}

impl EasPriority {
    /// Converts a raw 4-bit priority nibble into a known [`EasPriority`].
    pub const fn from_raw(value: i32) -> Option<Self> {
        match value {
            EAS_PRIORITY_TEST => Some(Self::Test),
            EAS_PRIORITY_LOW => Some(Self::Low),
            EAS_PRIORITY_MEDIUM => Some(Self::Medium),
            EAS_PRIORITY_HIGH => Some(Self::High),
            EAS_PRIORITY_MAX => Some(Self::Max),
            _ => None,
        }
    }

    /// Returns `true` for high-urgency alerts forwarded by [`scte18_section_callback`].
    pub const fn is_forwarded_alert(self) -> bool {
        matches!(self, Self::High | Self::Max)
    }
}

/// Extracts the 4-bit EAS priority from an SCTE-18 section payload without full decoding
/// (`scte18_get_EAS_priority`).
///
/// Returns `-1` if the buffer is too short, protocol version (`buffer[0]`) is non-zero,
/// or variable-length fields overrun `buffer.len()`.
pub fn scte18_get_eas_priority(buffer: &[u8]) -> i32 {
    if buffer.len() < 17 || buffer[0] != 0 {
        return -1;
    }

    let mut offset: usize = 6;
    let eas_code_len = buffer[offset] as usize;
    offset = match offset.checked_add(eas_code_len + 1) {
        Some(v) if v < buffer.len() => v,
        _ => return -1,
    };

    let noa_len = buffer[offset] as usize;
    offset = match offset.checked_add(noa_len + 1 + 1 + 4 + 2 + 1) {
        Some(v) if v < buffer.len() => v,
        _ => return -1,
    };

    (buffer[offset] & 0x0f) as i32
}

/// Opaque elementary stream output handle (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsOutId(pub usize);

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
}

impl TsEsFormat {
    pub const fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        Self { category, codec }
    }
}

/// Program Clock Reference tracking state (`ts_pmt_t::pcr`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TsPcrState {
    pub i_current: VlcTick,
    pub i_first: VlcTick,
    pub i_first_dts: VlcTick,
    pub i_pcroffset: VlcTick,
    pub b_disable: bool,
    pub b_fix_done: bool,
}

/// Program Map Table metadata (`ts_pmt_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TsPmt {
    pub i_number: i32,
    pub pcr: TsPcrState,
}

/// Elementary stream descriptor (`ts_es_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsEs {
    pub program: TsPmt,
    pub fmt: TsEsFormat,
    pub id: Option<EsOutId>,
}

impl TsEs {
    pub fn new(fmt: TsEsFormat, program: TsPmt) -> Self {
        Self {
            program,
            fmt,
            id: None,
        }
    }
}

/// PID classification (`ts_pid_type_t`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TsPidType {
    #[default]
    Free = 0,
    Cat = 1,
    Pat = 2,
    Pmt = 3,
    Stream = 4,
    Si = 5,
    Psip = 6,
}

/// PSIP table state associated with a PSIP PID (`ts_psip_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TsPsip {
    /// Elementary streams subscribed to EAS alerts (`p_eas_es` linked list in C).
    pub eas_es: Vec<TsEs>,
}

/// Transport stream PID descriptor (`ts_pid_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsPid {
    pub i_pid: u16,
    pub pid_type: TsPidType,
    pub psip: Option<TsPsip>,
}

impl TsPid {
    pub fn new_psip(pid: u16, psip: TsPsip) -> Self {
        Self {
            i_pid: pid,
            pid_type: TsPidType::Psip,
            psip: Some(psip),
        }
    }
}

/// Transport stream PES/section stream wrapper (`ts_stream_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TsStream {
    pub p_es: TsEs,
    pub i_stream_type: u8,
}

/// Decoded PSI section payload (`dvbpsi_psi_section_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DvbpsiPsiSection {
    /// Slice between `p_payload_start` and `p_payload_end`.
    pub payload: Vec<u8>,
}

/// Output interface mirroring `es_out_*` and `msg_Dbg` calls from `ts_scte.c`.
pub trait ScteEsOut {
    /// `es_out_Add(p_demux->out, &p_es->fmt)`
    fn es_out_add(&mut self, fmt: &TsEsFormat) -> Option<EsOutId>;

    /// `es_out_Control(p_demux->out, ES_OUT_SET_ES_STATE, id, enabled)`
    fn es_out_set_es_state(&mut self, id: EsOutId, enabled: bool);

    /// `es_out_Send(p_demux->out, id, p_block)`
    fn es_out_send(&mut self, id: EsOutId, frame: VlcFrame);

    /// `msg_Dbg(p_demux, ...)`
    fn msg_dbg(&mut self, _message: &str) {}
}

/// In-memory [`ScteEsOut`] implementation recording ES registrations, state changes,
/// emitted frames, and debug logs.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RecordingScteEsOut {
    pub registered_formats: Vec<(EsOutId, TsEsFormat)>,
    pub state_changes: Vec<(EsOutId, bool)>,
    pub sent_frames: Vec<(EsOutId, VlcFrame)>,
    pub debug_logs: Vec<String>,
    pub reject_adds: bool,
    next_id: usize,
}

impl RecordingScteEsOut {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ScteEsOut for RecordingScteEsOut {
    fn es_out_add(&mut self, fmt: &TsEsFormat) -> Option<EsOutId> {
        if self.reject_adds {
            return None;
        }
        let id = EsOutId(self.next_id);
        self.next_id += 1;
        self.registered_formats.push((id, fmt.clone()));
        Some(id)
    }

    fn es_out_set_es_state(&mut self, id: EsOutId, enabled: bool) {
        self.state_changes.push((id, enabled));
    }

    fn es_out_send(&mut self, id: EsOutId, frame: VlcFrame) {
        self.sent_frames.push((id, frame));
    }

    fn msg_dbg(&mut self, message: &str) {
        self.debug_logs.push(message.to_string());
    }
}

/// Handles SCTE-18 Emergency Alert System PSI sections (`SCTE18_Section_Callback`).
///
/// For every section in `sections`, computes the EAS priority; only
/// [`EAS_PRIORITY_HIGH`] (11) and [`EAS_PRIORITY_MAX`] (15) alerts are forwarded
/// to each registered EAS elementary stream on the PSIP PID.
pub fn scte18_section_callback(
    es_out: &mut dyn ScteEsOut,
    sections: &[DvbpsiPsiSection],
    pid: &mut TsPid,
) {
    if pid.pid_type != TsPidType::Psip {
        return;
    }
    let Some(psip) = pid.psip.as_mut() else {
        return;
    };
    if psip.eas_es.is_empty() {
        return;
    }

    for section in sections {
        let priority = scte18_get_eas_priority(&section.payload);
        es_out.msg_dbg(&format!("Received EAS Alert with priority {priority}"));

        if priority != EAS_PRIORITY_HIGH && priority != EAS_PRIORITY_MAX {
            continue;
        }

        for es in &mut psip.eas_es {
            if es.id.is_none() {
                es.id = es_out.es_out_add(&es.fmt);
            }
            let Some(es_id) = es.id else {
                continue;
            };

            let mut frame = VlcFrame::new(section.payload.clone());
            let pcr = es.program.pcr.i_current;
            frame.dts = pcr;
            frame.pts = pcr;

            es_out.es_out_set_es_state(es_id, true);
            es_out.es_out_send(es_id, frame);
        }
    }
}

/// Extracts the display timestamp from an SCTE-27 section payload, falling back to
/// `current_pcr` when segmented (`segment_number != 0`), immediate, or truncated.
pub fn scte27_extract_pts(section_data: &[u8], current_pcr: VlcTick) -> VlcTick {
    let mut date = current_pcr;
    let mut segment_index: u16 = 0;
    let mut offset: usize = 4;

    if section_data.len() > 3 && (section_data[3] & SCTE27_SEGMENTATION_FLAG) != 0 {
        if section_data.len() > 8 {
            segment_index =
                (((section_data[7] & 0x0f) as u16) << 8) | (section_data[8] as u16);
        }
        offset += 5;
    }

    if segment_index == 0 && section_data.len() > offset + 8 {
        let is_immediate = (section_data[offset + 3] & SCTE27_IMMEDIATE_FLAG) != 0;
        if !is_immediate {
            let pts_32 = u32::from_be_bytes([
                section_data[offset + 4],
                section_data[offset + 5],
                section_data[offset + 6],
                section_data[offset + 7],
            ]);
            let display_in = from_scale(pts_32 as i64);
            date = if display_in < date {
                display_in.saturating_add(SCTE27_PTS_WRAP_NZ)
            } else {
                display_in
            };
        }
    }

    date
}

/// Handles SCTE-27 subtitling/graphics sections (`SCTE27_Section_Callback`).
///
/// Validates that the elementary stream uses [`VLC_CODEC_SCTE_27`], extracts any
/// non-immediate 32-bit truncated 90 kHz display PTS (adjusting for 32-bit wrap
/// against `pes.p_es.program.pcr.i_current`), and dispatches the section buffer
/// when `pes.p_es.id` is bound.
pub fn scte27_section_callback(
    es_out: &mut dyn ScteEsOut,
    section_data: &[u8],
    _payload_data: &[u8],
    pes: &TsStream,
) -> VlcResult<()> {
    if pes.p_es.fmt.codec != VLC_CODEC_SCTE_27 {
        return Err(VlcError::InvalidArg(format!(
            "expected SCTE-27 codec, got {}",
            pes.p_es.fmt.codec
        )));
    }

    let Some(es_id) = pes.p_es.id else {
        return Ok(());
    };

    let date = scte27_extract_pts(section_data, pes.p_es.program.pcr.i_current);
    let mut content = VlcFrame::new(section_data.to_vec());
    content.dts = date;
    content.pts = date;

    es_out.es_out_send(es_id, content);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_scte18_payload(eas_code: &[u8], noa_text: &[u8], priority: u8) -> Vec<u8> {
        let mut buf = vec![0u8; 6];
        buf.push(eas_code.len() as u8);
        buf.extend_from_slice(eas_code);
        buf.push(noa_text.len() as u8);
        buf.extend_from_slice(noa_text);
        // 1 + 4 + 2 + 1 = 8 header/timing bytes before alert_priority byte
        buf.extend_from_slice(&[0u8; 8]);
        buf.push(0xF0 | (priority & 0x0f));
        buf.extend_from_slice(&[0u8; 4]);
        buf
    }

    #[test]
    fn test_scte18_get_eas_priority_bounds_and_nibble() {
        assert_eq!(scte18_get_eas_priority(&[0u8; 16]), -1);

        let mut nonzero_ver = build_scte18_payload(b"TOR", b"Tornado", EAS_PRIORITY_MAX as u8);
        nonzero_ver[0] = 1;
        assert_eq!(scte18_get_eas_priority(&nonzero_ver), -1);

        let valid_high = build_scte18_payload(b"TOR", b"Tornado", EAS_PRIORITY_HIGH as u8);
        assert_eq!(scte18_get_eas_priority(&valid_high), EAS_PRIORITY_HIGH);
        assert_eq!(
            EasPriority::from_raw(EAS_PRIORITY_HIGH),
            Some(EasPriority::High)
        );
        assert!(EasPriority::High.is_forwarded_alert());
        assert!(!EasPriority::Medium.is_forwarded_alert());
    }

    #[test]
    fn test_scte18_section_callback_filters_priority_and_forwards_high_max() {
        let mut es_out = RecordingScteEsOut::new();
        let pmt = TsPmt {
            i_number: 1,
            pcr: TsPcrState {
                i_current: 2_500_000,
                ..TsPcrState::default()
            },
        };
        let eas_es = TsEs::new(TsEsFormat::new(EsCategory::Spu, VLC_CODEC_SCTE_18), pmt);
        let mut pid = TsPid::new_psip(
            SCTE18_SI_BASE_PID,
            TsPsip {
                eas_es: vec![eas_es],
            },
        );

        let sections = vec![
            DvbpsiPsiSection {
                payload: build_scte18_payload(b"RWT", b"Test", EAS_PRIORITY_TEST as u8),
            },
            DvbpsiPsiSection {
                payload: build_scte18_payload(b"SVR", b"Severe", EAS_PRIORITY_MEDIUM as u8),
            },
            DvbpsiPsiSection {
                payload: build_scte18_payload(b"TOR", b"Tornado", EAS_PRIORITY_HIGH as u8),
            },
            DvbpsiPsiSection {
                payload: build_scte18_payload(b"EAN", b"National", EAS_PRIORITY_MAX as u8),
            },
        ];

        scte18_section_callback(&mut es_out, &sections, &mut pid);

        assert_eq!(es_out.debug_logs.len(), 4);
        assert_eq!(es_out.registered_formats.len(), 1);
        assert_eq!(es_out.state_changes, vec![(EsOutId(0), true), (EsOutId(0), true)]);
        assert_eq!(es_out.sent_frames.len(), 2);
        assert_eq!(es_out.sent_frames[0].1.pts, 2_500_000);
        assert_eq!(es_out.sent_frames[0].1.dts, 2_500_000);
        assert_eq!(es_out.sent_frames[1].1.data, sections[3].payload);
    }

    #[test]
    fn test_scte27_section_callback_unsegmented_pts_and_wrap() {
        let mut es_out = RecordingScteEsOut::new();
        let pcr = 50_000_000_000; // > 2^32 / 90kHz (~47.72s)
        let mut es = TsEs::new(
            TsEsFormat::new(EsCategory::Spu, VLC_CODEC_SCTE_27),
            TsPmt {
                i_number: 10,
                pcr: TsPcrState {
                    i_current: pcr,
                    ..TsPcrState::default()
                },
            },
        );
        es.id = Some(EsOutId(7));
        let pes = TsStream {
            p_es: es,
            i_stream_type: 0x82,
        };

        // Unsegmented (byte[3] & 0x40 == 0), offset = 4, needs len > 12.
        let pts_90khz: u32 = 90_000; // 1 second after wrap
        let mut section = vec![0u8; 14];
        section[3] = 0x00;
        section[4 + 3] = 0x00; // not immediate
        section[4 + 4..4 + 8].copy_from_slice(&pts_90khz.to_be_bytes());

        scte27_section_callback(&mut es_out, &section, &[], &pes).unwrap();

        let expected = from_scale(pts_90khz as i64) + SCTE27_PTS_WRAP_NZ;
        assert_eq!(es_out.sent_frames.len(), 1);
        assert_eq!(es_out.sent_frames[0].0, EsOutId(7));
        assert_eq!(es_out.sent_frames[0].1.pts, expected);
        assert_eq!(es_out.sent_frames[0].1.dts, expected);
    }

    #[test]
    fn test_scte27_segmented_immediate_and_codec_validation() {
        let mut es_out = RecordingScteEsOut::new();
        let pcr = 12_345_678;
        let mut es = TsEs::new(
            TsEsFormat::new(EsCategory::Spu, VLC_CODEC_SCTE_27),
            TsPmt {
                i_number: 2,
                pcr: TsPcrState {
                    i_current: pcr,
                    ..TsPcrState::default()
                },
            },
        );
        es.id = Some(EsOutId(3));
        let pes = TsStream {
            p_es: es,
            i_stream_type: 0x82,
        };

        // Segmented (byte[3] & 0x40 != 0), segment_index = 0, immediate flag set -> keeps PCR.
        let mut section = vec![0u8; 18];
        section[3] = SCTE27_SEGMENTATION_FLAG;
        section[7] = 0x00;
        section[8] = 0x00;
        section[9 + 3] = SCTE27_IMMEDIATE_FLAG;
        section[9 + 4..9 + 8].copy_from_slice(&180_000u32.to_be_bytes());

        scte27_section_callback(&mut es_out, &section, &[], &pes).unwrap();
        assert_eq!(es_out.sent_frames.len(), 1);
        assert_eq!(es_out.sent_frames[0].1.pts, pcr);

        // Non-zero segment index (segment 1) also preserves current PCR.
        section[8] = 0x01;
        section[9 + 3] = 0x00;
        scte27_section_callback(&mut es_out, &section, &[], &pes).unwrap();
        assert_eq!(es_out.sent_frames[1].1.pts, pcr);

        // Wrong codec returns InvalidArg.
        let bad_pes = TsStream {
            p_es: TsEs::new(
                TsEsFormat::new(EsCategory::Spu, VLC_CODEC_SCTE_18),
                TsPmt::default(),
            ),
            i_stream_type: 0,
        };
        assert!(matches!(
            scte27_section_callback(&mut es_out, &section, &[], &bad_pes),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
