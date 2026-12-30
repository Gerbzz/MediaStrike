//! Pure-Rust port of `videolan/vlc` `modules/codec/spudec/spudec.h`:
//! sub picture unit (SPU) decoder thread interface.
//!
//! Upstream provenance:
//! - Source file: `modules/codec/spudec/spudec.h`
//! - Copyright (C) 1999, 2000, 2006 VLC authors and VideoLAN
//! - Authors: Sam Hocevar <sam@zoy.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Amount of bytes read via `GetChunk()` in one go (`SPU_CHUNK_SIZE`).
pub const SPU_CHUNK_SIZE: usize = 0x200;

/// SPU command: force display (`SPU_CMD_FORCE_DISPLAY`).
pub const SPU_CMD_FORCE_DISPLAY: u8 = 0x00;
/// SPU command: start display (`SPU_CMD_START_DISPLAY`).
pub const SPU_CMD_START_DISPLAY: u8 = 0x01;
/// SPU command: stop display (`SPU_CMD_STOP_DISPLAY`).
pub const SPU_CMD_STOP_DISPLAY: u8 = 0x02;
/// SPU command: set 4-entry CLUT palette indices (`SPU_CMD_SET_PALETTE`).
pub const SPU_CMD_SET_PALETTE: u8 = 0x03;
/// SPU command: set 4-entry alpha channel values (`SPU_CMD_SET_ALPHACHANNEL`).
pub const SPU_CMD_SET_ALPHACHANNEL: u8 = 0x04;
/// SPU command: set display coordinates (`SPU_CMD_SET_COORDINATES`).
pub const SPU_CMD_SET_COORDINATES: u8 = 0x05;
/// SPU command: set top/bottom field RLE byte offsets (`SPU_CMD_SET_OFFSETS`).
pub const SPU_CMD_SET_OFFSETS: u8 = 0x06;
/// SPU command: set pixel control (`PXCTLI`) color/contrast changes (`SPU_CMD_SET_COLCON`).
pub const SPU_CMD_SET_COLCON: u8 = 0x07;
/// SPU command: end of control sequence (`SPU_CMD_END`).
pub const SPU_CMD_END: u8 = 0xff;

/// Typed representation of DVD SPU control sequence commands (`SPU_CMD_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum SpuCommand {
    ForceDisplay = SPU_CMD_FORCE_DISPLAY,
    StartDisplay = SPU_CMD_START_DISPLAY,
    StopDisplay = SPU_CMD_STOP_DISPLAY,
    SetPalette = SPU_CMD_SET_PALETTE,
    SetAlphaChannel = SPU_CMD_SET_ALPHACHANNEL,
    SetCoordinates = SPU_CMD_SET_COORDINATES,
    SetOffsets = SPU_CMD_SET_OFFSETS,
    SetColcon = SPU_CMD_SET_COLCON,
    End = SPU_CMD_END,
}

impl SpuCommand {
    /// Decodes a raw SPU control command byte into a [`SpuCommand`].
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            SPU_CMD_FORCE_DISPLAY => Some(Self::ForceDisplay),
            SPU_CMD_START_DISPLAY => Some(Self::StartDisplay),
            SPU_CMD_STOP_DISPLAY => Some(Self::StopDisplay),
            SPU_CMD_SET_PALETTE => Some(Self::SetPalette),
            SPU_CMD_SET_ALPHACHANNEL => Some(Self::SetAlphaChannel),
            SPU_CMD_SET_COORDINATES => Some(Self::SetCoordinates),
            SPU_CMD_SET_OFFSETS => Some(Self::SetOffsets),
            SPU_CMD_SET_COLCON => Some(Self::SetColcon),
            SPU_CMD_END => Some(Self::End),
            _ => None,
        }
    }

    /// Returns the raw protocol byte for this command.
    pub const fn as_byte(self) -> u8 {
        self as u8
    }
}

impl TryFrom<u8> for SpuCommand {
    type Error = VlcError;

    fn try_from(byte: u8) -> Result<Self, Self::Error> {
        Self::from_byte(byte)
            .ok_or_else(|| VlcError::InvalidArg(format!("unknown SPU command: 0x{byte:02x}")))
    }
}

/// SPU decoder/packetizer private state (`decoder_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct DecoderSys {
    /// `true` when operating as an SPU packetizer rather than a full decoder.
    pub b_packetizer: bool,
    /// `true` to disable DVD subtitle transparency effects (`dvdsub-transparency`).
    pub b_disabletrans: bool,
    /// `true` when only forced-display subtitles should be output.
    pub b_forcedonly: bool,

    /// Presentation timestamp of the assembled SPU packet.
    pub i_pts: VlcTick,
    /// Total expected byte size of the current SPU packet.
    pub i_spu_size: u32,
    /// Byte length of the RLE payload section (control offset minus 4-byte header).
    pub i_rle_size: u32,
    /// Accumulated byte count across queued input blocks for the current packet.
    pub i_spu: u32,

    /// Reassembly chain of pending input frames (`block_t *p_block`).
    pub p_block: Vec<VlcFrame>,

    /// Contiguous scratch buffer holding the extracted SPU packet bytes.
    pub buffer: Vec<u8>,
    /// Allocated capacity/size tracked for `buffer` (`size_t buffer_size`).
    pub buffer_size: usize,
}

impl Default for DecoderSys {
    fn default() -> Self {
        Self {
            b_packetizer: false,
            b_disabletrans: false,
            b_forcedonly: false,
            i_pts: VLC_TICK_INVALID,
            i_spu_size: 0,
            i_rle_size: 0,
            i_spu: 0,
            p_block: Vec::new(),
            buffer: Vec::new(),
            buffer_size: 0,
        }
    }
}

impl DecoderSys {
    /// Initializes a new [`DecoderSys`] with mode flags matching `OpenCommon`.
    pub fn new(b_packetizer: bool, b_disabletrans: bool, b_forcedonly: bool) -> Self {
        Self {
            b_packetizer,
            b_disabletrans,
            b_forcedonly,
            ..Self::default()
        }
    }

    /// Resets per-packet reassembly state after an SPU packet is decoded or discarded.
    pub fn reset_packet_state(&mut self) {
        self.i_spu_size = 0;
        self.i_rle_size = 0;
        self.i_spu = 0;
        self.p_block.clear();
    }

    /// Ensures `buffer` can hold at least `required_size` bytes and updates `buffer_size`.
    pub fn ensure_buffer_capacity(&mut self, required_size: usize) {
        if self.buffer_size < required_size {
            self.buffer.resize(required_size, 0);
            self.buffer_size = required_size;
        }
    }

    /// Returns `true` when enough bytes have been accumulated for the current SPU packet.
    pub const fn is_packet_complete(&self) -> bool {
        self.i_spu_size > 0 && self.i_spu >= self.i_spu_size
    }
}

/// Callback type matching `void (*pf_queue)(decoder_t *, subpicture_t *)`.
pub type SpuQueueFn<D, S> = fn(&mut D, S);

/// Interface corresponding to the `ParsePacket` prototype in `spudec.h`:
/// `void ParsePacket( decoder_t *, void(*pf_queue)(decoder_t *, subpicture_t *) );`
pub trait SpuPacketParser<D, S> {
    /// Parses the assembled SPU packet and submits decoded subpictures via `pf_queue`.
    fn parse_packet<F>(&mut self, decoder: &mut D, pf_queue: F) -> VlcResult<()>
    where
        F: FnMut(&mut D, S);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spu_constants_and_command_roundtrip() {
        assert_eq!(SPU_CHUNK_SIZE, 512);

        let all_cmds = [
            (SPU_CMD_FORCE_DISPLAY, SpuCommand::ForceDisplay),
            (SPU_CMD_START_DISPLAY, SpuCommand::StartDisplay),
            (SPU_CMD_STOP_DISPLAY, SpuCommand::StopDisplay),
            (SPU_CMD_SET_PALETTE, SpuCommand::SetPalette),
            (SPU_CMD_SET_ALPHACHANNEL, SpuCommand::SetAlphaChannel),
            (SPU_CMD_SET_COORDINATES, SpuCommand::SetCoordinates),
            (SPU_CMD_SET_OFFSETS, SpuCommand::SetOffsets),
            (SPU_CMD_SET_COLCON, SpuCommand::SetColcon),
            (SPU_CMD_END, SpuCommand::End),
        ];

        for (raw, expected) in all_cmds {
            assert_eq!(SpuCommand::from_byte(raw), Some(expected));
            assert_eq!(SpuCommand::try_from(raw), Ok(expected));
            assert_eq!(expected.as_byte(), raw);
        }

        assert_eq!(SpuCommand::from_byte(0x08), None);
        assert!(matches!(
            SpuCommand::try_from(0xfe),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_decoder_sys_defaults_and_state_transitions() {
        let mut sys = DecoderSys::new(false, true, true);
        assert!(!sys.b_packetizer);
        assert!(sys.b_disabletrans);
        assert!(sys.b_forcedonly);
        assert_eq!(sys.i_pts, VLC_TICK_INVALID);
        assert_eq!(sys.i_spu_size, 0);
        assert_eq!(sys.i_rle_size, 0);
        assert_eq!(sys.i_spu, 0);
        assert!(sys.p_block.is_empty());
        assert_eq!(sys.buffer_size, 0);
        assert!(!sys.is_packet_complete());

        sys.ensure_buffer_capacity(SPU_CHUNK_SIZE);
        assert_eq!(sys.buffer_size, SPU_CHUNK_SIZE);
        assert_eq!(sys.buffer.len(), SPU_CHUNK_SIZE);

        // Smaller request keeps existing buffer size unchanged.
        sys.ensure_buffer_capacity(128);
        assert_eq!(sys.buffer_size, SPU_CHUNK_SIZE);

        sys.i_spu_size = 64;
        sys.i_rle_size = 40;
        sys.i_spu = 32;
        sys.p_block.push(VlcFrame::new(vec![0u8; 32]));
        assert!(!sys.is_packet_complete());

        sys.i_spu = 64;
        assert!(sys.is_packet_complete());

        sys.reset_packet_state();
        assert_eq!(sys.i_spu_size, 0);
        assert_eq!(sys.i_rle_size, 0);
        assert_eq!(sys.i_spu, 0);
        assert!(sys.p_block.is_empty());
        assert!(!sys.is_packet_complete());
    }

    #[test]
    fn test_spu_packet_parser_trait_invocation() {
        struct MockParser;
        struct MockDecoder {
            queued: Vec<u8>,
        }

        impl SpuPacketParser<MockDecoder, u8> for MockParser {
            fn parse_packet<F>(&mut self, decoder: &mut MockDecoder, mut pf_queue: F) -> VlcResult<()>
            where
                F: FnMut(&mut MockDecoder, u8),
            {
                pf_queue(decoder, SPU_CMD_START_DISPLAY);
                pf_queue(decoder, SPU_CMD_END);
                Ok(())
            }
        }

        let mut parser = MockParser;
        let mut decoder = MockDecoder { queued: Vec::new() };
        let res = parser.parse_packet(&mut decoder, |dec, cmd| dec.queued.push(cmd));
        assert_eq!(res, Ok(()));
        assert_eq!(decoder.queued, vec![SPU_CMD_START_DISPLAY, SPU_CMD_END]);
    }
}
