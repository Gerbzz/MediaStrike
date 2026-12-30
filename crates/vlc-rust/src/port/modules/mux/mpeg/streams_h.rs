//! Pure-Rust port of `videolan/vlc` `modules/mux/mpeg/streams.h`.
//!
//! Original provenance:
//! - Source: `modules/mux/mpeg/streams.h`
//! - Copyright (C) 2001-2005, 2015 VLC authors and VideoLAN
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use crate::prelude::*;

/// Maximum valid 13-bit MPEG-TS Packet Identifier (`PID`).
pub const TS_PID_MAX: u16 = 0x1FFF;

/// Bitmask for the 4-bit MPEG-TS continuity counter (`0..=15`).
pub const TS_CONTINUITY_COUNTER_MASK: u8 = 0x0F;

/// MPEG-2 Transport Stream muxer stream state (`tsmux_stream_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TsMuxStream {
    /// 13-bit MPEG-TS packet identifier (`i_pid`).
    pub i_pid: u16,
    /// ISO/IEC 13818-1 stream type byte (`i_stream_type`).
    pub i_stream_type: u8,
    /// 4-bit continuity counter (`i_continuity_counter`, masked to `0..=15` in TS headers).
    pub i_continuity_counter: u8,
    /// Continuity/timebase discontinuity indicator (`b_discontinuity`).
    pub b_discontinuity: bool,
    /// Transport scrambling control indicator (`b_scramble`).
    pub b_scramble: bool,
}

/// C-name alias matching `tsmux_stream_t` from `modules/mux/mpeg/streams.h`.
#[allow(non_camel_case_types)]
pub type tsmux_stream_t = TsMuxStream;

impl TsMuxStream {
    /// Creates a new `TsMuxStream` with the given PID and stream type.
    pub const fn new(i_pid: u16, i_stream_type: u8) -> Self {
        Self {
            i_pid,
            i_stream_type,
            i_continuity_counter: 0,
            b_discontinuity: false,
            b_scramble: false,
        }
    }

    /// Validates that `i_pid` fits within the 13-bit MPEG-TS PID range (`0..=0x1FFF`).
    pub fn validate_pid(&self) -> VlcResult<u16> {
        if self.i_pid > TS_PID_MAX {
            return Err(VlcError::InvalidArg(format!(
                "MPEG-TS PID 0x{:04x} exceeds 13-bit maximum 0x{:04x}",
                self.i_pid, TS_PID_MAX
            )));
        }
        Ok(self.i_pid)
    }

    /// Increments and returns the 4-bit continuity counter (`0..=15`).
    pub fn advance_continuity_counter(&mut self) -> u8 {
        self.i_continuity_counter = (self.i_continuity_counter.wrapping_add(1)) & TS_CONTINUITY_COUNTER_MASK;
        self.i_continuity_counter
    }

    /// Reads and clears the pending discontinuity flag.
    pub fn take_discontinuity(&mut self) -> bool {
        let was_discontinuous = self.b_discontinuity;
        self.b_discontinuity = false;
        was_discontinuous
    }
}

/// MPEG PES muxer stream metadata (`pesmux_stream_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PesMuxStream {
    /// PES stream ID (`i_stream_id`; kept signed `i32` for Dirac / `drac` extended IDs).
    pub i_stream_id: i32,
    /// MPEG-4 in MPEG-2 TS elementary stream ID (`i_es_id`).
    pub i_es_id: i32,
    /// ISO 639-2T language code bytes (`lang`, replacing `i_langs` + `uint8_t *lang`).
    pub lang: Vec<u8>,
}

/// C-name alias matching `pesmux_stream_t` from `modules/mux/mpeg/streams.h`.
#[allow(non_camel_case_types)]
pub type pesmux_stream_t = PesMuxStream;

impl PesMuxStream {
    /// Creates a new `PesMuxStream` with the given PES stream ID.
    pub fn new(i_stream_id: i32) -> Self {
        Self {
            i_stream_id,
            i_es_id: 0,
            lang: Vec::new(),
        }
    }

    /// Returns the number of language descriptor bytes (`i_langs` equivalent).
    pub fn i_langs(&self) -> usize {
        self.lang.len()
    }

    /// Appends an ASCII 3-byte ISO 639-2T language code (e.g. `b"eng"`).
    pub fn push_iso639_2t(&mut self, code: &[u8]) -> VlcResult<()> {
        if code.len() != 3 || !code.iter().all(|b| b.is_ascii_alphabetic()) {
            return Err(VlcError::InvalidArg(
                "ISO 639-2T language code must be 3 ASCII alphabetic bytes".to_string(),
            ));
        }
        self.lang.extend_from_slice(code);
        Ok(())
    }

    /// Iterates over complete 3-byte ISO 639-2T language entries in `lang`.
    pub fn lang_codes(&self) -> impl Iterator<Item = &[u8; 3]> {
        self.lang
            .chunks_exact(3)
            .filter_map(|chunk| chunk.try_into().ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tsmux_stream_defaults_and_pid_validation() {
        let valid = tsmux_stream_t::new(0x0100, 0x1B);
        assert_eq!(valid.i_pid, 0x0100);
        assert_eq!(valid.i_stream_type, 0x1B);
        assert_eq!(valid.i_continuity_counter, 0);
        assert!(!valid.b_discontinuity);
        assert!(!valid.b_scramble);
        assert_eq!(valid.validate_pid(), Ok(0x0100));

        let invalid = TsMuxStream::new(0x2000, 0x1B);
        assert!(matches!(invalid.validate_pid(), Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn tsmux_stream_continuity_counter_wraps_at_4_bits_and_clears_discontinuity() {
        let mut s = TsMuxStream {
            i_pid: 0x0042,
            i_stream_type: 0x0F,
            i_continuity_counter: 14,
            b_discontinuity: true,
            b_scramble: false,
        };

        assert!(s.take_discontinuity());
        assert!(!s.take_discontinuity());

        assert_eq!(s.advance_continuity_counter(), 15);
        assert_eq!(s.advance_continuity_counter(), 0);
        assert_eq!(s.advance_continuity_counter(), 1);
    }

    #[test]
    fn pesmux_stream_preserves_signed_stream_id_and_es_id() {
        let mut pes = pesmux_stream_t::new(-1);
        pes.i_es_id = 101;
        assert_eq!(pes.i_stream_id, -1);
        assert_eq!(pes.i_es_id, 101);
        assert_eq!(pes.i_langs(), 0);
    }

    #[test]
    fn pesmux_stream_iso639_2t_languages() {
        let mut pes = PesMuxStream::new(0xE0);
        assert!(pes.push_iso639_2t(b"eng").is_ok());
        assert!(pes.push_iso639_2t(b"fra").is_ok());
        assert!(matches!(
            pes.push_iso639_2t(b"en"),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            pes.push_iso639_2t(b"123"),
            Err(VlcError::InvalidArg(_))
        ));

        assert_eq!(pes.i_langs(), 6);
        let codes: Vec<&[u8; 3]> = pes.lang_codes().collect();
        assert_eq!(codes, vec![b"eng", b"fra"]);
    }
}
