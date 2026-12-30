//! Pure-Rust port of `videolan/vlc` `modules/audio_output/apple/channel_layout.h`.
//!
//! Common CoreAudio channel layout declarations and VLC channel mapping helpers
//! for iOS and macOS audio outputs.
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), preserving upstream VLC provenance.

#![allow(non_upper_case_globals)]

use std::mem::size_of;

use crate::prelude::*;

/// Standard VLC success status (`VLC_SUCCESS`).
pub const VLC_SUCCESS: i32 = 0;
/// Standard VLC generic error status (`VLC_EGENERIC`).
pub const VLC_EGENERIC: i32 = -1;
/// Standard VLC out-of-memory error status (`VLC_ENOMEM`).
pub const VLC_ENOMEM: i32 = -12;

/// VLC audio channel bitmask (`vlc_channel_mask` in `include/vlc_es.h`).
pub type VlcChannelMask = u16;
/// C-compatible alias for [`VlcChannelMask`].
pub type vlc_channel_mask = VlcChannelMask;

/// Maximum number of mapped physical channels (`AOUT_CHAN_MAX` in `include/vlc_es.h`).
pub const AOUT_CHAN_MAX: usize = 15;

/// Front center channel mask (`AOUT_CHAN_FRONT_CENTER`).
pub const AOUT_CHAN_FRONT_CENTER: VlcChannelMask = 1 << 0;
/// Front left channel mask (`AOUT_CHAN_FRONT_LEFT`).
pub const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1;
/// Front right channel mask (`AOUT_CHAN_FRONT_RIGHT`).
pub const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2;
/// Front left-of-center channel mask (`AOUT_CHAN_FRONT_LEFT_CENTER`).
pub const AOUT_CHAN_FRONT_LEFT_CENTER: VlcChannelMask = 1 << 3;
/// Rear center channel mask (`AOUT_CHAN_REARCENTER`).
pub const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4;
/// Rear left channel mask (`AOUT_CHAN_REARLEFT`).
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
/// Rear right channel mask (`AOUT_CHAN_REARRIGHT`).
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
/// Front right-of-center channel mask (`AOUT_CHAN_FRONT_RIGHT_CENTER`).
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: VlcChannelMask = 1 << 7;
/// Side / middle left channel mask (`AOUT_CHAN_SIDE_LEFT`).
pub const AOUT_CHAN_SIDE_LEFT: VlcChannelMask = 1 << 8;
/// Side / middle right channel mask (`AOUT_CHAN_SIDE_RIGHT`).
pub const AOUT_CHAN_SIDE_RIGHT: VlcChannelMask = 1 << 9;
/// Top center channel mask (`AOUT_CHAN_TOP_CENTER`).
pub const AOUT_CHAN_TOP_CENTER: VlcChannelMask = 1 << 10;
/// Top front center channel mask (`AOUT_CHAN_TOP_FRONT_CENTER`).
pub const AOUT_CHAN_TOP_FRONT_CENTER: VlcChannelMask = 1 << 11;
/// LFE channel mask (`AOUT_CHAN_FRONT_LFE_LEFT`).
pub const AOUT_CHAN_FRONT_LFE_LEFT: VlcChannelMask = 1 << 12;
/// Top front left channel mask (`AOUT_CHAN_TOP_FRONT_LEFT`).
pub const AOUT_CHAN_TOP_FRONT_LEFT: VlcChannelMask = 1 << 13;
/// Top front right channel mask (`AOUT_CHAN_TOP_FRONT_RIGHT`).
pub const AOUT_CHAN_TOP_FRONT_RIGHT: VlcChannelMask = 1 << 14;

/// Alias for [`AOUT_CHAN_FRONT_LEFT`] (`AOUT_CHAN_LEFT`).
pub const AOUT_CHAN_LEFT: VlcChannelMask = AOUT_CHAN_FRONT_LEFT;
/// Alias for [`AOUT_CHAN_FRONT_RIGHT`] (`AOUT_CHAN_RIGHT`).
pub const AOUT_CHAN_RIGHT: VlcChannelMask = AOUT_CHAN_FRONT_RIGHT;
/// Alias for [`AOUT_CHAN_FRONT_CENTER`] (`AOUT_CHAN_CENTER`).
pub const AOUT_CHAN_CENTER: VlcChannelMask = AOUT_CHAN_FRONT_CENTER;
/// Alias for [`AOUT_CHAN_SIDE_LEFT`] (`AOUT_CHAN_MIDDLELEFT`).
pub const AOUT_CHAN_MIDDLELEFT: VlcChannelMask = AOUT_CHAN_SIDE_LEFT;
/// Alias for [`AOUT_CHAN_SIDE_RIGHT`] (`AOUT_CHAN_MIDDLERIGHT`).
pub const AOUT_CHAN_MIDDLERIGHT: VlcChannelMask = AOUT_CHAN_SIDE_RIGHT;
/// Alias for [`AOUT_CHAN_FRONT_LFE_LEFT`] (`AOUT_CHAN_LFE`).
pub const AOUT_CHAN_LFE: VlcChannelMask = AOUT_CHAN_FRONT_LFE_LEFT;

/// Mono layout mask (`AOUT_CHANS_MONO`).
pub const AOUT_CHANS_MONO: VlcChannelMask = AOUT_CHAN_CENTER;
/// Front stereo pair mask (`AOUT_CHANS_FRONT`).
pub const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
/// Middle/side surround pair mask (`AOUT_CHANS_MIDDLE`).
pub const AOUT_CHANS_MIDDLE: VlcChannelMask = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
/// Rear surround pair mask (`AOUT_CHANS_REAR`).
pub const AOUT_CHANS_REAR: VlcChannelMask = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
/// Stereo layout mask (`AOUT_CHANS_STEREO`).
pub const AOUT_CHANS_STEREO: VlcChannelMask = AOUT_CHANS_FRONT;
/// 4.0 quad layout mask (`AOUT_CHANS_4_0`).
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
/// 5.0 surround layout mask (`AOUT_CHANS_5_0`).
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
/// 5.1 surround layout mask (`AOUT_CHANS_5_1`).
pub const AOUT_CHANS_5_1: VlcChannelMask = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
/// 6.0 surround layout mask (`AOUT_CHANS_6_0`).
pub const AOUT_CHANS_6_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
/// 7.0 surround layout mask (`AOUT_CHANS_7_0`).
pub const AOUT_CHANS_7_0: VlcChannelMask = AOUT_CHANS_6_0 | AOUT_CHAN_CENTER;
/// 7.1 surround layout mask (`AOUT_CHANS_7_1`).
pub const AOUT_CHANS_7_1: VlcChannelMask = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

/// Internal VLC channel ordering (`pi_vlc_chan_order_wg4` in `include/vlc_aout.h`).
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

/// CoreAudio `AudioChannelLabel` (`uint32_t`).
pub type AudioChannelLabel = u32;
/// CoreAudio `AudioChannelLayoutTag` (`uint32_t`).
pub type AudioChannelLayoutTag = u32;
/// CoreAudio `AudioChannelFlags` (`uint32_t`).
pub type AudioChannelFlags = u32;

/// Unknown CoreAudio channel label (`kAudioChannelLabel_Unknown`).
pub const kAudioChannelLabel_Unknown: AudioChannelLabel = 0xFFFF_FFFF;
/// Unused CoreAudio channel label (`kAudioChannelLabel_Unused`).
pub const kAudioChannelLabel_Unused: AudioChannelLabel = 0;
/// Left (`kAudioChannelLabel_Left`).
pub const kAudioChannelLabel_Left: AudioChannelLabel = 1;
/// Right (`kAudioChannelLabel_Right`).
pub const kAudioChannelLabel_Right: AudioChannelLabel = 2;
/// Center (`kAudioChannelLabel_Center`).
pub const kAudioChannelLabel_Center: AudioChannelLabel = 3;
/// LFE screen (`kAudioChannelLabel_LFEScreen`).
pub const kAudioChannelLabel_LFEScreen: AudioChannelLabel = 4;
/// Left surround (`kAudioChannelLabel_LeftSurround`).
pub const kAudioChannelLabel_LeftSurround: AudioChannelLabel = 5;
/// Right surround (`kAudioChannelLabel_RightSurround`).
pub const kAudioChannelLabel_RightSurround: AudioChannelLabel = 6;
/// Left center (`kAudioChannelLabel_LeftCenter`).
pub const kAudioChannelLabel_LeftCenter: AudioChannelLabel = 7;
/// Right center (`kAudioChannelLabel_RightCenter`).
pub const kAudioChannelLabel_RightCenter: AudioChannelLabel = 8;
/// Center surround (`kAudioChannelLabel_CenterSurround`).
pub const kAudioChannelLabel_CenterSurround: AudioChannelLabel = 9;
/// Left surround direct (`kAudioChannelLabel_LeftSurroundDirect`).
pub const kAudioChannelLabel_LeftSurroundDirect: AudioChannelLabel = 10;
/// Right surround direct (`kAudioChannelLabel_RightSurroundDirect`).
pub const kAudioChannelLabel_RightSurroundDirect: AudioChannelLabel = 11;
/// Top center surround (`kAudioChannelLabel_TopCenterSurround`).
pub const kAudioChannelLabel_TopCenterSurround: AudioChannelLabel = 12;
/// Vertical height left (`kAudioChannelLabel_VerticalHeightLeft`).
pub const kAudioChannelLabel_VerticalHeightLeft: AudioChannelLabel = 13;
/// Vertical height center (`kAudioChannelLabel_VerticalHeightCenter`).
pub const kAudioChannelLabel_VerticalHeightCenter: AudioChannelLabel = 14;
/// Vertical height right (`kAudioChannelLabel_VerticalHeightRight`).
pub const kAudioChannelLabel_VerticalHeightRight: AudioChannelLabel = 15;
/// Rear surround left (`kAudioChannelLabel_RearSurroundLeft`).
pub const kAudioChannelLabel_RearSurroundLeft: AudioChannelLabel = 33;
/// Rear surround right (`kAudioChannelLabel_RearSurroundRight`).
pub const kAudioChannelLabel_RearSurroundRight: AudioChannelLabel = 34;

/// CoreAudio channel layout tag indicating explicit `mChannelDescriptions`.
pub const kAudioChannelLayoutTag_UseChannelDescriptions: AudioChannelLayoutTag = 0;
/// CoreAudio channel layout tag indicating `mChannelBitmap`.
pub const kAudioChannelLayoutTag_UseChannelBitmap: AudioChannelLayoutTag = 1 << 16;
/// CoreAudio Mono layout tag (`(100 << 16) | 1`).
pub const kAudioChannelLayoutTag_Mono: AudioChannelLayoutTag = (100 << 16) | 1;
/// CoreAudio Stereo layout tag (`(101 << 16) | 2`).
pub const kAudioChannelLayoutTag_Stereo: AudioChannelLayoutTag = (101 << 16) | 2;
/// CoreAudio Stereo Headphones layout tag (`(102 << 16) | 2`).
pub const kAudioChannelLayoutTag_StereoHeadphones: AudioChannelLayoutTag = (102 << 16) | 2;

/// CoreAudio `kAudioChannelFlags_AllOff`.
pub const kAudioChannelFlags_AllOff: AudioChannelFlags = 0;

/// CoreAudio `AudioChannelDescription` entry.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AudioChannelDescription {
    /// Channel label (`mChannelLabel`).
    pub mChannelLabel: AudioChannelLabel,
    /// Coordinate interpretation flags (`mChannelFlags`).
    pub mChannelFlags: AudioChannelFlags,
    /// Speaker coordinates (`mCoordinates[3]`).
    pub mCoordinates: [f32; 3],
}

/// CoreAudio `AudioChannelLayout` representation (`typedef struct AudioChannelLayout AudioChannelLayout`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AudioChannelLayout {
    /// Layout tag (`mChannelLayoutTag`).
    pub mChannelLayoutTag: AudioChannelLayoutTag,
    /// Channel bitmap when using `kAudioChannelLayoutTag_UseChannelBitmap` (`mChannelBitmap`).
    pub mChannelBitmap: u32,
    /// Number of descriptions (`mNumberChannelDescriptions`).
    pub mNumberChannelDescriptions: u32,
    /// Channel description entries (`mChannelDescriptions`).
    pub mChannelDescriptions: Vec<AudioChannelDescription>,
}

impl AudioChannelLayout {
    /// Header size (`mChannelLayoutTag` + `mChannelBitmap` + `mNumberChannelDescriptions` = 12 bytes)
    /// plus one inline `AudioChannelDescription` (20 bytes) matching CoreAudio's `sizeof(AudioChannelLayout)`.
    pub const BASE_C_SIZE: usize = 3 * size_of::<u32>() + size_of::<AudioChannelDescription>();

    /// Computes the CoreAudio allocation byte size for `description_count` channel descriptions.
    pub fn c_size_for_descriptions(description_count: usize) -> Option<usize> {
        let extra = description_count.checked_mul(size_of::<AudioChannelDescription>())?;
        Self::BASE_C_SIZE.checked_add(extra)
    }

    /// Creates a tagged layout (such as Mono or Stereo) with zero explicit descriptions.
    pub fn from_tag(tag: AudioChannelLayoutTag) -> Self {
        Self {
            mChannelLayoutTag: tag,
            mChannelBitmap: 0,
            mNumberChannelDescriptions: 0,
            mChannelDescriptions: Vec::new(),
        }
    }
}

/// Current sink metadata stored on `audio_output_t::current_sink_info`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct AudioSinkInfo {
    /// True when the active output sink is headphones.
    pub headphones: bool,
}

/// Pure-Rust representation of `audio_output_t` state inspected by `channel_layout_MapFromVLC`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AudioOutputContext {
    /// Current sink metadata (`current_sink_info`).
    pub current_sink_info: AudioSinkInfo,
    /// Diagnostic `msg_Dbg` lines emitted during channel layout mapping.
    pub debug_logs: Vec<String>,
}

/// C-compatible alias for [`AudioOutputContext`].
pub type audio_output_t = AudioOutputContext;

/// Minimal `audio_sample_format_t` descriptor used by `channel_layout_MapFromVLC`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioSampleFormat {
    /// Codec or linear PCM FourCC (`i_format`).
    pub format: VlcFourcc,
    /// Sample rate in Hz (`i_rate`).
    pub rate: u32,
    /// Bitmask of physical speaker positions (`i_physical_channels`).
    pub physical_channels: VlcChannelMask,
    /// Explicit channel count when `physical_channels == 0` (`i_channels`).
    pub channels: u8,
}

/// C-compatible alias for [`AudioSampleFormat`].
pub type audio_sample_format_t = AudioSampleFormat;

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VlcFourcc::from_bytes(*b"fl32"),
            rate: 48_000,
            physical_channels: AOUT_CHANS_STEREO,
            channels: 2,
        }
    }
}

impl AudioSampleFormat {
    /// Creates an [`AudioSampleFormat`] from physical channel mask.
    pub const fn new(format: VlcFourcc, rate: u32, physical_channels: VlcChannelMask) -> Self {
        Self {
            format,
            rate,
            physical_channels,
            channels: physical_channels.count_ones() as u8,
        }
    }

    /// Mirrors `aout_FormatNbChannels(fmt)`.
    pub const fn nb_channels(&self) -> usize {
        if self.physical_channels != 0 {
            self.physical_channels.count_ones() as usize
        } else {
            self.channels as usize
        }
    }
}

/// Bijective VLC <-> CoreAudio channel mapping table matching `coreaudio_vlc_channels`.
const COREAUDIO_VLC_CHANNELS: [(VlcChannelMask, AudioChannelLabel); 17] = [
    (AOUT_CHAN_LEFT, kAudioChannelLabel_Left),
    (AOUT_CHAN_RIGHT, kAudioChannelLabel_Right),
    (AOUT_CHAN_CENTER, kAudioChannelLabel_Center),
    (AOUT_CHAN_LFE, kAudioChannelLabel_LFEScreen),
    (AOUT_CHAN_REARLEFT, kAudioChannelLabel_LeftSurround),
    (AOUT_CHAN_REARRIGHT, kAudioChannelLabel_RightSurround),
    (AOUT_CHAN_MIDDLELEFT, kAudioChannelLabel_RearSurroundLeft),
    (AOUT_CHAN_MIDDLERIGHT, kAudioChannelLabel_RearSurroundRight),
    (AOUT_CHAN_REARCENTER, kAudioChannelLabel_CenterSurround),
    (AOUT_CHAN_FRONT_LEFT_CENTER, kAudioChannelLabel_LeftCenter),
    (AOUT_CHAN_FRONT_RIGHT_CENTER, kAudioChannelLabel_RightCenter),
    (AOUT_CHAN_TOP_CENTER, kAudioChannelLabel_TopCenterSurround),
    (AOUT_CHAN_TOP_FRONT_CENTER, kAudioChannelLabel_VerticalHeightCenter),
    (AOUT_CHAN_TOP_FRONT_LEFT, kAudioChannelLabel_VerticalHeightLeft),
    (AOUT_CHAN_TOP_FRONT_RIGHT, kAudioChannelLabel_VerticalHeightRight),
    // Duplicate/legacy CoreAudio direct-surround labels
    (AOUT_CHAN_MIDDLELEFT, kAudioChannelLabel_LeftSurroundDirect),
    (AOUT_CHAN_MIDDLERIGHT, kAudioChannelLabel_RightSurroundDirect),
];

/// Swaps `AOUT_CHAN_MIDDLE*` and `AOUT_CHAN_REAR*` for 7.1 Rear Surround ordering.
pub const fn vlc_swap_rear_channel(chan: VlcChannelMask) -> VlcChannelMask {
    match chan {
        AOUT_CHAN_MIDDLELEFT => AOUT_CHAN_REARLEFT,
        AOUT_CHAN_MIDDLERIGHT => AOUT_CHAN_REARRIGHT,
        AOUT_CHAN_REARLEFT => AOUT_CHAN_MIDDLELEFT,
        AOUT_CHAN_REARRIGHT => AOUT_CHAN_MIDDLERIGHT,
        _ => chan,
    }
}

/// Maps a VLC physical channel bit to a CoreAudio `AudioChannelLabel`.
pub const fn vlc_chan_to_audio_channel_label(
    mut chan: VlcChannelMask,
    swap_rear_surround: bool,
) -> Option<AudioChannelLabel> {
    if swap_rear_surround {
        chan = vlc_swap_rear_channel(chan);
    }

    let mut i = 0;
    while i < COREAUDIO_VLC_CHANNELS.len() {
        if COREAUDIO_VLC_CHANNELS[i].0 == chan {
            return Some(COREAUDIO_VLC_CHANNELS[i].1);
        }
        i += 1;
    }
    None
}

/// Converts a CoreAudio `AudioChannelLabel` to a VLC `vlc_channel_mask`.
///
/// Mirrors `vlc_channel_mask AudioChannelLabelToVlcChan(AudioChannelLabel chan,
/// bool swap_rear_surround)` declared in `modules/audio_output/apple/channel_layout.h`.
pub const fn AudioChannelLabelToVlcChan(
    chan: AudioChannelLabel,
    swap_rear_surround: bool,
) -> VlcChannelMask {
    let mut i = 0;
    while i < COREAUDIO_VLC_CHANNELS.len() {
        if COREAUDIO_VLC_CHANNELS[i].1 == chan {
            let vlc = COREAUDIO_VLC_CHANNELS[i].0;
            return if swap_rear_surround {
                vlc_swap_rear_channel(vlc)
            } else {
                vlc
            };
        }
        i += 1;
    }
    0
}

/// Builds a CoreAudio [`AudioChannelLayout`] and reports its C byte size from `fmt`.
///
/// Safe pure-Rust counterpart to `channel_layout_MapFromVLC`.
pub fn channel_layout_map_from_vlc(
    p_aout: &mut AudioOutputContext,
    fmt: &AudioSampleFormat,
) -> VlcResult<(AudioChannelLayout, usize)> {
    let channels = fmt.nb_channels();
    if channels == 0 {
        return Err(VlcError::InvalidArg(
            "audio sample format has 0 channels".to_owned(),
        ));
    }

    // Stereo on visionOS/avsb does not work with UseChannelDescriptions, so use Mono/Stereo tags.
    if channels <= 2 {
        let tag = if channels == 1 {
            kAudioChannelLayoutTag_Mono
        } else if p_aout.current_sink_info.headphones {
            kAudioChannelLayoutTag_StereoHeadphones
        } else {
            kAudioChannelLayoutTag_Stereo
        };
        return Ok((AudioChannelLayout::from_tag(tag), AudioChannelLayout::BASE_C_SIZE));
    }

    if fmt.physical_channels == 0 {
        return Err(VlcError::InvalidArg(
            "multichannel layout requires non-zero physical_channels mask".to_owned(),
        ));
    }

    let size = AudioChannelLayout::c_size_for_descriptions(channels).ok_or(VlcError::NoMem)?;
    let swap_rear_surround = (fmt.physical_channels & AOUT_CHANS_7_0) == AOUT_CHANS_7_0;
    if swap_rear_surround {
        p_aout.debug_logs.push(
            "swapping Surround and RearSurround channels for 7.1 Rear Surround".to_owned(),
        );
    }

    let mut descriptions = Vec::with_capacity(channels);
    for &vlcchan in &PI_VLC_CHAN_ORDER_WG4 {
        if (vlcchan & fmt.physical_channels) == 0 {
            continue;
        }
        let label = vlc_chan_to_audio_channel_label(vlcchan, swap_rear_surround).ok_or_else(|| {
            VlcError::Unsupported(format!("unmapped VLC channel bit 0x{vlcchan:04x}"))
        })?;
        descriptions.push(AudioChannelDescription {
            mChannelLabel: label,
            mChannelFlags: kAudioChannelFlags_AllOff,
            mCoordinates: [0.0; 3],
        });
    }

    if descriptions.len() != channels {
        return Err(VlcError::InvalidArg(format!(
            "mapped {} descriptions for {channels} channels",
            descriptions.len()
        )));
    }

    p_aout
        .debug_logs
        .push("VLC keeping the same input layout".to_owned());

    let layout = AudioChannelLayout {
        mChannelLayoutTag: kAudioChannelLayoutTag_UseChannelDescriptions,
        mChannelBitmap: 0,
        mNumberChannelDescriptions: channels as u32,
        mChannelDescriptions: descriptions,
    };

    Ok((layout, size))
}

/// C-signature-compatible wrapper for `channel_layout_MapFromVLC`.
///
/// Populates `inlayoutp` and `inlayout_size` and returns `VLC_SUCCESS` (`0`) on success.
pub fn channel_layout_MapFromVLC(
    p_aout: &mut AudioOutputContext,
    fmt: &AudioSampleFormat,
    inlayoutp: &mut Option<AudioChannelLayout>,
    inlayout_size: &mut usize,
) -> i32 {
    match channel_layout_map_from_vlc(p_aout, fmt) {
        Ok((layout, size)) => {
            *inlayoutp = Some(layout);
            *inlayout_size = size;
            VLC_SUCCESS
        }
        Err(VlcError::NoMem) => VLC_ENOMEM,
        Err(_) => VLC_EGENERIC,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_to_vlc_chan_handles_standard_direct_and_swapped_rear() {
        assert_eq!(AudioChannelLabelToVlcChan(kAudioChannelLabel_Left, false), AOUT_CHAN_LEFT);
        assert_eq!(
            AudioChannelLabelToVlcChan(kAudioChannelLabel_LeftSurround, false),
            AOUT_CHAN_REARLEFT
        );
        assert_eq!(
            AudioChannelLabelToVlcChan(kAudioChannelLabel_LeftSurround, true),
            AOUT_CHAN_MIDDLELEFT
        );
        assert_eq!(
            AudioChannelLabelToVlcChan(kAudioChannelLabel_RearSurroundRight, true),
            AOUT_CHAN_REARRIGHT
        );
        assert_eq!(
            AudioChannelLabelToVlcChan(kAudioChannelLabel_LeftSurroundDirect, false),
            AOUT_CHAN_MIDDLELEFT
        );
        assert_eq!(AudioChannelLabelToVlcChan(kAudioChannelLabel_Unknown, false), 0);
    }

    #[test]
    fn mono_and_stereo_tags_respect_headphones_flag() {
        let mut aout = AudioOutputContext::default();
        let mono = AudioSampleFormat::new(VlcFourcc::from_bytes(*b"fl32"), 48_000, AOUT_CHANS_MONO);
        let mut layout = None;
        let mut size = 0;
        assert_eq!(
            channel_layout_MapFromVLC(&mut aout, &mono, &mut layout, &mut size),
            VLC_SUCCESS
        );
        assert_eq!(layout.as_ref().unwrap().mChannelLayoutTag, kAudioChannelLayoutTag_Mono);
        assert_eq!(size, AudioChannelLayout::BASE_C_SIZE);

        let stereo =
            AudioSampleFormat::new(VlcFourcc::from_bytes(*b"fl32"), 48_000, AOUT_CHANS_STEREO);
        aout.current_sink_info.headphones = false;
        assert_eq!(
            channel_layout_MapFromVLC(&mut aout, &stereo, &mut layout, &mut size),
            VLC_SUCCESS
        );
        assert_eq!(
            layout.as_ref().unwrap().mChannelLayoutTag,
            kAudioChannelLayoutTag_Stereo
        );

        aout.current_sink_info.headphones = true;
        assert_eq!(
            channel_layout_MapFromVLC(&mut aout, &stereo, &mut layout, &mut size),
            VLC_SUCCESS
        );
        assert_eq!(
            layout.as_ref().unwrap().mChannelLayoutTag,
            kAudioChannelLayoutTag_StereoHeadphones
        );
    }

    #[test]
    fn surround_5_1_and_7_1_rear_swap_ordering() {
        let mut aout = AudioOutputContext::default();
        let fmt_51 =
            AudioSampleFormat::new(VlcFourcc::from_bytes(*b"fl32"), 48_000, AOUT_CHANS_5_1);
        let (layout_51, size_51) = channel_layout_map_from_vlc(&mut aout, &fmt_51).unwrap();
        assert_eq!(
            layout_51.mChannelLayoutTag,
            kAudioChannelLayoutTag_UseChannelDescriptions
        );
        assert_eq!(layout_51.mNumberChannelDescriptions, 6);
        assert_eq!(
            size_51,
            AudioChannelLayout::c_size_for_descriptions(6).unwrap()
        );
        let labels_51: Vec<AudioChannelLabel> = layout_51
            .mChannelDescriptions
            .iter()
            .map(|d| d.mChannelLabel)
            .collect();
        assert_eq!(
            labels_51,
            vec![
                kAudioChannelLabel_Left,
                kAudioChannelLabel_Right,
                kAudioChannelLabel_LeftSurround,
                kAudioChannelLabel_RightSurround,
                kAudioChannelLabel_Center,
                kAudioChannelLabel_LFEScreen,
            ]
        );

        let mut aout_71 = AudioOutputContext::default();
        let fmt_71 =
            AudioSampleFormat::new(VlcFourcc::from_bytes(*b"fl32"), 48_000, AOUT_CHANS_7_1);
        let (layout_71, _) = channel_layout_map_from_vlc(&mut aout_71, &fmt_71).unwrap();
        let labels_71: Vec<AudioChannelLabel> = layout_71
            .mChannelDescriptions
            .iter()
            .map(|d| d.mChannelLabel)
            .collect();
        assert_eq!(
            labels_71,
            vec![
                kAudioChannelLabel_Left,
                kAudioChannelLabel_Right,
                kAudioChannelLabel_LeftSurround,
                kAudioChannelLabel_RightSurround,
                kAudioChannelLabel_RearSurroundLeft,
                kAudioChannelLabel_RearSurroundRight,
                kAudioChannelLabel_Center,
                kAudioChannelLabel_LFEScreen,
            ]
        );
        assert!(aout_71
            .debug_logs
            .iter()
            .any(|msg| msg.contains("swapping Surround and RearSurround")));
    }

    #[test]
    fn rejects_empty_or_unmapped_multichannel_layout() {
        let mut aout = AudioOutputContext::default();
        let empty = AudioSampleFormat::new(VlcFourcc::from_bytes(*b"fl32"), 48_000, 0);
        assert!(matches!(
            channel_layout_map_from_vlc(&mut aout, &empty),
            Err(VlcError::InvalidArg(_))
        ));

        let unmapped = AudioSampleFormat {
            format: VlcFourcc::from_bytes(*b"fl32"),
            rate: 48_000,
            physical_channels: 0,
            channels: 6,
        };
        let mut layout = None;
        let mut size = 0;
        assert_eq!(
            channel_layout_MapFromVLC(&mut aout, &unmapped, &mut layout, &mut size),
            VLC_EGENERIC
        );
        assert!(layout.is_none());
    }
}
