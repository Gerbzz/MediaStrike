//! Pure-Rust port of `videolan/vlc` `modules/mux/mpeg/pes.h`.
//!
//! Copyright (C) 2001, 2002 VLC authors and VideoLAN
//! Upstream authors: Laurent Aimar, Eric Petit
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use crate::prelude::*;

/// ISO/IEC 13818-1 Table 2-18 `program_stream_map` (`0xbc`).
pub const PES_PROGRAM_STREAM_MAP: u8 = 0xbc;

/// ISO/IEC 13818-1 Table 2-18 `private_stream_1` (`0xbd`).
pub const PES_PRIVATE_STREAM_1: u8 = 0xbd;

/// ISO/IEC 13818-1 Table 2-18 `padding_stream` (`0xbe`).
pub const PES_PADDING: u8 = 0xbe;

/// ISO/IEC 13818-1 Table 2-18 `private_stream_2` (`0xbf`).
pub const PES_PRIVATE_STREAM_2: u8 = 0xbf;

/// ISO/IEC 13818-1 Table 2-18 `ECM_stream` (`0xb0`).
pub const PES_ECM: u8 = 0xb0;

/// ISO/IEC 13818-1 Table 2-18 `EMM_stream` (`0xb1`).
pub const PES_EMM: u8 = 0xb1;

/// ISO/IEC 13818-1 Table 2-18 `program_stream_directory` (`0xff`).
pub const PES_PROGRAM_STREAM_DIRECTORY: u8 = 0xff;

/// ISO/IEC 13818-1 Table 2-18 `DSMCC_stream` (`0xf2`).
pub const PES_DSMCC_STREAM: u8 = 0xf2;

/// ISO/IEC 13818-1 Table 2-18 `ITU-T Rec. H.222.1 type E` (`0xf8`).
pub const PES_ITU_T_H222_1_TYPE_E_STREAM: u8 = 0xf8;

/// ISO/IEC 13818-1:2000/Amd.2:2003 `extended_stream_id` (`0xfd`).
pub const PES_EXTENDED_STREAM_ID: u8 = 0xfd;

/// Maximum bounded PES payload length in bytes (`PES_PAYLOAD_SIZE_MAX`).
pub const PES_PAYLOAD_SIZE_MAX: usize = 65_500;

/// Decoded PES `stream_id` selector matching VLC's `i_stream_id` convention:
/// - `0x00..=0xff`: standard 8-bit PES stream ID per ISO/IEC 13818-1 Table 2-18.
/// - `0xbd00..=0xbdff`: `PES_PRIVATE_STREAM_1` (`0xbd`) with an 8-bit PS `private_id`.
/// - `0xfd00..=0xfd7f`: `PES_EXTENDED_STREAM_ID` (`0xfd`) with a 7-bit `stream_id_extension`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PesStreamId {
    /// Standard 8-bit stream ID (`0x00..=0xff`).
    Standard(u8),
    /// Program Stream `PES_PRIVATE_STREAM_1` (`0xbd`) carrying an 8-bit `private_id`.
    PrivateStream1Sub(u8),
    /// `PES_EXTENDED_STREAM_ID` (`0xfd`) carrying a 7-bit `stream_id_extension` (`0x00..=0x7f`).
    Extended(u8),
}

impl PesStreamId {
    /// Parses a raw VLC `i_stream_id` integer into a typed `PesStreamId`.
    pub fn from_raw(raw: i32) -> VlcResult<Self> {
        if raw < 0 || raw > u16::MAX as i32 {
            return Err(VlcError::InvalidArg(format!(
                "invalid PES stream_id: {raw:#x}"
            )));
        }
        let val = raw as u16;
        let high = (val >> 8) as u8;
        let low = (val & 0xff) as u8;
        match high {
            0 => Ok(Self::Standard(low)),
            PES_PRIVATE_STREAM_1 => Ok(Self::PrivateStream1Sub(low)),
            PES_EXTENDED_STREAM_ID if low <= 0x7f => Ok(Self::Extended(low)),
            _ => Err(VlcError::InvalidArg(format!(
                "unsupported PES stream_id encoding: {val:#06x}"
            ))),
        }
    }

    /// Encodes back into VLC's `i_stream_id` integer representation.
    pub const fn to_raw(self) -> u16 {
        match self {
            Self::Standard(id) => id as u16,
            Self::PrivateStream1Sub(sub_id) => ((PES_PRIVATE_STREAM_1 as u16) << 8) | (sub_id as u16),
            Self::Extended(ext_id) => {
                ((PES_EXTENDED_STREAM_ID as u16) << 8) | ((ext_id & 0x7f) as u16)
            }
        }
    }

    /// Returns the 8-bit `stream_id` written after the `0x000001` PES start code.
    pub const fn base_id(self) -> u8 {
        match self {
            Self::Standard(id) => id,
            Self::PrivateStream1Sub(_) => PES_PRIVATE_STREAM_1,
            Self::Extended(_) => PES_EXTENDED_STREAM_ID,
        }
    }

    /// Returns the Program Stream sub-stream ID when `self` is [`PesStreamId::PrivateStream1Sub`].
    pub const fn private_id(self) -> Option<u8> {
        match self {
            Self::PrivateStream1Sub(sub_id) => Some(sub_id),
            _ => None,
        }
    }

    /// Returns the 7-bit `stream_id_extension` when `self` is [`PesStreamId::Extended`].
    pub const fn stream_id_extension(self) -> Option<u8> {
        match self {
            Self::Extended(ext_id) => Some(ext_id & 0x7f),
            _ => None,
        }
    }

    /// Returns `true` if the stream ID uses the short PES header format (no flags/PTS/DTS).
    pub const fn uses_minimal_header(self) -> bool {
        matches!(
            self.base_id(),
            PES_PROGRAM_STREAM_MAP
                | PES_PADDING
                | PES_PRIVATE_STREAM_2
                | PES_ECM
                | PES_EMM
                | PES_PROGRAM_STREAM_DIRECTORY
                | PES_DSMCC_STREAM
                | PES_ITU_T_H222_1_TYPE_E_STREAM
        )
    }

    /// Returns the number of extra sub-header bytes placed after the PES header
    /// for Program Stream `private_stream_1` payloads.
    pub const fn extra_private_header_len(self) -> usize {
        match self {
            Self::PrivateStream1Sub(sub_id) => {
                if (sub_id & 0xf0) == 0x80 {
                    4
                } else {
                    1
                }
            }
            _ => 0,
        }
    }
}

/// Elementary stream metadata subset required by `EStoPES`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PesEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub extra: Vec<u8>,
}

/// Parameters controlling elementary-stream-to-PES encapsulation (`EStoPES`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EsToPesParams {
    pub stream_id: PesStreamId,
    pub mpeg2: bool,
    pub data_alignment: bool,
    pub header_size: usize,
    pub max_pes_size: usize,
    pub ts_offset: VlcTick,
}

impl EsToPesParams {
    /// Creates validated `EStoPES` parameters.
    pub fn new(
        stream_id: PesStreamId,
        mpeg2: bool,
        data_alignment: bool,
        header_size: usize,
        max_pes_size: usize,
        ts_offset: VlcTick,
    ) -> Self {
        Self {
            stream_id,
            mpeg2,
            data_alignment,
            header_size,
            max_pes_size,
            ts_offset,
        }
    }

    /// Resolves the effective maximum PES payload size for the given ES category.
    ///
    /// Matches upstream `EStoPES`:
    /// - `0` selects [`PES_PAYLOAD_SIZE_MAX`].
    /// - Unbounded PES (`> PES_PAYLOAD_SIZE_MAX`) is only permitted for [`EsCategory::Video`];
    ///   all other categories are clamped to [`PES_PAYLOAD_SIZE_MAX`].
    pub const fn effective_max_pes_size(&self, category: EsCategory) -> usize {
        if self.max_pes_size == 0
            || (!matches!(category, EsCategory::Video) && self.max_pes_size > PES_PAYLOAD_SIZE_MAX)
        {
            PES_PAYLOAD_SIZE_MAX
        } else {
            self.max_pes_size
        }
    }
}

/// Trait representing the `EStoPES` packetizer contract declared in `modules/mux/mpeg/pes.h`.
pub trait PesPacketizer {
    /// Encapsulates an elementary stream frame into one or more PES packet frames.
    fn es_to_pes(
        &mut self,
        es: VlcFrame,
        fmt: &PesEsFormat,
        params: &EsToPesParams,
    ) -> VlcResult<Vec<VlcFrame>>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pes_constants_match_upstream_header() {
        assert_eq!(PES_PROGRAM_STREAM_MAP, 0xbc);
        assert_eq!(PES_PRIVATE_STREAM_1, 0xbd);
        assert_eq!(PES_PADDING, 0xbe);
        assert_eq!(PES_PRIVATE_STREAM_2, 0xbf);
        assert_eq!(PES_ECM, 0xb0);
        assert_eq!(PES_EMM, 0xb1);
        assert_eq!(PES_PROGRAM_STREAM_DIRECTORY, 0xff);
        assert_eq!(PES_DSMCC_STREAM, 0xf2);
        assert_eq!(PES_ITU_T_H222_1_TYPE_E_STREAM, 0xf8);
        assert_eq!(PES_EXTENDED_STREAM_ID, 0xfd);
        assert_eq!(PES_PAYLOAD_SIZE_MAX, 65_500);
    }

    #[test]
    fn stream_id_decoding_and_extra_header_lengths() {
        let video = PesStreamId::from_raw(0xe0).expect("valid standard id");
        assert_eq!(video, PesStreamId::Standard(0xe0));
        assert_eq!(video.base_id(), 0xe0);
        assert_eq!(video.to_raw(), 0x00e0);
        assert_eq!(video.extra_private_header_len(), 0);
        assert!(!video.uses_minimal_header());

        let ac3_ps = PesStreamId::from_raw(0xbd80).expect("valid private_stream_1 AC3");
        assert_eq!(ac3_ps, PesStreamId::PrivateStream1Sub(0x80));
        assert_eq!(ac3_ps.base_id(), PES_PRIVATE_STREAM_1);
        assert_eq!(ac3_ps.private_id(), Some(0x80));
        assert_eq!(ac3_ps.extra_private_header_len(), 4);

        let spu_ps = PesStreamId::from_raw(0xbd20).expect("valid private_stream_1 SPU");
        assert_eq!(spu_ps.extra_private_header_len(), 1);

        let ext = PesStreamId::from_raw(0xfd71).expect("valid extended stream id");
        assert_eq!(ext, PesStreamId::Extended(0x71));
        assert_eq!(ext.base_id(), PES_EXTENDED_STREAM_ID);
        assert_eq!(ext.stream_id_extension(), Some(0x71));
        assert_eq!(ext.to_raw(), 0xfd71);

        assert!(PesStreamId::from_raw(-1).is_err());
        assert!(PesStreamId::from_raw(0xfd80).is_err());
        assert!(PesStreamId::from_raw(0x1234).is_err());
    }

    #[test]
    fn minimal_header_detection_covers_table_2_18_short_streams() {
        for id in [
            PES_PROGRAM_STREAM_MAP,
            PES_PADDING,
            PES_PRIVATE_STREAM_2,
            PES_ECM,
            PES_EMM,
            PES_PROGRAM_STREAM_DIRECTORY,
            PES_DSMCC_STREAM,
            PES_ITU_T_H222_1_TYPE_E_STREAM,
        ] {
            assert!(PesStreamId::Standard(id).uses_minimal_header());
        }
        assert!(!PesStreamId::Standard(PES_PRIVATE_STREAM_1).uses_minimal_header());
        assert!(!PesStreamId::Standard(PES_EXTENDED_STREAM_ID).uses_minimal_header());
    }

    #[test]
    fn effective_max_pes_size_enforces_unbounded_video_rule() {
        let params_zero = EsToPesParams::new(
            PesStreamId::Standard(0xe0),
            true,
            false,
            0,
            0,
            VLC_TICK_0,
        );
        assert_eq!(
            params_zero.effective_max_pes_size(EsCategory::Video),
            PES_PAYLOAD_SIZE_MAX
        );
        assert_eq!(
            params_zero.effective_max_pes_size(EsCategory::Audio),
            PES_PAYLOAD_SIZE_MAX
        );

        let params_unbounded = EsToPesParams::new(
            PesStreamId::Standard(0xe0),
            true,
            true,
            0,
            i32::MAX as usize,
            0,
        );
        assert_eq!(
            params_unbounded.effective_max_pes_size(EsCategory::Video),
            i32::MAX as usize
        );
        assert_eq!(
            params_unbounded.effective_max_pes_size(EsCategory::Audio),
            PES_PAYLOAD_SIZE_MAX
        );
        assert_eq!(
            params_unbounded.effective_max_pes_size(EsCategory::Spu),
            PES_PAYLOAD_SIZE_MAX
        );
    }
}
