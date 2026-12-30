//! Pure-Rust port of `videolan/vlc` `modules/audio_output/apple/channel_layout.c`.
//!
//! Common CoreAudio channel layout mapping for iOS, macOS, and visionOS audio
//! outputs.
//!
//! Upstream provenance:
//! - Source: `modules/audio_output/apple/channel_layout.c` (and `channel_layout.h`)
//! - Copyright (C) 2024 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Bitmask of VLC physical audio channels (`vlc_channel_mask` in `vlc_es.h`).
pub type VlcChannelMask = u16;

/// CoreAudio channel label (`AudioChannelLabel` in `CoreAudio/CoreAudioTypes.h`).
pub type AudioChannelLabel = u32;

/// CoreAudio channel layout tag (`AudioChannelLayoutTag` in `CoreAudio/CoreAudioTypes.h`).
pub type AudioChannelLayoutTag = u32;

/// CoreAudio channel bitmap (`AudioChannelBitmap` in `CoreAudio/CoreAudioTypes.h`).
pub type AudioChannelBitmap = u32;

/// CoreAudio channel flags (`AudioChannelFlags` in `CoreAudio/CoreAudioTypes.h`).
pub type AudioChannelFlags = u32;

// VLC physical audio channel bit masks (`include/vlc_es.h`).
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

pub const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: VlcChannelMask = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: VlcChannelMask = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_6_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_7_0: VlcChannelMask = AOUT_CHANS_6_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_7_1: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER | AOUT_CHAN_LFE | AOUT_CHANS_MIDDLE;

/// Maximum number of mapped physical channels (`AOUT_CHAN_MAX` in `vlc_es.h`).
pub const AOUT_CHAN_MAX: usize = 15;

/// Internal VLC WG4 channel order (`pi_vlc_chan_order_wg4` in `vlc_aout.h`).
pub const PI_VLC_CHAN_ORDER_WG4: [VlcChannelMask; AOUT_CHAN_MAX] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_FRONT_LEFT_CENTER,
    AOUT_CHAN_FRONT_RIGHT_CENTER,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_TOP_CENTER,
    AOUT_CHAN_TOP_FRONT_CENTER,
    AOUT_CHAN_TOP_FRONT_LEFT,
    AOUT_CHAN_TOP_FRONT_RIGHT,
];

// Apple CoreAudio `AudioChannelLabel` constants (`CoreAudioTypes.h`).
pub const K_AUDIO_CHANNEL_LABEL_LEFT: AudioChannelLabel = 1;
pub const K_AUDIO_CHANNEL_LABEL_RIGHT: AudioChannelLabel = 2;
pub const K_AUDIO_CHANNEL_LABEL_CENTER: AudioChannelLabel = 3;
pub const K_AUDIO_CHANNEL_LABEL_LFE_SCREEN: AudioChannelLabel = 4;
pub const K_AUDIO_CHANNEL_LABEL_LEFT_SURROUND: AudioChannelLabel = 5;
pub const K_AUDIO_CHANNEL_LABEL_RIGHT_SURROUND: AudioChannelLabel = 6;
pub const K_AUDIO_CHANNEL_LABEL_LEFT_CENTER: AudioChannelLabel = 7;
pub const K_AUDIO_CHANNEL_LABEL_RIGHT_CENTER: AudioChannelLabel = 8;
pub const K_AUDIO_CHANNEL_LABEL_CENTER_SURROUND: AudioChannelLabel = 9;
pub const K_AUDIO_CHANNEL_LABEL_LEFT_SURROUND_DIRECT: AudioChannelLabel = 10;
pub const K_AUDIO_CHANNEL_LABEL_RIGHT_SURROUND_DIRECT: AudioChannelLabel = 11;
pub const K_AUDIO_CHANNEL_LABEL_TOP_CENTER_SURROUND: AudioChannelLabel = 12;
pub const K_AUDIO_CHANNEL_LABEL_VERTICAL_HEIGHT_LEFT: AudioChannelLabel = 13;
pub const K_AUDIO_CHANNEL_LABEL_VERTICAL_HEIGHT_CENTER: AudioChannelLabel = 14;
pub const K_AUDIO_CHANNEL_LABEL_VERTICAL_HEIGHT_RIGHT: AudioChannelLabel = 15;
pub const K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_LEFT: AudioChannelLabel = 33;
pub const K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_RIGHT: AudioChannelLabel = 34;

// Apple CoreAudio `AudioChannelLayoutTag` constants (`CoreAudioTypes.h`).
pub const K_AUDIO_CHANNEL_LAYOUT_TAG_USE_CHANNEL_DESCRIPTIONS: AudioChannelLayoutTag = 0;
pub const K_AUDIO_CHANNEL_LAYOUT_TAG_MONO: AudioChannelLayoutTag = (100 << 16) | 1;
pub const K_AUDIO_CHANNEL_LAYOUT_TAG_STEREO: AudioChannelLayoutTag = (101 << 16) | 2;
pub const K_AUDIO_CHANNEL_LAYOUT_TAG_STEREO_HEADPHONES: AudioChannelLayoutTag = (102 << 16) | 2;

// Apple CoreAudio `AudioChannelFlags` constants (`CoreAudioTypes.h`).
pub const K_AUDIO_CHANNEL_FLAGS_ALL_OFF: AudioChannelFlags = 0;

/// Single entry in the VLC-to-CoreAudio channel mapping table.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CoreAudioVlcChannel {
    pub vlc_channel: VlcChannelMask,
    pub apple_channel: AudioChannelLabel,
}

/// Mapping table between VLC channel masks and CoreAudio `AudioChannelLabel`s.
///
/// Preserves the exact order from `channel_layout.c`, including the trailing
/// `LeftSurroundDirect`/`RightSurroundDirect` fallback entries used only when
/// translating from Apple labels back to VLC channel masks.
pub const COREAUDIO_VLC_CHANNELS: [CoreAudioVlcChannel; 17] = [
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_LEFT,
        apple_channel: K_AUDIO_CHANNEL_LABEL_LEFT,
    },
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_RIGHT,
        apple_channel: K_AUDIO_CHANNEL_LABEL_RIGHT,
    },
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_CENTER,
        apple_channel: K_AUDIO_CHANNEL_LABEL_CENTER,
    },
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_LFE,
        apple_channel: K_AUDIO_CHANNEL_LABEL_LFE_SCREEN,
    },
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_REARLEFT,
        apple_channel: K_AUDIO_CHANNEL_LABEL_LEFT_SURROUND,
    },
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_REARRIGHT,
        apple_channel: K_AUDIO_CHANNEL_LABEL_RIGHT_SURROUND,
    },
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_MIDDLELEFT,
        apple_channel: K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_LEFT,
    },
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_MIDDLERIGHT,
        apple_channel: K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_RIGHT,
    },
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_REARCENTER,
        apple_channel: K_AUDIO_CHANNEL_LABEL_CENTER_SURROUND,
    },
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_FRONT_LEFT_CENTER,
        apple_channel: K_AUDIO_CHANNEL_LABEL_LEFT_CENTER,
    },
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_FRONT_RIGHT_CENTER,
        apple_channel: K_AUDIO_CHANNEL_LABEL_RIGHT_CENTER,
    },
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_TOP_CENTER,
        apple_channel: K_AUDIO_CHANNEL_LABEL_TOP_CENTER_SURROUND,
    },
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_TOP_FRONT_CENTER,
        apple_channel: K_AUDIO_CHANNEL_LABEL_VERTICAL_HEIGHT_CENTER,
    },
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_TOP_FRONT_LEFT,
        apple_channel: K_AUDIO_CHANNEL_LABEL_VERTICAL_HEIGHT_LEFT,
    },
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_TOP_FRONT_RIGHT,
        apple_channel: K_AUDIO_CHANNEL_LABEL_VERTICAL_HEIGHT_RIGHT,
    },
    // duplicate/bogus mapping
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_MIDDLELEFT,
        apple_channel: K_AUDIO_CHANNEL_LABEL_LEFT_SURROUND_DIRECT,
    },
    CoreAudioVlcChannel {
        vlc_channel: AOUT_CHAN_MIDDLERIGHT,
        apple_channel: K_AUDIO_CHANNEL_LABEL_RIGHT_SURROUND_DIRECT,
    },
];

/// CoreAudio `AudioChannelDescription`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct AudioChannelDescription {
    pub m_channel_label: AudioChannelLabel,
    pub m_channel_flags: AudioChannelFlags,
    pub m_coordinates: [f32; 3],
}

impl AudioChannelDescription {
    /// C `sizeof(AudioChannelDescription)` (2 u32s + 3 f32s = 20 bytes).
    pub const C_SIZE: usize = 20;
}

/// CoreAudio `AudioChannelLayout`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AudioChannelLayout {
    pub m_channel_layout_tag: AudioChannelLayoutTag,
    pub m_channel_bitmap: AudioChannelBitmap,
    pub m_number_channel_descriptions: u32,
    pub m_channel_descriptions: Vec<AudioChannelDescription>,
}

impl AudioChannelLayout {
    /// C `sizeof(AudioChannelLayout)` (header + 1 trailing `AudioChannelDescription` = 32 bytes).
    pub const C_BASE_SIZE: usize = 12 + AudioChannelDescription::C_SIZE;

    /// Computes the exact C allocation byte size that `channel_layout_MapFromVLC`
    /// would allocate for `channels` descriptions.
    pub fn c_alloc_size(channels: usize) -> Option<usize> {
        if channels <= 2 {
            Some(Self::C_BASE_SIZE)
        } else {
            channels
                .checked_mul(AudioChannelDescription::C_SIZE)
                .and_then(|desc_bytes| desc_bytes.checked_add(Self::C_BASE_SIZE))
        }
    }
}

/// Subset of `audio_output_t::current_sink_info` needed by `channel_layout_MapFromVLC`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioOutputSinkInfo {
    pub headphones: bool,
}

/// Subset of VLC's `audio_output_t` needed by `channel_layout_MapFromVLC`.
#[derive(Debug, Clone, Default)]
pub struct AudioOutput {
    pub current_sink_info: AudioOutputSinkInfo,
    pub debug_logs: Vec<String>,
}

/// Subset of VLC's `audio_sample_format_t` (`audio_format_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioSampleFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_physical_channels: VlcChannelMask,
    pub i_chan_mode: u16,
    pub i_channels: u8,
}

/// Equivalent to `aout_FormatNbChannels` in `include/vlc_aout.h`.
#[inline]
pub const fn aout_format_nb_channels(fmt: &AudioSampleFormat) -> usize {
    fmt.i_physical_channels.count_ones() as usize
}

/// Swaps middle (side) surround and rear surround channel bits (`VLCSwapRearChannel`).
#[inline]
pub const fn vlc_swap_rear_channel(chan: VlcChannelMask) -> VlcChannelMask {
    match chan {
        AOUT_CHAN_MIDDLELEFT => AOUT_CHAN_REARLEFT,
        AOUT_CHAN_MIDDLERIGHT => AOUT_CHAN_REARRIGHT,
        AOUT_CHAN_REARLEFT => AOUT_CHAN_MIDDLELEFT,
        AOUT_CHAN_REARRIGHT => AOUT_CHAN_MIDDLERIGHT,
        _ => chan,
    }
}

/// Converts a single VLC channel bit mask to a CoreAudio `AudioChannelLabel`
/// (`VlcChanToAudioChannelLabel`).
pub fn vlc_chan_to_audio_channel_label(
    chan: VlcChannelMask,
    swap_rear_surround: bool,
) -> VlcResult<AudioChannelLabel> {
    let chan = if swap_rear_surround {
        vlc_swap_rear_channel(chan)
    } else {
        chan
    };

    for entry in &COREAUDIO_VLC_CHANNELS {
        if chan == entry.vlc_channel {
            return Ok(entry.apple_channel);
        }
    }

    Err(VlcError::InvalidArg(format!(
        "unmapped VLC channel mask 0x{chan:04x}"
    )))
}

/// Converts a CoreAudio `AudioChannelLabel` to a VLC channel mask
/// (`AudioChannelLabelToVlcChan`). Returns `0` if the label is not mapped.
pub fn audio_channel_label_to_vlc_chan(
    chan: AudioChannelLabel,
    swap_rear_surround: bool,
) -> VlcChannelMask {
    for entry in &COREAUDIO_VLC_CHANNELS {
        if chan == entry.apple_channel {
            let vlc = entry.vlc_channel;
            if swap_rear_surround {
                return vlc_swap_rear_channel(vlc);
            }
            return vlc;
        }
    }
    0
}

/// Maps a VLC `AudioSampleFormat` into a CoreAudio `AudioChannelLayout` and its
/// C allocation byte size (`channel_layout_MapFromVLC`).
pub fn channel_layout_map_from_vlc(
    p_aout: &mut AudioOutput,
    fmt: &AudioSampleFormat,
) -> VlcResult<(AudioChannelLayout, usize)> {
    let channels = aout_format_nb_channels(fmt);

    // Stereo on visionOS via AVSampleBufferAudioRenderer doesn't work with the
    // UseChannelDescriptions tag, so use Mono and Stereo tags.
    if channels <= 2 {
        let size = AudioChannelLayout::C_BASE_SIZE;
        let tag = if channels == 1 {
            K_AUDIO_CHANNEL_LAYOUT_TAG_MONO
        } else if p_aout.current_sink_info.headphones {
            K_AUDIO_CHANNEL_LAYOUT_TAG_STEREO_HEADPHONES
        } else {
            K_AUDIO_CHANNEL_LAYOUT_TAG_STEREO
        };

        return Ok((
            AudioChannelLayout {
                m_channel_layout_tag: tag,
                m_channel_bitmap: 0,
                m_number_channel_descriptions: 0,
                m_channel_descriptions: Vec::new(),
            },
            size,
        ));
    }

    let size = AudioChannelLayout::c_alloc_size(channels).ok_or(VlcError::NoMem)?;

    let swap_rear_surround = (fmt.i_physical_channels & AOUT_CHANS_7_0) == AOUT_CHANS_7_0;
    if swap_rear_surround {
        p_aout.debug_logs.push(
            "swapping Surround and RearSurround channels for 7.1 Rear Surround".to_string(),
        );
    }

    let mut descriptions = Vec::with_capacity(channels);
    for &vlcchan in &PI_VLC_CHAN_ORDER_WG4 {
        if (vlcchan & fmt.i_physical_channels) == 0 {
            continue;
        }

        let label = vlc_chan_to_audio_channel_label(vlcchan, swap_rear_surround)?;
        descriptions.push(AudioChannelDescription {
            m_channel_label: label,
            m_channel_flags: K_AUDIO_CHANNEL_FLAGS_ALL_OFF,
            m_coordinates: [0.0; 3],
        });
    }

    p_aout
        .debug_logs
        .push("VLC keeping the same input layout".to_string());

    Ok((
        AudioChannelLayout {
            m_channel_layout_tag: K_AUDIO_CHANNEL_LAYOUT_TAG_USE_CHANNEL_DESCRIPTIONS,
            m_channel_bitmap: 0,
            m_number_channel_descriptions: channels as u32,
            m_channel_descriptions: descriptions,
        },
        size,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mono_and_stereo_tags_honor_headphones() {
        let mut aout = AudioOutput::default();
        let mono = AudioSampleFormat {
            i_physical_channels: AOUT_CHAN_CENTER,
            ..Default::default()
        };
        let (layout, size) = channel_layout_map_from_vlc(&mut aout, &mono).unwrap();
        assert_eq!(layout.m_channel_layout_tag, K_AUDIO_CHANNEL_LAYOUT_TAG_MONO);
        assert_eq!(size, AudioChannelLayout::C_BASE_SIZE);
        assert!(layout.m_channel_descriptions.is_empty());

        let stereo = AudioSampleFormat {
            i_physical_channels: AOUT_CHANS_FRONT,
            ..Default::default()
        };
        let (speakers, _) = channel_layout_map_from_vlc(&mut aout, &stereo).unwrap();
        assert_eq!(
            speakers.m_channel_layout_tag,
            K_AUDIO_CHANNEL_LAYOUT_TAG_STEREO
        );

        aout.current_sink_info.headphones = true;
        let (headphones, _) = channel_layout_map_from_vlc(&mut aout, &stereo).unwrap();
        assert_eq!(
            headphones.m_channel_layout_tag,
            K_AUDIO_CHANNEL_LAYOUT_TAG_STEREO_HEADPHONES
        );
    }

    #[test]
    fn five_point_one_maps_in_wg4_order_without_rear_swap() {
        let mut aout = AudioOutput::default();
        let fmt = AudioSampleFormat {
            i_physical_channels: AOUT_CHANS_FRONT
                | AOUT_CHAN_CENTER
                | AOUT_CHAN_LFE
                | AOUT_CHANS_REAR,
            ..Default::default()
        };
        let (layout, size) = channel_layout_map_from_vlc(&mut aout, &fmt).unwrap();
        assert_eq!(
            layout.m_channel_layout_tag,
            K_AUDIO_CHANNEL_LAYOUT_TAG_USE_CHANNEL_DESCRIPTIONS
        );
        assert_eq!(layout.m_number_channel_descriptions, 6);
        assert_eq!(
            size,
            AudioChannelLayout::C_BASE_SIZE + 6 * AudioChannelDescription::C_SIZE
        );

        let labels: Vec<AudioChannelLabel> = layout
            .m_channel_descriptions
            .iter()
            .map(|d| d.m_channel_label)
            .collect();
        assert_eq!(
            labels,
            vec![
                K_AUDIO_CHANNEL_LABEL_LEFT,
                K_AUDIO_CHANNEL_LABEL_RIGHT,
                K_AUDIO_CHANNEL_LABEL_LEFT_SURROUND,
                K_AUDIO_CHANNEL_LABEL_RIGHT_SURROUND,
                K_AUDIO_CHANNEL_LABEL_CENTER,
                K_AUDIO_CHANNEL_LABEL_LFE_SCREEN,
            ]
        );
        assert!(layout
            .m_channel_descriptions
            .iter()
            .all(|d| d.m_channel_flags == K_AUDIO_CHANNEL_FLAGS_ALL_OFF));
    }

    #[test]
    fn seven_point_one_swaps_middle_and_rear_surround_channels() {
        let mut aout = AudioOutput::default();
        let fmt = AudioSampleFormat {
            i_physical_channels: AOUT_CHANS_7_1,
            ..Default::default()
        };
        let (layout, _) = channel_layout_map_from_vlc(&mut aout, &fmt).unwrap();
        assert_eq!(layout.m_number_channel_descriptions, 8);
        assert!(aout
            .debug_logs
            .iter()
            .any(|msg| msg.contains("7.1 Rear Surround")));

        // WG4 emits MIDDLELEFT/RIGHT before REARLEFT/RIGHT; with 7.0 swap active,
        // MIDDLE* become LeftSurround/RightSurround and REAR* become RearSurroundLeft/Right.
        let labels: Vec<AudioChannelLabel> = layout
            .m_channel_descriptions
            .iter()
            .map(|d| d.m_channel_label)
            .collect();
        assert_eq!(
            labels,
            vec![
                K_AUDIO_CHANNEL_LABEL_LEFT,
                K_AUDIO_CHANNEL_LABEL_RIGHT,
                K_AUDIO_CHANNEL_LABEL_LEFT_SURROUND,
                K_AUDIO_CHANNEL_LABEL_RIGHT_SURROUND,
                K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_LEFT,
                K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_RIGHT,
                K_AUDIO_CHANNEL_LABEL_CENTER,
                K_AUDIO_CHANNEL_LABEL_LFE_SCREEN,
            ]
        );
    }

    #[test]
    fn apple_label_to_vlc_chan_handles_direct_surround_and_unknown() {
        assert_eq!(
            audio_channel_label_to_vlc_chan(K_AUDIO_CHANNEL_LABEL_LEFT_SURROUND_DIRECT, false),
            AOUT_CHAN_MIDDLELEFT
        );
        assert_eq!(
            audio_channel_label_to_vlc_chan(K_AUDIO_CHANNEL_LABEL_RIGHT_SURROUND_DIRECT, true),
            AOUT_CHAN_REARRIGHT
        );
        assert_eq!(
            audio_channel_label_to_vlc_chan(K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_LEFT, false),
            AOUT_CHAN_MIDDLELEFT
        );
        assert_eq!(audio_channel_label_to_vlc_chan(9999, false), 0);
    }

    #[test]
    fn c_alloc_size_checks_overflow() {
        assert_eq!(AudioChannelLayout::c_alloc_size(usize::MAX), None);
        assert_eq!(AudioChannelLayout::c_alloc_size(1), Some(32));
        assert_eq!(AudioChannelLayout::c_alloc_size(8), Some(32 + 8 * 20));
    }
}
