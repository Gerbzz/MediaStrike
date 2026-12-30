//! Pure-Rust port of `videolan/vlc` `modules/packetizer/mpegaudio.h`.
//!
//! Upstream provenance:
//! - File: `modules/packetizer/mpegaudio.h`
//! - Copyright (C) 2001-2016 VLC authors and VideoLAN, 2022 VideoLabs
//! - Authors: Laurent Aimar, Eric Petit, Christophe Massiot, Gildas Bazin
//! - License: LGPL-2.1-or-later

use crate::prelude::*;

/// Channel configuration bitmask (`vlc_channel_mask` from `include/vlc_es.h`).
pub type VlcChannelMask = u16;

/// Center / front-center channel bit (`AOUT_CHAN_CENTER`).
pub const AOUT_CHAN_CENTER: VlcChannelMask = 1 << 0;
/// Left / front-left channel bit (`AOUT_CHAN_LEFT`).
pub const AOUT_CHAN_LEFT: VlcChannelMask = 1 << 1;
/// Right / front-right channel bit (`AOUT_CHAN_RIGHT`).
pub const AOUT_CHAN_RIGHT: VlcChannelMask = 1 << 2;

/// Mono channel mask (`AOUT_CHANS_MONO`).
pub const AOUT_CHANS_MONO: VlcChannelMask = AOUT_CHAN_CENTER;
/// Stereo channel mask (`AOUT_CHANS_STEREO`).
pub const AOUT_CHANS_STEREO: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;

/// Dual-mono channel mode flag (`AOUT_CHANMODE_DUALMONO`).
pub const AOUT_CHANMODE_DUALMONO: u16 = 0x1;

/// MPEG audio bitrate lookup table in kbps (`[version_index][layer - 1][bitrate_index]`).
pub const MPGA_BITRATE_TABLE: [[[u16; 16]; 3]; 2] = [
    [
        // v1 l1
        [
            0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448, 0,
        ],
        // v1 l2
        [
            0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 0,
        ],
        // v1 l3
        [
            0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0,
        ],
    ],
    [
        // v2 l1
        [
            0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256, 0,
        ],
        // v2 l2
        [
            0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0,
        ],
        // v2 l3
        [
            0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0,
        ],
    ],
];

/// MPEG audio sample rate lookup table in Hz (`[version_index][samplerate_index]`).
/// Version 1 then version 2 (version 2.5 halves the version 2 rate).
pub const MPGA_SAMPLERATE_TABLE: [[u16; 4]; 2] = [
    [44100, 48000, 32000, 0],
    [22050, 24000, 16000, 0],
];

/// Parsed MPEG audio frame sync header (`struct mpga_frameheader_s`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MpgaFrameHeader {
    pub i_layer: u8,
    pub i_channels: u8,
    pub i_channels_conf: VlcChannelMask,
    pub i_chan_mode: u16,
    pub i_bit_rate: u16,
    pub i_sample_rate: u16,
    pub i_samples_per_frame: u16,
    pub i_frame_size: u32,
    pub i_max_frame_size: u32,
}

/// Parse an MPEG audio 32-bit frame header (`mpga_decode_frameheader`).
pub fn mpga_decode_frameheader(i_header: u32) -> VlcResult<MpgaFrameHeader> {
    let mut h = MpgaFrameHeader::default();
    mpga_decode_frameheader_into(i_header, &mut h)?;
    Ok(h)
}

/// Parse an MPEG audio 32-bit frame header into an existing [`MpgaFrameHeader`].
pub fn mpga_decode_frameheader_into(
    i_header: u32,
    h: &mut MpgaFrameHeader,
) -> VlcResult<()> {
    let b_mpeg_2_5 = ((i_header & 0x10_0000) >> 20) == 0;
    let i_version_index = (1 - ((i_header & 0x08_0000) >> 19)) as usize;
    let i_layer = (4 - ((i_header & 0x06_0000) >> 17)) as u8;
    // let b_crc = ((i_header >> 16) & 0x01) == 0;
    let i_bitrate_index = ((i_header & 0xf000) >> 12) as usize;
    let i_samplerate_index = ((i_header & 0x0c00) >> 10) as usize;
    let b_padding = (i_header & 0x0200) >> 9;
    // Extension
    let i_mode = ((i_header & 0x00c0) >> 6) as u8;
    // Modeext, copyright & original
    let i_emphasis = (i_header & 0x0003) as u8;

    h.i_layer = i_layer;
    h.i_chan_mode = 0;

    if i_layer == 4
        || i_bitrate_index == 0x0f
        || i_samplerate_index == 0x03
        || i_emphasis == 0x02
    {
        return Err(VlcError::InvalidArg(
            "invalid MPEG audio frame header".to_string(),
        ));
    }

    match i_mode {
        // dual-mono
        2 => {
            h.i_chan_mode = AOUT_CHANMODE_DUALMONO;
            h.i_channels = 2;
            h.i_channels_conf = AOUT_CHANS_STEREO;
        }
        // stereo / joint stereo
        0 | 1 => {
            h.i_channels = 2;
            h.i_channels_conf = AOUT_CHANS_STEREO;
        }
        // mono
        3 => {
            h.i_channels = 1;
            h.i_channels_conf = AOUT_CHANS_MONO;
        }
        _ => {
            return Err(VlcError::InvalidArg(
                "invalid MPEG audio channel mode".to_string(),
            ));
        }
    }

    let layer_idx = usize::from(i_layer - 1);
    let i_max_bit_rate = MPGA_BITRATE_TABLE[i_version_index][layer_idx][14];
    h.i_bit_rate = MPGA_BITRATE_TABLE[i_version_index][layer_idx][i_bitrate_index];
    h.i_sample_rate = MPGA_SAMPLERATE_TABLE[i_version_index][i_samplerate_index];

    if b_mpeg_2_5 {
        h.i_sample_rate /= 2;
    }

    let bit_rate = u32::from(h.i_bit_rate);
    let max_bit_rate = u32::from(i_max_bit_rate);
    let sample_rate = u32::from(h.i_sample_rate);

    match i_layer {
        1 => {
            h.i_frame_size = (12_000 * bit_rate / sample_rate + b_padding) * 4;
            h.i_max_frame_size = (12_000 * max_bit_rate / sample_rate + 1) * 4;
            h.i_samples_per_frame = 384;
        }
        2 => {
            h.i_frame_size = 144_000 * bit_rate / sample_rate + b_padding;
            h.i_max_frame_size = 144_000 * max_bit_rate / sample_rate + 1;
            h.i_samples_per_frame = 1152;
        }
        3 => {
            let factor = if i_version_index != 0 { 72_000 } else { 144_000 };
            h.i_frame_size = factor * bit_rate / sample_rate + b_padding;
            h.i_max_frame_size = factor * max_bit_rate / sample_rate + 1;
            h.i_samples_per_frame = if i_version_index != 0 { 576 } else { 1152 };
        }
        _ => {
            return Err(VlcError::InvalidArg(
                "invalid MPEG audio layer".to_string(),
            ));
        }
    }

    // Free bitrate mode can support higher bitrates
    if h.i_bit_rate == 0 {
        h.i_max_frame_size *= 2;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_mpeg1_layer3_stereo() {
        // Sync 0xFFE, MPEG-1 (11), Layer III (01), no CRC (1),
        // bitrate idx 9 (128 kbps), samplerate idx 0 (44100 Hz), padding 0, stereo (00)
        let hdr = 0xFFFB_9000;
        let parsed = mpga_decode_frameheader(hdr).expect("valid MPEG-1 Layer III header");
        assert_eq!(parsed.i_layer, 3);
        assert_eq!(parsed.i_channels, 2);
        assert_eq!(parsed.i_channels_conf, AOUT_CHANS_STEREO);
        assert_eq!(parsed.i_chan_mode, 0);
        assert_eq!(parsed.i_bit_rate, 128);
        assert_eq!(parsed.i_sample_rate, 44100);
        assert_eq!(parsed.i_samples_per_frame, 1152);
        assert_eq!(parsed.i_frame_size, 417);
        assert_eq!(parsed.i_max_frame_size, 1045);
    }

    #[test]
    fn decode_mpeg25_layer3_dualmono_and_mpeg1_layer1_mono() {
        // MPEG-2.5 (00), Layer III (01), no CRC (1),
        // bitrate idx 8 (64 kbps), samplerate idx 2 (16000 / 2 = 8000 Hz), padding 1, dual-mono (10)
        let hdr_25 = 0xFFE3_8A80;
        let p25 = mpga_decode_frameheader(hdr_25).expect("valid MPEG-2.5 header");
        assert_eq!(p25.i_layer, 3);
        assert_eq!(p25.i_channels, 2);
        assert_eq!(p25.i_channels_conf, AOUT_CHANS_STEREO);
        assert_eq!(p25.i_chan_mode, AOUT_CHANMODE_DUALMONO);
        assert_eq!(p25.i_bit_rate, 64);
        assert_eq!(p25.i_sample_rate, 8000);
        assert_eq!(p25.i_samples_per_frame, 576);
        assert_eq!(p25.i_frame_size, 577);
        assert_eq!(p25.i_max_frame_size, 1441);

        // MPEG-1 (11), Layer I (11), no CRC (1),
        // bitrate idx 10 (320 kbps), samplerate idx 1 (48000 Hz), padding 1, mono (11)
        let hdr_l1 = 0xFFFF_A6C0;
        let pl1 = mpga_decode_frameheader(hdr_l1).expect("valid Layer I mono header");
        assert_eq!(pl1.i_layer, 1);
        assert_eq!(pl1.i_channels, 1);
        assert_eq!(pl1.i_channels_conf, AOUT_CHANS_MONO);
        assert_eq!(pl1.i_chan_mode, 0);
        assert_eq!(pl1.i_bit_rate, 320);
        assert_eq!(pl1.i_sample_rate, 48000);
        assert_eq!(pl1.i_samples_per_frame, 384);
        assert_eq!(pl1.i_frame_size, 324);
        assert_eq!(pl1.i_max_frame_size, 452);
    }

    #[test]
    fn decode_free_bitrate_layer2_doubles_max_frame_size() {
        // MPEG-1 (11), Layer II (10), no CRC (1),
        // bitrate idx 0 (free bitrate), samplerate idx 1 (48000 Hz), padding 0, stereo (00)
        let hdr = 0xFFFD_0400;
        let parsed = mpga_decode_frameheader(hdr).expect("valid free-bitrate Layer II header");
        assert_eq!(parsed.i_layer, 2);
        assert_eq!(parsed.i_bit_rate, 0);
        assert_eq!(parsed.i_sample_rate, 48000);
        assert_eq!(parsed.i_samples_per_frame, 1152);
        assert_eq!(parsed.i_frame_size, 0);
        assert_eq!(parsed.i_max_frame_size, (144_000 * 384 / 48_000 + 1) * 2);
    }

    #[test]
    fn reject_invalid_header_fields() {
        // Reserved layer (00 -> i_layer == 4)
        assert!(mpga_decode_frameheader(0xFFF9_9000).is_err());
        // Forbidden bitrate index (0x0f)
        assert!(mpga_decode_frameheader(0xFFFB_F000).is_err());
        // Reserved sample rate index (0x03)
        assert!(mpga_decode_frameheader(0xFFFB_9C00).is_err());
        // Reserved emphasis (0x02)
        assert!(mpga_decode_frameheader(0xFFFB_9002).is_err());
    }
}
