//! Pure-Rust port of `videolan/vlc` `modules/codec/scte18.c` (SCTE-18 EAS decoder).
//!
//! Upstream source: `modules/codec/scte18.c` (and companion declarations in
//! `modules/codec/scte18.h`, `modules/codec/atsc_a65.c`, and `modules/codec/substext.h`).
//! Copyright (C) 2016 - VideoLAN Authors
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version, or under the GNU General Public License v2.0 or
//! later as specified by upstream VLC.

use crate::prelude::*;

/// FourCC for SCTE-18 Emergency Alert Messaging (`VLC_CODEC_SCTE_18`).
pub const VLC_CODEC_SCTE_18: VlcFourcc = VlcFourcc::from_bytes(*b"SC18");

/// MPEG-TS SI base PID for SCTE-18 (`SCTE18_SI_BASE_PID`).
pub const SCTE18_SI_BASE_PID: u16 = 0x1FFB;

/// MPEG-TS table ID for SCTE-18 (`SCTE18_TABLE_ID`).
pub const SCTE18_TABLE_ID: u8 = 0xD8;

/// Module metadata matching `vlc_module_begin ()` in `scte18.c`.
pub const SCTE18_DESCRIPTION: &str = "SCTE-18 decoder";
pub const SCTE18_SHORTNAME: &str = "SCTE-18";
pub const SCTE18_CAPABILITY: &str = "spu decoder";
pub const SCTE18_CAPABILITY_PRIORITY: i32 = 51;

/// Corrupted input frame flag (`BLOCK_FLAG_CORRUPTED` / `VLC_FRAME_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Subpicture alignment flags (`vlc_subpicture.h`).
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;

/// Text style constants (`vlc_text_style.h`).
pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
pub const STYLE_HAS_FONT_COLOR: u32 = 1 << 0;
pub const STYLE_HAS_FLAGS: u32 = 1 << 2;
pub const STYLE_HAS_BACKGROUND_COLOR: u32 = 1 << 7;
pub const STYLE_HAS_BACKGROUND_ALPHA: u32 = 1 << 8;
pub const STYLE_BOLD: u32 = 1 << 0;
pub const STYLE_BACKGROUND: u32 = 1 << 4;

/// Minimum non-zero SCTE-18 event duration in minutes.
pub const SCTE18_EVENT_DURATION_MIN: u16 = 15;
/// Maximum SCTE-18 event duration in minutes.
pub const SCTE18_EVENT_DURATION_MAX: u16 = 6000;

const ATSC_A65_COMPRESSION_NONE: u8 = 0x00;
const ATSC_A65_MODE_UNICODE_RANGE_END: u8 = 0x33;

/// Reserved ATSC A/65 multiple-string mode ranges (`[start, end]` inclusive).
const ATSC_A65_MODE_RESERVED_RANGES: [(u8, u8); 6] = [
    (0x07, 0x08),
    (0x11, 0x1F),
    (0x28, 0x2F),
    (0x34, 0x3D),
    (0x42, 0x47),
    (0x49, 0xDF),
];

/// SCTE-18 Emergency Alert System priority levels (`scte18.h`).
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
    /// Converts a raw 4-bit EAS priority value to `EasPriority` if valid.
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Test),
            3 => Some(Self::Low),
            7 => Some(Self::Medium),
            11 => Some(Self::High),
            15 => Some(Self::Max),
            _ => None,
        }
    }

    /// Returns the raw numeric priority code.
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

impl TryFrom<u8> for EasPriority {
    type Error = VlcError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::from_u8(value).ok_or_else(|| {
            VlcError::InvalidArg(format!("invalid SCTE-18 EAS priority: {value}"))
        })
    }
}

/// Extracts the 4-bit EAS priority directly from a raw SCTE-18 payload without
/// full decoding (`scte18_get_EAS_priority` from `scte18.h`).
pub fn scte18_get_eas_priority(buffer: &[u8]) -> Option<u8> {
    if buffer.len() < 17 || buffer[0] != 0 {
        return None;
    }

    let mut offset = 6usize;
    let eas_code_len = *buffer.get(offset)? as usize;
    offset = offset.checked_add(eas_code_len + 1)?;
    if offset >= buffer.len() {
        return None;
    }

    let noa_len = *buffer.get(offset)? as usize;
    offset = offset.checked_add(noa_len + 1)?;
    offset = offset.checked_add(1 + 4 + 2 + 1)?;

    buffer.get(offset).map(|&b| b & 0x0f)
}

/// Self-contained ATSC A/65 multiple-string decoding handle (`atsc_a65_handle_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AtscA65Handle {
    lang: Option<[u8; 3]>,
}

impl AtscA65Handle {
    /// Creates a new ATSC A/65 decoding handle (`atsc_a65_handle_New`).
    pub fn new(lang: Option<&str>) -> Self {
        let lang = lang.and_then(|s| {
            let bytes = s.as_bytes();
            if bytes.len() > 2 {
                Some([bytes[0], bytes[1], bytes[2]])
            } else {
                None
            }
        });
        Self { lang }
    }

    /// Decodes an ATSC A/65 Multiple String Structure (`atsc_a65_Decode_multiple_string`).
    pub fn decode_multiple_string(&self, mut buf: &[u8]) -> Option<String> {
        if buf.is_empty() {
            return None;
        }

        let nb_strings = buf[0];
        buf = &buf[1..];

        let mut out: Option<String> = None;

        for _ in 0..nb_strings {
            if buf.len() < 4 {
                return None;
            }

            let mut skip = self.lang.is_some_and(|l| &buf[..3] != l.as_slice());
            let nb_segments = buf[3];
            buf = &buf[4..];

            for _ in 0..nb_segments {
                if buf.len() < 3 {
                    return None;
                }

                let compression = buf[0];
                let mode = buf[1];
                let bytes_len = buf[2] as usize;
                buf = &buf[3..];

                if buf.len() < bytes_len {
                    return None;
                }

                if compression != ATSC_A65_COMPRESSION_NONE {
                    skip = true;
                }

                if !skip {
                    decode_a65_segment(&buf[..bytes_len], mode, &mut out);
                }

                buf = &buf[bytes_len..];
            }
        }

        out
    }
}

fn is_reserved_a65_mode(mode: u8) -> bool {
    ATSC_A65_MODE_RESERVED_RANGES
        .iter()
        .any(|&(start, end)| mode >= start && mode <= end)
}

fn decode_a65_segment(src: &[u8], mode: u8, out: &mut Option<String>) {
    if src.is_empty() || is_reserved_a65_mode(mode) {
        return;
    }

    if mode <= ATSC_A65_MODE_UNICODE_RANGE_END {
        let dest = out.get_or_insert_with(String::new);
        let code_units = src.iter().map(|&b| ((mode as u16) << 8) | (b as u16));
        for ch in char::decode_utf16(code_units) {
            match ch {
                Ok(c) => dest.push(c),
                Err(_) => break,
            }
        }
    }
}

/// Decoded SCTE-18 Cable Emergency Alert message (`scte18_cea_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Scte18Cea {
    pub eas_event_id: u16,
    pub eas_originator_code: [u8; 3],
    pub eas_event_code: String,
    pub nature_of_activation: Option<String>,
    pub alert_message_time_remaining: u8,
    pub event_start_time: u32,
    pub event_duration: u16,
    pub alert_priority: EasPriority,
    pub alert_text: Option<String>,
}

impl Scte18Cea {
    /// Returns the 3-character EAS originator code as a lossy UTF-8 string.
    pub fn originator_code_str(&self) -> String {
        String::from_utf8_lossy(&self.eas_originator_code).into_owned()
    }

    /// Decodes a raw SCTE-18 payload into `Scte18Cea` (`scte18_cea_Decode`).
    pub fn decode(handle: &AtscA65Handle, mut buf: &[u8]) -> VlcResult<Self> {
        if buf.len() < 34 || buf[0] != 0 {
            return Err(VlcError::InvalidArg(
                "invalid SCTE-18 header or insufficient payload size".to_string(),
            ));
        }
        buf = &buf[1..];

        let eas_event_id = u16::from_be_bytes([buf[0], buf[1]]);
        buf = &buf[2..];

        let eas_originator_code = [buf[0], buf[1], buf[2]];
        buf = &buf[3..];

        let eas_code_len = buf[0] as usize;
        if buf.len() < 23 + eas_code_len {
            return Err(VlcError::InvalidArg(
                "truncated SCTE-18 EAS event code".to_string(),
            ));
        }
        let eas_event_code =
            String::from_utf8_lossy(&buf[1..1 + eas_code_len]).into_owned();
        buf = &buf[eas_code_len + 1..];

        let noa_len = buf[0] as usize;
        if buf.len() < noa_len + 22 {
            return Err(VlcError::InvalidArg(
                "truncated SCTE-18 nature of activation".to_string(),
            ));
        }
        let nature_of_activation = handle.decode_multiple_string(&buf[1..1 + noa_len]);
        buf = &buf[1 + noa_len..];

        if buf.len() < 21 {
            return Err(VlcError::InvalidArg(
                "truncated SCTE-18 timing/priority section".to_string(),
            ));
        }

        let alert_message_time_remaining = buf[0];
        buf = &buf[1..];

        let event_start_time = u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]);
        buf = &buf[4..];

        let event_duration = u16::from_be_bytes([buf[0], buf[1]]);
        if event_duration != 0
            && !(SCTE18_EVENT_DURATION_MIN..=SCTE18_EVENT_DURATION_MAX).contains(&event_duration)
        {
            return Err(VlcError::InvalidArg(format!(
                "invalid SCTE-18 event_duration: {event_duration}"
            )));
        }
        buf = &buf[2..];

        let alert_priority = EasPriority::try_from(buf[1] & 0x0f)?;

        // Advance past alert_priority (2), details_OOB_source_ID (2),
        // details_major_channel_number / minor_channel_number (2 + 2),
        // and audio_OOB_source_ID (2).
        buf = &buf[10..];

        let alert_text_len = u16::from_be_bytes([buf[0], buf[1]]) as usize;
        if buf.len() < alert_text_len + 2 {
            return Err(VlcError::InvalidArg(
                "truncated SCTE-18 alert text".to_string(),
            ));
        }
        let alert_text = handle.decode_multiple_string(&buf[2..2 + alert_text_len]);

        Ok(Self {
            eas_event_id,
            eas_originator_code,
            eas_event_code,
            nature_of_activation,
            alert_message_time_remaining,
            event_start_time,
            event_duration,
            alert_priority,
            alert_text,
        })
    }
}

/// Text style configuration (`text_style_t` fields used by `scte18.c`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TextStyle {
    pub style_flags: u32,
    pub features: u32,
    pub background_color: u32,
    pub background_alpha: u8,
    pub font_color: u32,
}

/// Styled subtitle text segment (`text_segment_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct TextSegment {
    pub text: Option<String>,
}

/// Subtitle updater region (`substext_updater_region_t` fields used by `scte18.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SubtextUpdaterRegion {
    pub align: i32,
    pub absolute: bool,
    pub in_window: bool,
    pub inner_align: i32,
    pub segments: Vec<TextSegment>,
}

impl Default for SubtextUpdaterRegion {
    fn default() -> Self {
        Self {
            align: SUBPICTURE_ALIGN_BOTTOM,
            absolute: true,
            in_window: false,
            inner_align: 0,
            segments: Vec::new(),
        }
    }
}

/// Subtitle updater state (`subtext_updater_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubtextUpdaterSys {
    pub region: SubtextUpdaterRegion,
    pub default_style: TextStyle,
    pub margin_ratio: f32,
    pub next_update: VlcTick,
}

impl Default for SubtextUpdaterSys {
    fn default() -> Self {
        Self {
            region: SubtextUpdaterRegion::default(),
            default_style: TextStyle::default(),
            margin_ratio: 0.04,
            next_update: VLC_TICK_INVALID,
        }
    }
}

/// Decoded SCTE-18 subtitle picture (`subpicture_t` output from `Decode`).
#[derive(Debug, Clone, PartialEq)]
pub struct Scte18Subpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub updater: SubtextUpdaterSys,
}

/// Combined output produced when decoding an SCTE-18 frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Scte18Decoded {
    pub cea: Scte18Cea,
    pub subpicture: Scte18Subpicture,
}

/// SCTE-18 EAS decoder module instance (`decoder_t` + `decoder_sys_t`).
#[derive(Debug, Clone)]
pub struct Scte18Decoder {
    handle: AtscA65Handle,
    pub fmt_out_codec: VlcFourcc,
}

impl Scte18Decoder {
    /// Opens a new SCTE-18 decoder for the input codec (`Open` in `scte18.c`).
    pub fn open(fmt_in_codec: VlcFourcc) -> VlcResult<Self> {
        if fmt_in_codec != VLC_CODEC_SCTE_18 {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec {fmt_in_codec}, expected {VLC_CODEC_SCTE_18}"
            )));
        }

        Ok(Self {
            handle: AtscA65Handle::new(None),
            fmt_out_codec: VlcFourcc(0),
        })
    }

    /// Decodes an incoming `VlcFrame` (or `None` to drain, matching `Decode` in `scte18.c`).
    ///
    /// Returns `Ok(None)` when draining, when `BLOCK_FLAG_CORRUPTED` is set, or
    /// when the payload is not a valid SCTE-18 EAS section (matching VLC's
    /// `VLCDEC_SUCCESS` behavior where invalid/corrupted blocks are discarded).
    pub fn decode(&mut self, block: Option<&VlcFrame>) -> VlcResult<Option<Scte18Decoded>> {
        let Some(block) = block else {
            return Ok(None);
        };

        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return Ok(None);
        }

        let Ok(cea) = Scte18Cea::decode(&self.handle, &block.data) else {
            return Ok(None);
        };

        let start = block.pts;
        let stop = if cea.alert_message_time_remaining != 0 {
            start.saturating_add(vlc_tick_from_sec(cea.alert_message_time_remaining as i64))
        } else {
            VLC_TICK_INVALID
        };

        let mut updater = SubtextUpdaterSys::default();
        updater.region.absolute = false;
        updater.region.in_window = false;
        updater.region.inner_align = SUBPICTURE_ALIGN_TOP;
        updater.default_style.style_flags = STYLE_BOLD | STYLE_BACKGROUND;
        updater.default_style.features |= STYLE_HAS_FLAGS;
        updater.default_style.background_color = 0x000000;
        updater.default_style.background_alpha = STYLE_ALPHA_OPAQUE;
        updater.default_style.features |= STYLE_HAS_BACKGROUND_COLOR | STYLE_HAS_BACKGROUND_ALPHA;
        updater.default_style.font_color = 0xFF0000;
        updater.default_style.features |= STYLE_HAS_FONT_COLOR;
        updater.region.segments.push(TextSegment {
            text: cea.alert_text.clone(),
        });

        let subpicture = Scte18Subpicture {
            start,
            stop,
            ephemer: true,
            updater,
        };

        Ok(Some(Scte18Decoded { cea, subpicture }))
    }

    /// Closes the decoder and releases its resources (`Close` in `scte18.c`).
    pub fn close(self) {
        drop(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_a65_multiple_string(lang: [u8; 3], text: &str) -> Vec<u8> {
        let mut out = Vec::new();
        out.push(1); // number_strings
        out.extend_from_slice(&lang);
        out.push(1); // number_segments
        out.push(ATSC_A65_COMPRESSION_NONE);
        out.push(0x00); // Basic Latin Unicode page
        out.push(text.len() as u8);
        out.extend_from_slice(text.as_bytes());
        out
    }

    fn build_scte18_packet(
        event_id: u16,
        originator: [u8; 3],
        event_code: &str,
        noa_text: &str,
        time_remaining: u8,
        start_time: u32,
        duration: u16,
        priority: u8,
        alert_text: &str,
    ) -> Vec<u8> {
        let noa_a65 = encode_a65_multiple_string(*b"eng", noa_text);
        let alert_a65 = encode_a65_multiple_string(*b"eng", alert_text);

        let mut pkt = Vec::new();
        pkt.push(0x00); // protocol_version
        pkt.extend_from_slice(&event_id.to_be_bytes());
        pkt.extend_from_slice(&originator);
        pkt.push(event_code.len() as u8);
        pkt.extend_from_slice(event_code.as_bytes());
        pkt.push(noa_a65.len() as u8);
        pkt.extend_from_slice(&noa_a65);
        pkt.push(time_remaining);
        pkt.extend_from_slice(&start_time.to_be_bytes());
        pkt.extend_from_slice(&duration.to_be_bytes());
        pkt.extend_from_slice(&[0x00, priority & 0x0f]);
        pkt.extend_from_slice(&0x0001u16.to_be_bytes()); // details_OOB_source_ID
        pkt.extend_from_slice(&0x0002u16.to_be_bytes()); // details_major_channel
        pkt.extend_from_slice(&0x0003u16.to_be_bytes()); // details_minor_channel
        pkt.extend_from_slice(&0x0004u16.to_be_bytes()); // audio_OOB_source_ID
        pkt.extend_from_slice(&(alert_a65.len() as u16).to_be_bytes());
        pkt.extend_from_slice(&alert_a65);
        pkt
    }

    #[test]
    fn test_open_codec_validation() {
        assert!(Scte18Decoder::open(VlcFourcc::from_bytes(*b"mp4v")).is_err());
        let dec = Scte18Decoder::open(VLC_CODEC_SCTE_18).expect("SCTE-18 codec should open");
        assert_eq!(dec.fmt_out_codec, VlcFourcc(0));
        dec.close();
    }

    #[test]
    fn test_decode_valid_scte18_alert() {
        let mut dec = Scte18Decoder::open(VLC_CODEC_SCTE_18).unwrap();
        let payload = build_scte18_packet(
            0x1234,
            *b"EAS",
            "TOR",
            "Tornado Warning",
            45,
            1_150_000_000,
            30,
            EasPriority::Max.as_u8(),
            "Tornado Warning issued for county.",
        );

        assert_eq!(scte18_get_eas_priority(&payload), Some(EasPriority::Max.as_u8()));

        let mut frame = VlcFrame::new(payload);
        frame.pts = vlc_tick_from_sec(100);

        let decoded = dec.decode(Some(&frame)).unwrap().expect("valid SCTE-18 frame");
        assert_eq!(decoded.cea.eas_event_id, 0x1234);
        assert_eq!(decoded.cea.originator_code_str(), "EAS");
        assert_eq!(decoded.cea.eas_event_code, "TOR");
        assert_eq!(
            decoded.cea.nature_of_activation.as_deref(),
            Some("Tornado Warning")
        );
        assert_eq!(decoded.cea.alert_message_time_remaining, 45);
        assert_eq!(decoded.cea.event_start_time, 1_150_000_000);
        assert_eq!(decoded.cea.event_duration, 30);
        assert_eq!(decoded.cea.alert_priority, EasPriority::Max);
        assert_eq!(
            decoded.cea.alert_text.as_deref(),
            Some("Tornado Warning issued for county.")
        );

        let spu = &decoded.subpicture;
        assert_eq!(spu.start, vlc_tick_from_sec(100));
        assert_eq!(spu.stop, vlc_tick_from_sec(145));
        assert!(spu.ephemer);
        assert!(!spu.updater.region.absolute);
        assert!(!spu.updater.region.in_window);
        assert_eq!(spu.updater.region.inner_align, SUBPICTURE_ALIGN_TOP);
        assert_eq!(
            spu.updater.default_style.style_flags,
            STYLE_BOLD | STYLE_BACKGROUND
        );
        assert_eq!(spu.updater.default_style.background_color, 0x000000);
        assert_eq!(
            spu.updater.default_style.background_alpha,
            STYLE_ALPHA_OPAQUE
        );
        assert_eq!(spu.updater.default_style.font_color, 0xFF0000);
        assert_eq!(
            spu.updater.region.segments[0].text.as_deref(),
            Some("Tornado Warning issued for county.")
        );
    }

    #[test]
    fn test_zero_time_remaining_and_drain_and_corrupted() {
        let mut dec = Scte18Decoder::open(VLC_CODEC_SCTE_18).unwrap();

        assert!(dec.decode(None).unwrap().is_none());

        let payload = build_scte18_packet(
            1,
            *b"CIV",
            "RWT",
            "Required Weekly Test",
            0,
            0,
            0,
            EasPriority::Test.as_u8(),
            "Weekly Test",
        );

        let mut corrupted = VlcFrame::new(payload.clone());
        corrupted.flags = BLOCK_FLAG_CORRUPTED;
        assert!(dec.decode(Some(&corrupted)).unwrap().is_none());

        let mut valid = VlcFrame::new(payload);
        valid.pts = vlc_tick_from_sec(10);
        let decoded = dec.decode(Some(&valid)).unwrap().unwrap();
        assert_eq!(decoded.subpicture.start, vlc_tick_from_sec(10));
        assert_eq!(decoded.subpicture.stop, VLC_TICK_INVALID);
    }

    #[test]
    fn test_invalid_duration_priority_and_truncation() {
        let handle = AtscA65Handle::new(None);

        let bad_duration = build_scte18_packet(
            1,
            *b"EAS",
            "TOR",
            "NOA",
            10,
            0,
            14, // invalid: non-zero < 15
            EasPriority::High.as_u8(),
            "Alert",
        );
        assert!(Scte18Cea::decode(&handle, &bad_duration).is_err());

        let bad_duration_hi = build_scte18_packet(
            1,
            *b"EAS",
            "TOR",
            "NOA",
            10,
            0,
            6001, // invalid: > 6000
            EasPriority::High.as_u8(),
            "Alert",
        );
        assert!(Scte18Cea::decode(&handle, &bad_duration_hi).is_err());

        let bad_priority = build_scte18_packet(
            1,
            *b"EAS",
            "TOR",
            "NOA",
            10,
            0,
            15,
            5, // invalid EAS priority
            "Alert",
        );
        assert!(Scte18Cea::decode(&handle, &bad_priority).is_err());

        let mut non_zero_proto = build_scte18_packet(
            1,
            *b"EAS",
            "TOR",
            "NOA",
            10,
            0,
            15,
            EasPriority::Low.as_u8(),
            "Alert",
        );
        non_zero_proto[0] = 1;
        assert!(Scte18Cea::decode(&handle, &non_zero_proto).is_err());
        assert_eq!(scte18_get_eas_priority(&non_zero_proto), None);
        assert!(Scte18Cea::decode(&handle, &non_zero_proto[..33]).is_err());
    }
}
