//! Pure-Rust port of `videolan/vlc` `modules/mux/wav.c` (WAV muxer module).
//!
//! Upstream source: `modules/mux/wav.c`
//! Original authors: Gildas Bazin <gbazin@videolan.org>
//! Upstream copyright: Copyright (C) 2004, 2006 VLC authors and VideoLAN
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!          compatible with GPL-2.0-or-later under VideoLAN distribution terms.

use std::collections::VecDeque;

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin()` in `modules/mux/wav.c`.
pub const MODULE_DESCRIPTION: &str = "WAV muxer";
pub const MODULE_CAPABILITY: &str = "sout mux";
pub const MODULE_SCORE: i32 = 5;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_SOUT_MUX";
pub const MODULE_SHORTCUT: &str = "wav";
pub const WAV_MIME_TYPE: &str = "audio/wav";

/// Maximum number of mapped audio channels (`AOUT_CHAN_MAX` in `vlc_es.h`).
pub const AOUT_CHAN_MAX: usize = 15;

// VLC physical audio channel bitmasks (`vlc_es.h`).
pub const AOUT_CHAN_FRONT_CENTER: u32 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u32 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u32 = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u32 = 1 << 3;
pub const AOUT_CHAN_REARCENTER: u32 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u32 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u32 = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u32 = 1 << 7;
pub const AOUT_CHAN_SIDE_LEFT: u32 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u32 = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: u32 = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u32 = 1 << 11;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u32 = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u32 = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u32 = 1 << 14;

pub const AOUT_CHAN_LEFT: u32 = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: u32 = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: u32 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: u32 = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: u32 = AOUT_CHAN_FRONT_LFE_LEFT;

// Microsoft WAVE speaker bitmasks (`vlc_codecs.h`).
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

/// Mapping table between Windows `dwChannelMask` and VLC channel bitmasks (`windows_audio_commons.h`).
pub const WFX_REMAPPING: &[(u32, u32)] = &[
    (WAVE_SPEAKER_FRONT_LEFT, AOUT_CHAN_LEFT),
    (WAVE_SPEAKER_FRONT_RIGHT, AOUT_CHAN_RIGHT),
    (WAVE_SPEAKER_FRONT_CENTER, AOUT_CHAN_CENTER),
    (WAVE_SPEAKER_LOW_FREQUENCY, AOUT_CHAN_LFE),
    (WAVE_SPEAKER_BACK_LEFT, AOUT_CHAN_REARLEFT),
    (WAVE_SPEAKER_BACK_RIGHT, AOUT_CHAN_REARRIGHT),
    (WAVE_SPEAKER_FRONT_LEFT_OF_CENTER, AOUT_CHAN_FRONT_LEFT_CENTER),
    (WAVE_SPEAKER_FRONT_RIGHT_OF_CENTER, AOUT_CHAN_FRONT_RIGHT_CENTER),
    (WAVE_SPEAKER_BACK_CENTER, AOUT_CHAN_REARCENTER),
    (WAVE_SPEAKER_SIDE_LEFT, AOUT_CHAN_MIDDLELEFT),
    (WAVE_SPEAKER_SIDE_RIGHT, AOUT_CHAN_MIDDLERIGHT),
    (WAVE_SPEAKER_TOP_CENTER, AOUT_CHAN_TOP_CENTER),
    (WAVE_SPEAKER_TOP_FRONT_LEFT, AOUT_CHAN_TOP_FRONT_LEFT),
    (WAVE_SPEAKER_TOP_FRONT_CENTER, AOUT_CHAN_TOP_FRONT_CENTER),
    (WAVE_SPEAKER_TOP_FRONT_RIGHT, AOUT_CHAN_TOP_FRONT_RIGHT),
];

/// VLC internal WG4 audio channel order (`pi_vlc_chan_order_wg4` in `vlc_aout.h`).
pub const PI_VLC_CHAN_ORDER_WG4: [u32; AOUT_CHAN_MAX] = [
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

/// Channel order in `WAVEFORMATEXTENSIBLE` (`vlc_wave_channel_order` in `vlc_aout.h`).
pub const VLC_WAVE_CHANNEL_ORDER: [u32; AOUT_CHAN_MAX] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_FRONT_LEFT_CENTER,
    AOUT_CHAN_FRONT_RIGHT_CENTER,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_TOP_CENTER,
    AOUT_CHAN_TOP_FRONT_LEFT,
    AOUT_CHAN_TOP_FRONT_CENTER,
    AOUT_CHAN_TOP_FRONT_RIGHT,
];

// WAVE format `wFormatTag` IDs (`vlc_codecs.h`).
pub const WAVE_FORMAT_UNKNOWN: u16 = 0x0000;
pub const WAVE_FORMAT_PCM: u16 = 0x0001;
pub const WAVE_FORMAT_ADPCM: u16 = 0x0002;
pub const WAVE_FORMAT_IEEE_FLOAT: u16 = 0x0003;
pub const WAVE_FORMAT_ALAW: u16 = 0x0006;
pub const WAVE_FORMAT_MULAW: u16 = 0x0007;
pub const WAVE_FORMAT_DTS: u16 = 0x0008;
pub const WAVE_FORMAT_WMAS: u16 = 0x000a;
pub const WAVE_FORMAT_IMA_ADPCM: u16 = 0x0011;
pub const WAVE_FORMAT_YAMAHA_ADPCM: u16 = 0x0020;
pub const WAVE_FORMAT_TRUESPEECH: u16 = 0x0022;
pub const WAVE_FORMAT_GSM610: u16 = 0x0031;
pub const WAVE_FORMAT_MSNAUDIO: u16 = 0x0032;
pub const WAVE_FORMAT_AMR_NB_2: u16 = 0x0038;
pub const WAVE_FORMAT_MSG723: u16 = 0x0042;
pub const WAVE_FORMAT_SHARP_G726: u16 = 0x0045;
pub const WAVE_FORMAT_MPEG: u16 = 0x0050;
pub const WAVE_FORMAT_MPEGLAYER3: u16 = 0x0055;
pub const WAVE_FORMAT_AMR_NARROWBAND: u16 = 0x0057;
pub const WAVE_FORMAT_AMR_WIDEBAND: u16 = 0x0058;
pub const WAVE_FORMAT_G726_ADPCM: u16 = 0x0064;
pub const WAVE_FORMAT_DK4: u16 = 0x0061;
pub const WAVE_FORMAT_DK3: u16 = 0x0062;
pub const WAVE_FORMAT_VOXWARE_RT29: u16 = 0x0075;
pub const WAVE_FORMAT_VIVOG723: u16 = 0x0111;
pub const WAVE_FORMAT_AAC: u16 = 0x00FF;
pub const WAVE_FORMAT_SIPRO: u16 = 0x0130;
pub const WAVE_FORMAT_WMA1: u16 = 0x0160;
pub const WAVE_FORMAT_WMA2: u16 = 0x0161;
pub const WAVE_FORMAT_WMAP: u16 = 0x0162;
pub const WAVE_FORMAT_WMAL: u16 = 0x0163;
pub const WAVE_FORMAT_CREATIVE_ADPCM: u16 = 0x0200;
pub const WAVE_FORMAT_ULEAD_DV_AUDIO_NTSC: u16 = 0x0215;
pub const WAVE_FORMAT_ULEAD_DV_AUDIO_PAL: u16 = 0x0216;
pub const WAVE_FORMAT_ATRAC3: u16 = 0x0270;
pub const WAVE_FORMAT_SONY_ATRAC3: u16 = 0x0272;
pub const WAVE_FORMAT_IMC: u16 = 0x0401;
pub const WAVE_FORMAT_INDEO_AUDIO: u16 = 0x0402;
pub const WAVE_FORMAT_ON2_AVC: u16 = 0x0500;
pub const WAVE_FORMAT_ON2_AVC_2: u16 = 0x0501;
pub const WAVE_FORMAT_QNAP_ADTS: u16 = 0x0AAC;
pub const WAVE_FORMAT_AAC_ADTS: u16 = 0x1600;
pub const WAVE_FORMAT_AAC_2: u16 = 0x1601;
pub const WAVE_FORMAT_AAC_LATM: u16 = 0x1602;
pub const WAVE_FORMAT_HEAAC: u16 = 0x1610;
pub const WAVE_FORMAT_A52: u16 = 0x2000;
pub const WAVE_FORMAT_DTSINC_DTS: u16 = 0x2001;
pub const WAVE_FORMAT_DIVIO_AAC: u16 = 0x4143;
pub const WAVE_FORMAT_VORBIS: u16 = 0x566f;
pub const WAVE_FORMAT_VORB_1: u16 = 0x674f;
pub const WAVE_FORMAT_VORB_2: u16 = 0x6750;
pub const WAVE_FORMAT_VORB_3: u16 = 0x6751;
pub const WAVE_FORMAT_VORB_1PLUS: u16 = 0x676f;
pub const WAVE_FORMAT_VORB_2PLUS: u16 = 0x6770;
pub const WAVE_FORMAT_VORB_3PLUS: u16 = 0x6771;
pub const WAVE_FORMAT_ALAC: u16 = 0x6c61;
pub const WAVE_FORMAT_OPUS: u16 = 0x704f;
pub const WAVE_FORMAT_AVCODEC_AAC: u16 = 0x706D;
pub const WAVE_FORMAT_AMR_NB: u16 = 0x7361;
pub const WAVE_FORMAT_AMR_WB: u16 = 0x7362;
pub const WAVE_FORMAT_GSM_AMR_FIXED: u16 = 0x7A21;
pub const WAVE_FORMAT_GSM_AMR: u16 = 0x7A22;
pub const WAVE_FORMAT_G723_1: u16 = 0xa100;
pub const WAVE_FORMAT_AAC_MS: u16 = 0xa106;
pub const WAVE_FORMAT_SPEEX: u16 = 0xa109;
pub const WAVE_FORMAT_FLAC: u16 = 0xf1ac;
pub const WAVE_FORMAT_EXTENSIBLE: u16 = 0xFFFE;

/// `wave_format_tag_to_fourcc` mapping table (`vlc_codecs.h`).
pub const WAVE_FORMAT_TAG_TO_FOURCC: &[(u16, VlcFourcc)] = &[
    (WAVE_FORMAT_PCM, VlcFourcc::from_bytes(*b"araw")),
    (WAVE_FORMAT_PCM, VlcFourcc::from_bytes(*b"s8  ")),
    (WAVE_FORMAT_PCM, VlcFourcc::from_bytes(*b"s16l")),
    (WAVE_FORMAT_PCM, VlcFourcc::from_bytes(*b"s24l")),
    (WAVE_FORMAT_PCM, VlcFourcc::from_bytes(*b"s32l")),
    (WAVE_FORMAT_ADPCM, VlcFourcc::from_bytes([b'm', b's', 0x00, 0x02])),
    (WAVE_FORMAT_IEEE_FLOAT, VlcFourcc::from_bytes(*b"aflt")),
    (WAVE_FORMAT_IEEE_FLOAT, VlcFourcc::from_bytes(*b"f32l")),
    (WAVE_FORMAT_IEEE_FLOAT, VlcFourcc::from_bytes(*b"f64l")),
    (WAVE_FORMAT_ALAW, VlcFourcc::from_bytes(*b"alaw")),
    (WAVE_FORMAT_MULAW, VlcFourcc::from_bytes(*b"mlaw")),
    (WAVE_FORMAT_IMA_ADPCM, VlcFourcc::from_bytes([b'm', b's', 0x00, 0x11])),
    (WAVE_FORMAT_CREATIVE_ADPCM, VlcFourcc::from_bytes([b'm', b's', 0x00, 0xC0])),
    (WAVE_FORMAT_YAMAHA_ADPCM, VlcFourcc::from_bytes([b'm', b's', 0x00, 0x20])),
    (WAVE_FORMAT_TRUESPEECH, VlcFourcc::from_bytes([0x22, 0x00, 0x00, 0x00])),
    (WAVE_FORMAT_GSM610, VlcFourcc::from_bytes(*b"agsm")),
    (WAVE_FORMAT_MSNAUDIO, VlcFourcc::from_bytes(*b"agsm")),
    (WAVE_FORMAT_SHARP_G726, VlcFourcc::from_bytes(*b"g726")),
    (WAVE_FORMAT_G726_ADPCM, VlcFourcc::from_bytes(*b"g726")),
    (WAVE_FORMAT_G723_1, VlcFourcc::from_bytes(*b"g721")),
    (WAVE_FORMAT_MSG723, VlcFourcc::from_bytes(*b"g721")),
    (WAVE_FORMAT_VIVOG723, VlcFourcc::from_bytes(*b"g721")),
    (WAVE_FORMAT_MPEGLAYER3, VlcFourcc::from_bytes(*b"mp3 ")),
    (WAVE_FORMAT_MPEG, VlcFourcc::from_bytes(*b"mpga")),
    (WAVE_FORMAT_AMR_NARROWBAND, VlcFourcc::from_bytes(*b"samr")),
    (WAVE_FORMAT_AMR_NB, VlcFourcc::from_bytes(*b"samr")),
    (WAVE_FORMAT_AMR_NB_2, VlcFourcc::from_bytes(*b"samr")),
    (WAVE_FORMAT_AMR_WIDEBAND, VlcFourcc::from_bytes(*b"sawb")),
    (WAVE_FORMAT_AMR_WB, VlcFourcc::from_bytes(*b"sawb")),
    (WAVE_FORMAT_SIPRO, VlcFourcc::from_bytes(*b"sipr")),
    (WAVE_FORMAT_A52, VlcFourcc::from_bytes(*b"a52 ")),
    (WAVE_FORMAT_WMA1, VlcFourcc::from_bytes(*b"WMA1")),
    (WAVE_FORMAT_WMA2, VlcFourcc::from_bytes(*b"WMA2")),
    (WAVE_FORMAT_WMAP, VlcFourcc::from_bytes(*b"WMAP")),
    (WAVE_FORMAT_WMAL, VlcFourcc::from_bytes(*b"WMAL")),
    (WAVE_FORMAT_WMAS, VlcFourcc::from_bytes(*b"WMAS")),
    (WAVE_FORMAT_ATRAC3, VlcFourcc::from_bytes(*b"atrc")),
    (WAVE_FORMAT_SONY_ATRAC3, VlcFourcc::from_bytes(*b"atrc")),
    (WAVE_FORMAT_DK3, VlcFourcc::from_bytes([b'm', b's', 0x00, 0x62])),
    (WAVE_FORMAT_DK4, VlcFourcc::from_bytes([b'm', b's', 0x00, 0x61])),
    (WAVE_FORMAT_DTSINC_DTS, VlcFourcc::from_bytes(*b"dts ")),
    (WAVE_FORMAT_DTS, VlcFourcc::from_bytes(*b"dts ")),
    (WAVE_FORMAT_DIVIO_AAC, VlcFourcc::from_bytes(*b"mp4a")),
    (WAVE_FORMAT_AAC, VlcFourcc::from_bytes(*b"mp4a")),
    (WAVE_FORMAT_QNAP_ADTS, VlcFourcc::from_bytes(*b"mp4a")),
    (WAVE_FORMAT_AAC_ADTS, VlcFourcc::from_bytes(*b"mp4a")),
    (WAVE_FORMAT_AAC_2, VlcFourcc::from_bytes(*b"mp4a")),
    (WAVE_FORMAT_AAC_MS, VlcFourcc::from_bytes(*b"mp4a")),
    (WAVE_FORMAT_AAC_LATM, VlcFourcc::from_bytes(*b"mp4a")),
    (WAVE_FORMAT_HEAAC, VlcFourcc::from_bytes(*b"mp4a")),
    (WAVE_FORMAT_ALAC, VlcFourcc::from_bytes(*b"alac")),
    (WAVE_FORMAT_OPUS, VlcFourcc::from_bytes(*b"Opus")),
    (WAVE_FORMAT_AVCODEC_AAC, VlcFourcc::from_bytes(*b"mp4a")),
    (WAVE_FORMAT_VORBIS, VlcFourcc::from_bytes(*b"vorb")),
    (WAVE_FORMAT_VORB_1, VlcFourcc::from_bytes(*b"vor1")),
    (WAVE_FORMAT_VORB_1PLUS, VlcFourcc::from_bytes(*b"vo1+")),
    (WAVE_FORMAT_VORB_2, VlcFourcc::from_bytes(*b"vor2")),
    (WAVE_FORMAT_VORB_2PLUS, VlcFourcc::from_bytes(*b"vo2+")),
    (WAVE_FORMAT_VORB_3, VlcFourcc::from_bytes(*b"vor3")),
    (WAVE_FORMAT_VORB_3PLUS, VlcFourcc::from_bytes(*b"vo3+")),
    (WAVE_FORMAT_SPEEX, VlcFourcc::from_bytes(*b"spx ")),
    (WAVE_FORMAT_FLAC, VlcFourcc::from_bytes(*b"flac")),
    (WAVE_FORMAT_GSM_AMR_FIXED, VlcFourcc::from_bytes(*b"samr")),
    (WAVE_FORMAT_GSM_AMR, VlcFourcc::from_bytes(*b"samr")),
    (WAVE_FORMAT_ULEAD_DV_AUDIO_NTSC, VlcFourcc::from_bytes([b'm', b's', 0x02, 0x15])),
    (WAVE_FORMAT_ULEAD_DV_AUDIO_PAL, VlcFourcc::from_bytes([b'm', b's', 0x02, 0x16])),
    (WAVE_FORMAT_IMC, VlcFourcc::from_bytes([0x01, 0x04, 0x00, 0x00])),
    (WAVE_FORMAT_INDEO_AUDIO, VlcFourcc::from_bytes([b'm', b's', 0x04, 0x02])),
    (WAVE_FORMAT_VOXWARE_RT29, VlcFourcc::from_bytes([b'm', b's', 0x00, 0x75])),
    (WAVE_FORMAT_ON2_AVC, VlcFourcc::from_bytes([b'm', b's', 0x05, 0x00])),
    (WAVE_FORMAT_ON2_AVC_2, VlcFourcc::from_bytes([b'm', b's', 0x05, 0x00])),
];

/// Base GUID for `WAVEFORMATEXTENSIBLE` SubFormat (`VLC_WAVEFORMATEX_GUIDBASE`).
pub const SUBFORMAT_GUID_BASE: Guid = Guid {
    data1: 0,
    data2: 0,
    data3: 0x10,
    data4: [0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71],
};

/// Converts a VLC physical channel mask to a Windows `dwChannelMask` (`VLCToWindowsSpeakers`).
pub fn vlc_to_windows_speakers(mask: u32) -> u32 {
    let mut dw_channel_mask = 0u32;
    for &(wav_channel, vlc_channel) in WFX_REMAPPING {
        if (mask & vlc_channel) != 0 {
            dw_channel_mask |= wav_channel;
        }
    }
    dw_channel_mask
}

/// Maps a VLC codec fourcc to a WAVE `wFormatTag` (`fourcc_to_wf_tag`).
pub fn fourcc_to_wf_tag(fcc: VlcFourcc) -> u16 {
    for &(tag, entry_fcc) in WAVE_FORMAT_TAG_TO_FOURCC {
        if entry_fcc == fcc {
            return tag;
        }
    }
    WAVE_FORMAT_UNKNOWN
}

/// Computes the channel permutation table to reorder from `chans_in` to `chans_out`.
///
/// Mirrors `aout_CheckChannelReorder` in `src/audio_output/common.c`.
/// Returns `0` if no reordering is needed or an input channel is absent in `chans_out`.
pub fn aout_check_channel_reorder(
    chans_in: Option<&[u32]>,
    chans_out: Option<&[u32]>,
    mask_in_out: u32,
    table: &mut [u8; AOUT_CHAN_MAX],
) -> u8 {
    let chans_in = chans_in.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let chans_out = chans_out.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);

    let mut channels = 0usize;
    for &chan in chans_in {
        if chan == 0 {
            break;
        }
        if (mask_in_out & chan) == 0 {
            continue;
        }

        let mut index_out = 0u8;
        let mut found = false;
        for &out_chan in chans_out {
            if out_chan == 0 {
                break;
            }
            if chan == out_chan {
                found = true;
                break;
            }
            if (mask_in_out & out_chan) != 0 {
                index_out = index_out.saturating_add(1);
            }
        }
        if !found {
            return 0;
        }
        if channels >= AOUT_CHAN_MAX {
            return 0;
        }
        table[channels] = index_out;
        channels += 1;
    }

    for (i, &mapped) in table.iter().take(channels).enumerate() {
        if mapped as usize != i {
            return channels as u8;
        }
    }
    0
}

/// Returns bits per sample for linear audio fourccs (`aout_BitsPerSample`).
pub fn aout_bits_per_sample(fourcc: VlcFourcc) -> usize {
    match fourcc.to_bytes() {
        [b'u', b'8', b' ', b' ']
        | [b's', b'8', b' ', b' ']
        | [b'a', b'l', b'a', b'w']
        | [b'm', b'l', b'a', b'w'] => 8,
        [b'u', b'1', b'6', b'l']
        | [b's', b'1', b'6', b'l']
        | [b'u', b'1', b'6', b'b']
        | [b's', b'1', b'6', b'b'] => 16,
        [b'u', b'2', b'4', b'l']
        | [b's', b'2', b'4', b'l']
        | [b'u', b'2', b'4', b'b']
        | [b's', b'2', b'4', b'b'] => 24,
        [b's', b'2', b'4', b'4']
        | [b'S', b'2', b'4', b'4']
        | [b'u', b'3', b'2', b'l']
        | [b'u', b'3', b'2', b'b']
        | [b's', b'3', b'2', b'l']
        | [b's', b'3', b'2', b'b']
        | [b'f', b'3', b'2', b'l']
        | [b'f', b'3', b'2', b'b'] => 32,
        [b'f', b'6', b'4', b'l'] | [b'f', b'6', b'4', b'b'] => 64,
        _ => 0,
    }
}

/// Reorders interleaved linear audio samples in place (`aout_ChannelReorder`).
pub fn aout_channel_reorder(
    buf: &mut [u8],
    channels: u8,
    chans_table: &[u8; AOUT_CHAN_MAX],
    fourcc: VlcFourcc,
) {
    if buf.is_empty() || channels == 0 {
        return;
    }

    let sample_size = aout_bits_per_sample(fourcc) / 8;
    if sample_size == 0 || sample_size > 8 {
        return;
    }

    let ch = channels as usize;
    if ch > AOUT_CHAN_MAX {
        return;
    }

    let frame_size = sample_size * ch;
    let frames = buf.len() / frame_size;
    let mut tmp = [0u8; AOUT_CHAN_MAX * 8];

    for frame_idx in 0..frames {
        let frame_offset = frame_idx * frame_size;
        let frame = &mut buf[frame_offset..frame_offset + frame_size];
        for j in 0..ch {
            let dst_chan = chans_table[j] as usize;
            if dst_chan >= ch {
                return;
            }
            let src_start = j * sample_size;
            let dst_start = dst_chan * sample_size;
            tmp[dst_start..dst_start + sample_size]
                .copy_from_slice(&frame[src_start..src_start + sample_size]);
        }
        frame.copy_from_slice(&tmp[..frame_size]);
    }
}

/// Windows `GUID` structure.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    /// Serializes the GUID into its 16-byte little-endian binary representation.
    pub fn to_le_bytes(self) -> [u8; 16] {
        let mut out = [0u8; 16];
        out[0..4].copy_from_slice(&self.data1.to_le_bytes());
        out[4..6].copy_from_slice(&self.data2.to_le_bytes());
        out[6..8].copy_from_slice(&self.data3.to_le_bytes());
        out[8..16].copy_from_slice(&self.data4);
        out
    }
}

/// Packed `WAVEFORMATEX` header (18 bytes).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WaveFormatEx {
    pub w_format_tag: u16,
    pub n_channels: u16,
    pub n_samples_per_sec: u32,
    pub n_avg_bytes_per_sec: u32,
    pub n_block_align: u16,
    pub w_bits_per_sample: u16,
    pub cb_size: u16,
}

impl WaveFormatEx {
    pub const SIZE: usize = 18;
    pub const PCM_SIZE: usize = 16;

    /// Serializes the 18-byte `WAVEFORMATEX` structure in little-endian order.
    pub fn to_le_bytes(self) -> [u8; Self::SIZE] {
        let mut out = [0u8; Self::SIZE];
        out[0..2].copy_from_slice(&self.w_format_tag.to_le_bytes());
        out[2..4].copy_from_slice(&self.n_channels.to_le_bytes());
        out[4..8].copy_from_slice(&self.n_samples_per_sec.to_le_bytes());
        out[8..12].copy_from_slice(&self.n_avg_bytes_per_sec.to_le_bytes());
        out[12..14].copy_from_slice(&self.n_block_align.to_le_bytes());
        out[14..16].copy_from_slice(&self.w_bits_per_sample.to_le_bytes());
        out[16..18].copy_from_slice(&self.cb_size.to_le_bytes());
        out
    }
}

/// Packed `WAVEFORMATEXTENSIBLE` header (40 bytes).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct WaveFormatExtensible {
    pub format: WaveFormatEx,
    pub valid_bits_per_sample: u16,
    pub dw_channel_mask: u32,
    pub sub_format: Guid,
}

impl WaveFormatExtensible {
    pub const SIZE: usize = 40;

    /// Serializes the 40-byte `WAVEFORMATEXTENSIBLE` structure in little-endian order.
    pub fn to_le_bytes(self) -> [u8; Self::SIZE] {
        let mut out = [0u8; Self::SIZE];
        out[0..18].copy_from_slice(&self.format.to_le_bytes());
        out[18..20].copy_from_slice(&self.valid_bits_per_sample.to_le_bytes());
        out[20..24].copy_from_slice(&self.dw_channel_mask.to_le_bytes());
        out[24..40].copy_from_slice(&self.sub_format.to_le_bytes());
        out
    }
}

/// Audio elementary stream properties (`audio_format_t` subset used by `wav.c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioEsFormat {
    pub rate: u32,
    pub physical_channels: u32,
    pub bits_per_sample: u32,
    pub channels: u8,
}

/// Elementary stream format (`es_format_t` subset used by `wav.c`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub audio: AudioEsFormat,
}

/// Stream output muxer input (`sout_input_t`).
#[derive(Debug, Clone, Default)]
pub struct MuxInput {
    pub fmt: EsFormat,
    pub fifo: VecDeque<VlcFrame>,
}

impl MuxInput {
    pub fn new(fmt: EsFormat) -> Self {
        Self {
            fmt,
            fifo: VecDeque::new(),
        }
    }

    pub fn push(&mut self, frame: VlcFrame) {
        self.fifo.push_back(frame);
    }

    pub fn dequeue_all(&mut self) -> Vec<VlcFrame> {
        self.fifo.drain(..).collect()
    }
}

/// Muxer control queries (`sout_mux_query_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MuxQuery {
    CanAddStreamWhileMuxing,
    GetMime,
    Other(i32),
}

/// Muxer control query response values.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum MuxControlValue {
    Bool(bool),
    Mime(String),
}

/// Abstract stream output byte sink (`sout_access_out_t`).
pub trait AccessOut {
    fn write(&mut self, frame: VlcFrame) -> VlcResult<usize>;
    fn seek(&mut self, offset: u64) -> VlcResult<()>;
}

/// In-memory seekable `AccessOut` implementation for WAV muxing.
#[derive(Debug, Clone, Default)]
pub struct MemoryAccessOut {
    pub buffer: Vec<u8>,
    pub pos: usize,
    pub seekable: bool,
}

impl MemoryAccessOut {
    pub fn new(seekable: bool) -> Self {
        Self {
            buffer: Vec::new(),
            pos: 0,
            seekable,
        }
    }
}

impl AccessOut for MemoryAccessOut {
    fn write(&mut self, frame: VlcFrame) -> VlcResult<usize> {
        let len = frame.data.len();
        let end = self.pos.saturating_add(len);
        if end > self.buffer.len() {
            self.buffer.resize(end, 0);
        }
        self.buffer[self.pos..end].copy_from_slice(&frame.data);
        self.pos = end;
        Ok(len)
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("access output is not seekable".into()));
        }
        let pos = usize::try_from(offset)
            .map_err(|_| VlcError::InvalidArg("seek offset overflow".into()))?;
        self.pos = pos;
        Ok(())
    }
}

/// State of the VLC WAV muxer (`sout_mux_sys_t` in `modules/mux/wav.c`).
#[derive(Debug, Clone)]
pub struct WavMuxer {
    used: bool,
    header: bool,
    ext: bool,

    data_bytes: u32,

    /// RIFF/WAVE/fmt header words (`waveheader[5]`).
    waveheader: [u32; 5],
    /// Format chunk payload (`WAVEFORMATEXTENSIBLE`).
    waveformat: WaveFormatExtensible,
    /// Data chunk header words (`waveheader2[2]`).
    waveheader2: [u32; 2],

    channel_mask: u32,
    chans_to_reorder: u8,
    chan_table: [u8; AOUT_CHAN_MAX],
}

impl Default for WavMuxer {
    fn default() -> Self {
        Self::open()
    }
}

impl WavMuxer {
    /// Opens and initializes a WAV muxer instance (`Open` in `modules/mux/wav.c`).
    pub fn open() -> Self {
        Self {
            used: false,
            header: true,
            ext: false,
            data_bytes: 0,
            waveheader: [0; 5],
            waveformat: WaveFormatExtensible::default(),
            waveheader2: [0; 2],
            channel_mask: 0,
            chans_to_reorder: 0,
            chan_table: [0; AOUT_CHAN_MAX],
        }
    }

    /// Closes the WAV muxer instance (`Close` in `modules/mux/wav.c`).
    pub fn close(self) {
        drop(self);
    }

    /// Handles muxer capability/property queries (`Control` in `modules/mux/wav.c`).
    pub fn control(&self, query: MuxQuery) -> VlcResult<MuxControlValue> {
        match query {
            MuxQuery::CanAddStreamWhileMuxing => Ok(MuxControlValue::Bool(false)),
            MuxQuery::GetMime => Ok(MuxControlValue::Mime(WAV_MIME_TYPE.to_string())),
            MuxQuery::Other(_) => Err(VlcError::Generic("unsupported mux control query".into())),
        }
    }

    /// Adds the single permitted audio stream and prepares WAV headers (`AddStream` in `modules/mux/wav.c`).
    pub fn add_stream(&mut self, input: &MuxInput) -> VlcResult<()> {
        if input.fmt.category != EsCategory::Audio {
            return Err(VlcError::Generic("not an audio stream".into()));
        }
        if self.used {
            return Err(VlcError::Generic("can't add more than 1 stream".into()));
        }

        self.channel_mask = 0;
        if input.fmt.audio.physical_channels != 0 {
            self.channel_mask = vlc_to_windows_speakers(input.fmt.audio.physical_channels);
            self.chans_to_reorder = aout_check_channel_reorder(
                None,
                Some(&VLC_WAVE_CHANNEL_ORDER),
                input.fmt.audio.physical_channels,
                &mut self.chan_table,
            );
        }

        let format_tag = fourcc_to_wf_tag(input.fmt.codec);
        let b_ext = input.fmt.audio.channels > 2;
        self.ext = b_ext;

        // Build RIFF/WAVE/fmt chunk header (`waveheader[5]`).
        self.waveheader[0] = u32::from_le_bytes(*b"RIFF");
        self.waveheader[1] = 0;
        self.waveheader[2] = u32::from_le_bytes(*b"WAVE");
        self.waveheader[3] = u32::from_le_bytes(*b"fmt ");
        self.waveheader[4] = if b_ext { 40 } else { 16 };

        // Build data chunk header (`waveheader2[2]`).
        self.waveheader2[0] = u32::from_le_bytes(*b"data");
        self.waveheader2[1] = 0;

        // Build WAVEFORMATEXTENSIBLE payload (`waveformat`).
        let bytes_per_sample = (input.fmt.audio.channels as u32)
            .saturating_mul(input.fmt.audio.bits_per_sample)
            / 8;
        let avg_bytes_per_sec = bytes_per_sample.saturating_mul(input.fmt.audio.rate);

        let mut sub_format = SUBFORMAT_GUID_BASE;
        sub_format.data1 = format_tag as u32;

        self.waveformat = WaveFormatExtensible {
            format: WaveFormatEx {
                w_format_tag: if b_ext {
                    WAVE_FORMAT_EXTENSIBLE
                } else {
                    format_tag
                },
                n_channels: input.fmt.audio.channels as u16,
                n_samples_per_sec: input.fmt.audio.rate,
                n_avg_bytes_per_sec: avg_bytes_per_sec,
                n_block_align: bytes_per_sample as u16,
                w_bits_per_sample: input.fmt.audio.bits_per_sample as u16,
                cb_size: 22,
            },
            valid_bits_per_sample: input.fmt.audio.bits_per_sample as u16,
            dw_channel_mask: self.channel_mask,
            sub_format,
        };

        self.used = true;
        Ok(())
    }

    /// Builds the serialized WAV header block (`GetHeader` in `modules/mux/wav.c`).
    pub fn get_header(&mut self) -> VlcFrame {
        let fmt_chunk_len = if self.ext {
            WaveFormatExtensible::SIZE as u32
        } else {
            WaveFormatEx::PCM_SIZE as u32
        };
        let riff_len = 20u32
            .wrapping_add(fmt_chunk_len)
            .wrapping_add(self.data_bytes);

        self.waveheader[1] = riff_len;
        self.waveheader2[1] = self.data_bytes;

        let total_size = 5 * 4 + (fmt_chunk_len as usize) + 2 * 4;
        let mut buf = Vec::with_capacity(total_size);

        for word in self.waveheader {
            buf.extend_from_slice(&word.to_le_bytes());
        }
        let wf_bytes = self.waveformat.to_le_bytes();
        if self.ext {
            buf.extend_from_slice(&wf_bytes);
        } else {
            buf.extend_from_slice(&wf_bytes[..WaveFormatEx::PCM_SIZE]);
        }
        for word in self.waveheader2 {
            buf.extend_from_slice(&word.to_le_bytes());
        }

        VlcFrame::new(buf)
    }

    /// Removes the input stream and rewrites the header at offset 0 if seekable (`DelStream`).
    pub fn del_stream(&mut self, access_out: &mut impl AccessOut) {
        if access_out.seek(0).is_ok() {
            let header = self.get_header();
            let _ = access_out.write(header);
        }
    }

    /// Muxes all queued frames from the first input stream (`Mux` in `modules/mux/wav.c`).
    pub fn mux(&mut self, inputs: &mut [MuxInput], access_out: &mut impl AccessOut) -> VlcResult<()> {
        if inputs.is_empty() {
            return Ok(());
        }

        if self.header {
            let hdr = self.get_header();
            access_out.write(hdr)?;
        }
        self.header = false;

        let codec = inputs[0].fmt.codec;
        let blocks = inputs[0].dequeue_all();

        for mut block in blocks {
            self.data_bytes = self.data_bytes.wrapping_add(block.data.len() as u32);

            if self.chans_to_reorder != 0 {
                aout_channel_reorder(
                    &mut block.data,
                    self.chans_to_reorder,
                    &self.chan_table,
                    codec,
                );
            }

            access_out.write(block)?;
        }

        Ok(())
    }

    /// Returns total muxed payload bytes written so far.
    pub fn data_bytes(&self) -> u32 {
        self.data_bytes
    }

    /// Returns the computed Windows speaker channel mask.
    pub fn channel_mask(&self) -> u32 {
        self.channel_mask
    }

    /// Returns the number of channels requiring reordering (`0` if none).
    pub fn chans_to_reorder(&self) -> u8 {
        self.chans_to_reorder
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_queries_and_stream_limits() {
        let mut mux = WavMuxer::open();
        assert_eq!(
            mux.control(MuxQuery::CanAddStreamWhileMuxing),
            Ok(MuxControlValue::Bool(false))
        );
        assert_eq!(
            mux.control(MuxQuery::GetMime),
            Ok(MuxControlValue::Mime("audio/wav".to_string()))
        );
        assert!(mux.control(MuxQuery::Other(99)).is_err());

        let video_input = MuxInput::new(EsFormat {
            category: EsCategory::Video,
            codec: VlcFourcc::from_bytes(*b"H264"),
            audio: AudioEsFormat::default(),
        });
        assert!(mux.add_stream(&video_input).is_err());

        let audio_input = MuxInput::new(EsFormat {
            category: EsCategory::Audio,
            codec: VlcFourcc::from_bytes(*b"s16l"),
            audio: AudioEsFormat {
                rate: 48_000,
                physical_channels: AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT,
                bits_per_sample: 16,
                channels: 2,
            },
        });
        assert!(mux.add_stream(&audio_input).is_ok());
        assert!(mux.add_stream(&audio_input).is_err());
    }

    #[test]
    fn pcm_stereo_mux_writes_and_updates_44_byte_header() {
        let mut mux = WavMuxer::open();
        let mut input = MuxInput::new(EsFormat {
            category: EsCategory::Audio,
            codec: VlcFourcc::from_bytes(*b"s16l"),
            audio: AudioEsFormat {
                rate: 44_100,
                physical_channels: AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT,
                bits_per_sample: 16,
                channels: 2,
            },
        });
        mux.add_stream(&input).unwrap();
        input.push(VlcFrame::new(vec![1, 2, 3, 4, 5, 6, 7, 8]));

        let mut out = MemoryAccessOut::new(true);
        let mut inputs = [input];
        mux.mux(&mut inputs, &mut out).unwrap();
        assert_eq!(mux.data_bytes(), 8);
        assert_eq!(out.buffer.len(), 44 + 8);
        assert_eq!(&out.buffer[0..4], b"RIFF");
        assert_eq!(&out.buffer[8..12], b"WAVE");
        assert_eq!(&out.buffer[12..16], b"fmt ");
        assert_eq!(u32::from_le_bytes(out.buffer[16..20].try_into().unwrap()), 16);
        assert_eq!(u16::from_le_bytes(out.buffer[20..22].try_into().unwrap()), WAVE_FORMAT_PCM);
        assert_eq!(&out.buffer[36..40], b"data");
        // Before del_stream, data size in header was 0.
        assert_eq!(u32::from_le_bytes(out.buffer[40..44].try_into().unwrap()), 0);

        mux.del_stream(&mut out);
        // After del_stream, RIFF length = 20 + 16 + 8 = 44, data size = 8.
        assert_eq!(u32::from_le_bytes(out.buffer[4..8].try_into().unwrap()), 44);
        assert_eq!(u32::from_le_bytes(out.buffer[40..44].try_into().unwrap()), 8);
    }

    #[test]
    fn multichannel_extensible_header_and_reorder() {
        let mut mux = WavMuxer::open();
        // 5.1 layout: L, R, C, LFE, RL, RR -> WG4 order differs from WAVE order.
        let mask_5_1 = AOUT_CHAN_LEFT
            | AOUT_CHAN_RIGHT
            | AOUT_CHAN_REARLEFT
            | AOUT_CHAN_REARRIGHT
            | AOUT_CHAN_CENTER
            | AOUT_CHAN_LFE;

        let mut input = MuxInput::new(EsFormat {
            category: EsCategory::Audio,
            codec: VlcFourcc::from_bytes(*b"s16l"),
            audio: AudioEsFormat {
                rate: 48_000,
                physical_channels: mask_5_1,
                bits_per_sample: 16,
                channels: 6,
            },
        });
        mux.add_stream(&input).unwrap();
        assert_eq!(mux.chans_to_reorder(), 6);
        assert_eq!(
            mux.channel_mask(),
            WAVE_SPEAKER_FRONT_LEFT
                | WAVE_SPEAKER_FRONT_RIGHT
                | WAVE_SPEAKER_FRONT_CENTER
                | WAVE_SPEAKER_LOW_FREQUENCY
                | WAVE_SPEAKER_BACK_LEFT
                | WAVE_SPEAKER_BACK_RIGHT
        );

        // Input WG4 order: L(0), R(1), RL(2), RR(3), C(4), LFE(5)
        // Expected WAVE order: L(0), R(1), C(4), LFE(5), RL(2), RR(3)
        let mut frame_bytes = Vec::new();
        for s in 0u16..6u16 {
            frame_bytes.extend_from_slice(&(s + 1).to_le_bytes());
        }
        input.push(VlcFrame::new(frame_bytes));

        let mut out = MemoryAccessOut::new(true);
        let mut inputs = [input];
        mux.mux(&mut inputs, &mut out).unwrap();
        mux.del_stream(&mut out);

        // Extensible header size = 20 + 40 + 8 = 68 bytes.
        assert_eq!(out.buffer.len(), 68 + 12);
        assert_eq!(u32::from_le_bytes(out.buffer[16..20].try_into().unwrap()), 40);
        assert_eq!(
            u16::from_le_bytes(out.buffer[20..22].try_into().unwrap()),
            WAVE_FORMAT_EXTENSIBLE
        );
        // SubFormat Data1 should be WAVE_FORMAT_PCM (1).
        assert_eq!(u32::from_le_bytes(out.buffer[44..48].try_into().unwrap()), 1);

        let samples: Vec<u16> = out.buffer[68..80]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(samples, vec![1, 2, 5, 6, 3, 4]);
    }

    #[test]
    fn fourcc_tag_lookup() {
        assert_eq!(fourcc_to_wf_tag(VlcFourcc::from_bytes(*b"s16l")), WAVE_FORMAT_PCM);
        assert_eq!(fourcc_to_wf_tag(VlcFourcc::from_bytes(*b"f32l")), WAVE_FORMAT_IEEE_FLOAT);
        assert_eq!(fourcc_to_wf_tag(VlcFourcc::from_bytes(*b"alaw")), WAVE_FORMAT_ALAW);
        assert_eq!(fourcc_to_wf_tag(VlcFourcc::from_bytes(*b"flac")), WAVE_FORMAT_FLAC);
        assert_eq!(fourcc_to_wf_tag(VlcFourcc::from_bytes(*b"sawb")), WAVE_FORMAT_AMR_WIDEBAND);
        assert_eq!(fourcc_to_wf_tag(VlcFourcc::from_bytes(*b"XXXX")), WAVE_FORMAT_UNKNOWN);
    }
}
