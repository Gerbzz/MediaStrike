//! Pure-Rust port of `videolan/vlc` `modules/demux/windows_audio_commons.h`.
//!
//! Windows Audio common channel-mask remapping helpers between Microsoft
//! `WAVEFORMATEXTENSIBLE` speaker bitmasks (`WAVE_SPEAKER_*`) and VLC internal
//! audio channel bitmasks (`AOUT_CHAN_*` / `vlc_channel_mask`).
//!
//! # Provenance & License
//!
//! Ported from `modules/demux/windows_audio_commons.h` (Copyright (C) 2001-2013
//! VideoLAN, author Denis Charmet), along with the channel mask definitions
//! from `include/vlc_es.h` and `include/vlc_codecs.h`, under the terms of the
//! GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Bit or bitfield from `AOUT_CHAN_*` values (`vlc_channel_mask` in `include/vlc_es.h`).
pub type VlcChannelMask = u16;

// Microsoft speaker definitions (`include/vlc_codecs.h`).
pub const WAVE_SPEAKER_FRONT_LEFT: u32 = 0x1;
pub const WAVE_SPEAKER_FRONT_RIGHT: u32 = 0x2;
pub const WAVE_SPEAKER_FRONT_CENTER: u32 = 0x4;
pub const WAVE_SPEAKER_LOW_FREQUENCY: u32 = 0x8;
pub const WAVE_SPEAKER_BACK_LEFT: u32 = 0x10;
pub const WAVE_SPEAKER_BACK_RIGHT: u32 = 0x20;
pub const WAVE_SPEAKER_FRONT_LEFT_OF_CENTER: u32 = 0x40;
pub const WAVE_SPEAKER_FRONT_RIGHT_OF_CENTER: u32 = 0x80;
pub const WAVE_SPEAKER_BACK_CENTER: u32 = 0x100;
pub const WAVE_SPEAKER_SIDE_LEFT: u32 = 0x200;
pub const WAVE_SPEAKER_SIDE_RIGHT: u32 = 0x400;
pub const WAVE_SPEAKER_TOP_CENTER: u32 = 0x800;
pub const WAVE_SPEAKER_TOP_FRONT_LEFT: u32 = 0x1000;
pub const WAVE_SPEAKER_TOP_FRONT_CENTER: u32 = 0x2000;
pub const WAVE_SPEAKER_TOP_FRONT_RIGHT: u32 = 0x4000;
pub const WAVE_SPEAKER_TOP_BACK_LEFT: u32 = 0x8000;
pub const WAVE_SPEAKER_TOP_BACK_CENTER: u32 = 0x10000;
pub const WAVE_SPEAKER_TOP_BACK_RIGHT: u32 = 0x20000;

// VLC audio output channel bit flags (`include/vlc_es.h`).
pub const AOUT_CHAN_FRONT_CENTER: VlcChannelMask = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: VlcChannelMask = 1 << 3;
pub const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4;
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: VlcChannelMask = 1 << 7;
pub const AOUT_CHAN_SIDE_LEFT: VlcChannelMask = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: VlcChannelMask = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: VlcChannelMask = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: VlcChannelMask = 1 << 11;
pub const AOUT_CHAN_FRONT_LFE_LEFT: VlcChannelMask = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: VlcChannelMask = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: VlcChannelMask = 1 << 14;

pub const AOUT_CHAN_LEFT: VlcChannelMask = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: VlcChannelMask = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: VlcChannelMask = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: VlcChannelMask = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: VlcChannelMask = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: VlcChannelMask = AOUT_CHAN_FRONT_LFE_LEFT;

/// Single entry mapping a Windows `WAVE_SPEAKER_*` bit to a VLC `AOUT_CHAN_*` bit.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct WfxChannelMapping {
    pub wav_channel: u32,
    pub vlc_channel: VlcChannelMask,
}

/// Canonical remapping table (`wfx_remapping` in `modules/demux/windows_audio_commons.h`).
///
/// Ordered from lowest Windows speaker bit (`FRONT_LEFT`) through `TOP_FRONT_RIGHT`
/// so bounded channel extraction (`get_channel_mask`) prioritizes standard speakers first.
pub const WFX_REMAPPING: [WfxChannelMapping; 15] = [
    WfxChannelMapping {
        wav_channel: WAVE_SPEAKER_FRONT_LEFT,
        vlc_channel: AOUT_CHAN_LEFT,
    },
    WfxChannelMapping {
        wav_channel: WAVE_SPEAKER_FRONT_RIGHT,
        vlc_channel: AOUT_CHAN_RIGHT,
    },
    WfxChannelMapping {
        wav_channel: WAVE_SPEAKER_FRONT_CENTER,
        vlc_channel: AOUT_CHAN_CENTER,
    },
    WfxChannelMapping {
        wav_channel: WAVE_SPEAKER_LOW_FREQUENCY,
        vlc_channel: AOUT_CHAN_LFE,
    },
    WfxChannelMapping {
        wav_channel: WAVE_SPEAKER_BACK_LEFT,
        vlc_channel: AOUT_CHAN_REARLEFT,
    },
    WfxChannelMapping {
        wav_channel: WAVE_SPEAKER_BACK_RIGHT,
        vlc_channel: AOUT_CHAN_REARRIGHT,
    },
    WfxChannelMapping {
        wav_channel: WAVE_SPEAKER_FRONT_LEFT_OF_CENTER,
        vlc_channel: AOUT_CHAN_FRONT_LEFT_CENTER,
    },
    WfxChannelMapping {
        wav_channel: WAVE_SPEAKER_FRONT_RIGHT_OF_CENTER,
        vlc_channel: AOUT_CHAN_FRONT_RIGHT_CENTER,
    },
    WfxChannelMapping {
        wav_channel: WAVE_SPEAKER_BACK_CENTER,
        vlc_channel: AOUT_CHAN_REARCENTER,
    },
    WfxChannelMapping {
        wav_channel: WAVE_SPEAKER_SIDE_LEFT,
        vlc_channel: AOUT_CHAN_MIDDLELEFT,
    },
    WfxChannelMapping {
        wav_channel: WAVE_SPEAKER_SIDE_RIGHT,
        vlc_channel: AOUT_CHAN_MIDDLERIGHT,
    },
    WfxChannelMapping {
        wav_channel: WAVE_SPEAKER_TOP_CENTER,
        vlc_channel: AOUT_CHAN_TOP_CENTER,
    },
    WfxChannelMapping {
        wav_channel: WAVE_SPEAKER_TOP_FRONT_LEFT,
        vlc_channel: AOUT_CHAN_TOP_FRONT_LEFT,
    },
    WfxChannelMapping {
        wav_channel: WAVE_SPEAKER_TOP_FRONT_CENTER,
        vlc_channel: AOUT_CHAN_TOP_FRONT_CENTER,
    },
    WfxChannelMapping {
        wav_channel: WAVE_SPEAKER_TOP_FRONT_RIGHT,
        vlc_channel: AOUT_CHAN_TOP_FRONT_RIGHT,
    },
];

/// Extracts up to `channels` matching speaker bits from `wvfext_channel_mask`
/// (`getChannelMask` in `modules/demux/windows_audio_commons.h`).
///
/// Resets `*match_count` to `0`, consumes each matched speaker bit from
/// `*wvfext_channel_mask`, increments `*match_count`, and returns the combined
/// VLC channel mask. Any unmapped or excess speaker bits remain set in
/// `*wvfext_channel_mask`.
pub fn get_channel_mask(
    wvfext_channel_mask: &mut u32,
    channels: u32,
    match_count: &mut u32,
) -> VlcChannelMask {
    let mut channel_mask: VlcChannelMask = 0;
    *match_count = 0;
    let mut i = 0;
    while i < WFX_REMAPPING.len() && *match_count < channels {
        let entry = WFX_REMAPPING[i];
        if (*wvfext_channel_mask & entry.wav_channel) != 0 {
            *match_count += 1;
            *wvfext_channel_mask &= !entry.wav_channel;
            channel_mask |= entry.vlc_channel;
        }
        i += 1;
    }
    channel_mask
}

/// Converts a Windows `dwChannelMask` bitmask to a VLC `VlcChannelMask`
/// (`windowsSpeakersToVLC` in `modules/demux/windows_audio_commons.h`).
pub const fn windows_speakers_to_vlc(dw_channel_mask: u32) -> VlcChannelMask {
    let mut physical_channels: VlcChannelMask = 0;
    let mut i = 0;
    while i < WFX_REMAPPING.len() {
        let entry = WFX_REMAPPING[i];
        if (dw_channel_mask & entry.wav_channel) != 0 {
            physical_channels |= entry.vlc_channel;
        }
        i += 1;
    }
    physical_channels
}

/// Converts a VLC `VlcChannelMask` to a Windows `dwChannelMask` bitmask
/// (`VLCToWindowsSpeakers` in `modules/demux/windows_audio_commons.h`).
pub const fn vlc_to_windows_speakers(mask: VlcChannelMask) -> u32 {
    let mut dw_channel_mask: u32 = 0;
    let mut i = 0;
    while i < WFX_REMAPPING.len() {
        let entry = WFX_REMAPPING[i];
        if (mask & entry.vlc_channel) != 0 {
            dw_channel_mask |= entry.wav_channel;
        }
        i += 1;
    }
    dw_channel_mask
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_5_1_and_7_1_channel_masks() {
        let win_5_1 = WAVE_SPEAKER_FRONT_LEFT
            | WAVE_SPEAKER_FRONT_RIGHT
            | WAVE_SPEAKER_FRONT_CENTER
            | WAVE_SPEAKER_LOW_FREQUENCY
            | WAVE_SPEAKER_BACK_LEFT
            | WAVE_SPEAKER_BACK_RIGHT;
        let vlc_5_1 = windows_speakers_to_vlc(win_5_1);
        assert_eq!(
            vlc_5_1,
            AOUT_CHAN_LEFT
                | AOUT_CHAN_RIGHT
                | AOUT_CHAN_CENTER
                | AOUT_CHAN_LFE
                | AOUT_CHAN_REARLEFT
                | AOUT_CHAN_REARRIGHT
        );
        assert_eq!(vlc_to_windows_speakers(vlc_5_1), win_5_1);

        let win_7_1 = win_5_1 | WAVE_SPEAKER_SIDE_LEFT | WAVE_SPEAKER_SIDE_RIGHT;
        let vlc_7_1 = windows_speakers_to_vlc(win_7_1);
        assert_eq!(
            vlc_7_1,
            vlc_5_1 | AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT
        );
        assert_eq!(vlc_to_windows_speakers(vlc_7_1), win_7_1);
    }

    #[test]
    fn get_channel_mask_consumes_up_to_channel_limit() {
        let mut raw_mask = WAVE_SPEAKER_FRONT_LEFT
            | WAVE_SPEAKER_FRONT_RIGHT
            | WAVE_SPEAKER_FRONT_CENTER
            | WAVE_SPEAKER_LOW_FREQUENCY
            | WAVE_SPEAKER_TOP_BACK_LEFT; // unmapped in WFX_REMAPPING
        let mut matched = 99;

        let vlc_mask = get_channel_mask(&mut raw_mask, 2, &mut matched);
        assert_eq!(matched, 2);
        assert_eq!(vlc_mask, AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT);
        assert_eq!(
            raw_mask,
            WAVE_SPEAKER_FRONT_CENTER | WAVE_SPEAKER_LOW_FREQUENCY | WAVE_SPEAKER_TOP_BACK_LEFT
        );
    }

    #[test]
    fn get_channel_mask_handles_zero_channels_and_unmapped_bits() {
        let mut raw_mask = WAVE_SPEAKER_FRONT_LEFT | WAVE_SPEAKER_TOP_BACK_RIGHT;
        let mut matched = 5;

        assert_eq!(get_channel_mask(&mut raw_mask, 0, &mut matched), 0);
        assert_eq!(matched, 0);
        assert_eq!(
            raw_mask,
            WAVE_SPEAKER_FRONT_LEFT | WAVE_SPEAKER_TOP_BACK_RIGHT
        );

        let mut unmapped_only = WAVE_SPEAKER_TOP_BACK_LEFT | WAVE_SPEAKER_TOP_BACK_CENTER;
        assert_eq!(get_channel_mask(&mut unmapped_only, 4, &mut matched), 0);
        assert_eq!(matched, 0);
        assert_eq!(
            unmapped_only,
            WAVE_SPEAKER_TOP_BACK_LEFT | WAVE_SPEAKER_TOP_BACK_CENTER
        );
    }

    #[test]
    fn all_table_entries_round_trip_bijectively() {
        let mut seen_wav = 0u32;
        let mut seen_vlc = 0u16;
        for entry in WFX_REMAPPING {
            assert_eq!(entry.wav_channel.count_ones(), 1);
            assert_eq!(entry.vlc_channel.count_ones(), 1);
            assert_eq!(seen_wav & entry.wav_channel, 0);
            assert_eq!(seen_vlc & entry.vlc_channel, 0);
            seen_wav |= entry.wav_channel;
            seen_vlc |= entry.vlc_channel;

            assert_eq!(windows_speakers_to_vlc(entry.wav_channel), entry.vlc_channel);
            assert_eq!(vlc_to_windows_speakers(entry.vlc_channel), entry.wav_channel);
        }
        assert_eq!(windows_speakers_to_vlc(seen_wav), seen_vlc);
        assert_eq!(vlc_to_windows_speakers(seen_vlc), seen_wav);
    }
}
