//! Raw DV audio demux helpers.
//!
//! Pure-Rust port of `modules/demux/rawdv.h` from `videolan/vlc`.
//!
//! # License & Provenance
//! Copyright (C) 2001-2011 VLC authors and VideoLAN
//! Authors: Gildas Bazin, Paul Corke
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later), consistent with upstream `modules/demux/rawdv.h`.

use crate::prelude::*;

/// Size in bytes of a single PAL (625/50) DV frame (`12 * 150 * 80`).
pub const DV_PAL_FRAME_SIZE: usize = 12 * 150 * 80;

/// Size in bytes of a single NTSC (525/60) DV frame (`10 * 150 * 80`).
pub const DV_NTSC_FRAME_SIZE: usize = 10 * 150 * 80;

/// FourCC for signed 16-bit little-endian linear PCM (`VLC_CODEC_S16L`).
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

/// Byte offset of the AAUX source pack inside a DV frame (`80*6 + 80*16*3 + 3`).
const DV_AAUX_SRC_PACK_OFFSET: usize = 80 * 6 + 80 * 16 * 3 + 3;

/// NTSC (525-line) DV audio sample de-shuffling table (`dv_audio_shuffle525`).
pub const DV_AUDIO_SHUFFLE525: [[u16; 9]; 10] = [
    [0, 30, 60, 20, 50, 80, 10, 40, 70], // 1st channel
    [6, 36, 66, 26, 56, 86, 16, 46, 76],
    [12, 42, 72, 2, 32, 62, 22, 52, 82],
    [18, 48, 78, 8, 38, 68, 28, 58, 88],
    [24, 54, 84, 14, 44, 74, 4, 34, 64],
    [1, 31, 61, 21, 51, 81, 11, 41, 71], // 2nd channel
    [7, 37, 67, 27, 57, 87, 17, 47, 77],
    [13, 43, 73, 3, 33, 63, 23, 53, 83],
    [19, 49, 79, 9, 39, 69, 29, 59, 89],
    [25, 55, 85, 15, 45, 75, 5, 35, 65],
];

/// PAL (625-line) DV audio sample de-shuffling table (`dv_audio_shuffle625`).
pub const DV_AUDIO_SHUFFLE625: [[u16; 9]; 12] = [
    [0, 36, 72, 26, 62, 98, 16, 52, 88], // 1st channel
    [6, 42, 78, 32, 68, 104, 22, 58, 94],
    [12, 48, 84, 2, 38, 74, 28, 64, 100],
    [18, 54, 90, 8, 44, 80, 34, 70, 106],
    [24, 60, 96, 14, 50, 86, 4, 40, 76],
    [30, 66, 102, 20, 56, 92, 10, 46, 82],
    [1, 37, 73, 27, 63, 99, 17, 53, 89], // 2nd channel
    [7, 43, 79, 33, 69, 105, 23, 59, 95],
    [13, 49, 85, 3, 39, 75, 29, 65, 101],
    [19, 55, 91, 9, 45, 81, 35, 71, 107],
    [25, 61, 97, 15, 51, 87, 5, 41, 77],
    [31, 67, 103, 21, 57, 93, 11, 47, 83],
];

/// Decoded DV elementary stream audio format parameters.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DvAudioFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub bits_per_sample: u32,
    pub channels: u32,
    pub rate: u32,
}

/// Converts a 12-bit non-linear DV audio sample into a 16-bit linear PCM sample.
///
/// Mirrors `dv_audio_12to16` in `modules/demux/rawdv.h`.
#[inline]
pub fn dv_audio_12to16(mut sample: u16) -> u16 {
    sample = if sample < 0x800 { sample } else { sample | 0xf000 };
    let mut shift = (sample & 0xf00) >> 8;

    if shift < 0x2 || shift > 0xd {
        sample
    } else if shift < 0x8 {
        shift -= 1;
        sample.wrapping_sub(256u16.wrapping_mul(shift)) << shift
    } else {
        shift = 0xe - shift;
        sample
            .wrapping_add(256u16.wrapping_mul(shift).wrapping_add(1))
            .wrapping_shl(shift as u32)
            .wrapping_sub(1)
    }
}

/// Parses a DV AAUX source pack payload (`p_aaux_src`, at least 4 bytes) into
/// a linear PCM [`DvAudioFormat`] (`s16l`, 16-bit, stereo).
///
/// Mirrors `dv_get_audio_format` in `modules/demux/rawdv.h`.
#[inline]
pub fn dv_get_audio_format(aaux_src: &[u8]) -> VlcResult<DvAudioFormat> {
    if aaux_src.len() < 4 {
        return Err(VlcError::InvalidArg(
            "aaux_src must contain at least 4 bytes".into(),
        ));
    }

    let rate = match (aaux_src[3] >> 3) & 0x07 {
        0 => 48_000,
        1 => 44_100,
        _ => 32_000,
    };

    Ok(DvAudioFormat {
        category: EsCategory::Audio,
        codec: VLC_CODEC_S16L,
        bits_per_sample: 16,
        channels: 2,
        rate,
    })
}

/// Computes the number of audio samples contained in a DV frame from the AAUX
/// source payload (`buffer`, at least 4 bytes) and system flag (`dsf == true`
/// for PAL 625/50, `false` for NTSC 525/60).
///
/// Mirrors `dv_get_audio_sample_count` in `modules/demux/rawdv.h`.
#[inline]
pub fn dv_get_audio_sample_count(buffer: &[u8], dsf: bool) -> VlcResult<usize> {
    if buffer.len() < 4 {
        return Err(VlcError::InvalidArg(
            "AAUX source payload must contain at least 4 bytes".into(),
        ));
    }

    let samples = (buffer[0] & 0x3f) as usize;
    let base = match (buffer[3] >> 3) & 0x07 {
        0 => {
            if dsf {
                1896
            } else {
                1580
            }
        }
        1 => {
            if dsf {
                1742
            } else {
                1452
            }
        }
        _ => {
            if dsf {
                1264
            } else {
                1053
            }
        }
    };

    Ok(samples + base)
}

/// Extracts and de-shuffles 16-bit or 12-bit PCM audio from a raw DV video frame.
///
/// Returns `None` if the frame is truncated, lacks a valid `0x50` AAUX source
/// pack, or uses an unsupported audio quantization mode.
///
/// Mirrors `dv_extract_audio` in `modules/demux/rawdv.h`.
pub fn dv_extract_audio(frame_block: &VlcFrame) -> Option<VlcFrame> {
    let data = &frame_block.data;
    if data.len() < 4 {
        return None;
    }

    let dsf = ((data[3] & 0x80) >> 7) != 0;
    let required_size = if dsf {
        DV_PAL_FRAME_SIZE
    } else {
        DV_NTSC_FRAME_SIZE
    };
    if data.len() < required_size {
        return None;
    }

    // Beginning of AAUX pack
    let aaux = &data[DV_AAUX_SRC_PACK_OFFSET..];
    if aaux[0] != 0x50 {
        return None;
    }

    let audio_quant = aaux[4] & 0x07; // 0 - 16bit, 1 - 12bit
    if audio_quant > 1 {
        return None;
    }

    let samples = dv_get_audio_sample_count(&aaux[1..], dsf).ok()?;
    let out_len = 4 * samples;
    let mut out = vec![0u8; out_len];

    let audio_shuffle: &[[u16; 9]] = if dsf {
        &DV_AUDIO_SHUFFLE625
    } else {
        &DV_AUDIO_SHUFFLE525
    };
    let num_dif_seqs = if dsf { 12 } else { 10 };
    let half_ch = num_dif_seqs / 2;
    let stride = if dsf { 108 } else { 90 };

    let mut frame_off = 0usize;
    for i in 0..num_dif_seqs {
        frame_off += 6 * 80; // skip DIF segment header

        if audio_quant == 1 && i == half_ch {
            break;
        }

        for j in 0..9 {
            let mut d = 8usize;
            while d < 80 {
                if audio_quant == 0 {
                    // 16bit quantization
                    let of = audio_shuffle[i][j] as usize + (d - 8) / 2 * stride;
                    if of * 2 < out_len {
                        // big endian -> little endian
                        let lo = data[frame_off + d + 1];
                        let hi = data[frame_off + d];
                        out[of * 2] = lo;
                        out[of * 2 + 1] = if hi == 0x80 && lo == 0x00 { 0 } else { hi };
                    }
                    d += 2;
                } else {
                    // 12bit quantization
                    let b0 = data[frame_off + d] as u16;
                    let b1 = data[frame_off + d + 1] as u16;
                    let b2 = data[frame_off + d + 2] as u16;

                    let lc_raw = (b0 << 4) | (b2 >> 4);
                    let rc_raw = (b1 << 4) | (b2 & 0x0f);

                    let lc = if lc_raw == 0x800 {
                        0
                    } else {
                        dv_audio_12to16(lc_raw)
                    };
                    let rc = if rc_raw == 0x800 {
                        0
                    } else {
                        dv_audio_12to16(rc_raw)
                    };

                    let of_l = audio_shuffle[i][j] as usize + (d - 8) / 3 * stride;
                    if of_l * 2 < out_len {
                        out[of_l * 2] = (lc & 0xff) as u8;
                        out[of_l * 2 + 1] = (lc >> 8) as u8;
                    }

                    let of_r = audio_shuffle[i + half_ch][j] as usize + (d - 8) / 3 * stride;
                    if of_r * 2 < out_len {
                        out[of_r * 2] = (rc & 0xff) as u8;
                        out[of_r * 2 + 1] = (rc >> 8) as u8;
                    }

                    d += 3;
                }
            }

            frame_off += 16 * 80; // 15 Video DIFs + 1 Audio DIF
        }
    }

    let mut out_frame = VlcFrame::new(out);
    out_frame.pts = if frame_block.pts != VLC_TICK_INVALID {
        frame_block.pts
    } else {
        frame_block.dts
    };
    out_frame.dts = frame_block.dts;
    out_frame.nb_samples = samples as u32;
    Some(out_frame)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_frame_sizes_and_shuffle_tables() {
        assert_eq!(DV_PAL_FRAME_SIZE, 144_000);
        assert_eq!(DV_NTSC_FRAME_SIZE, 120_000);
        assert_eq!(DV_AUDIO_SHUFFLE525[0][0], 0);
        assert_eq!(DV_AUDIO_SHUFFLE525[9][8], 65);
        assert_eq!(DV_AUDIO_SHUFFLE625[0][5], 98);
        assert_eq!(DV_AUDIO_SHUFFLE625[11][8], 83);
    }

    #[test]
    fn test_dv_audio_12to16_breakpoints() {
        assert_eq!(dv_audio_12to16(0x000), 0x0000);
        assert_eq!(dv_audio_12to16(0x1ff), 0x01ff);
        // shift = 2 -> (0x200 - 256) << 1 = 0x200
        assert_eq!(dv_audio_12to16(0x200), 0x0200);
        // shift = 7 -> (0x7ff - 6*256) << 6 = 511 << 6 = 32704
        assert_eq!(dv_audio_12to16(0x7ff), 32704);
        // negative range: 0xfff -> 0xffff (-1)
        assert_eq!(dv_audio_12to16(0xfff), 0xffff);
        // shift = 0xe after sign extension -> 0xfe00 unchanged
        assert_eq!(dv_audio_12to16(0xe00), 0xfe00);
        // shift = 0x8 -> (0xf800 + 6*256 + 1) << 6 - 1 = 0xfe01 << 6 - 1 = 0x803f (-32705)
        assert_eq!(dv_audio_12to16(0x800), 0x803f);
    }

    #[test]
    fn test_audio_format_and_sample_count() {
        let aaux_48k = [0x00, 0x00, 0x00, 0x00];
        let fmt = dv_get_audio_format(&aaux_48k).unwrap();
        assert_eq!(fmt.category, EsCategory::Audio);
        assert_eq!(fmt.codec, VLC_CODEC_S16L);
        assert_eq!(fmt.bits_per_sample, 16);
        assert_eq!(fmt.channels, 2);
        assert_eq!(fmt.rate, 48_000);

        let aaux_44k1 = [10, 0, 0, 1 << 3];
        assert_eq!(dv_get_audio_format(&aaux_44k1).unwrap().rate, 44_100);
        assert_eq!(dv_get_audio_sample_count(&aaux_44k1, false).unwrap(), 1462);
        assert_eq!(dv_get_audio_sample_count(&aaux_44k1, true).unwrap(), 1752);

        let aaux_32k = [5, 0, 0, 2 << 3];
        assert_eq!(dv_get_audio_format(&aaux_32k).unwrap().rate, 32_000);
        assert_eq!(dv_get_audio_sample_count(&aaux_32k, false).unwrap(), 1058);
        assert_eq!(dv_get_audio_sample_count(&aaux_32k, true).unwrap(), 1269);

        assert!(dv_get_audio_format(&[0, 1, 2]).is_err());
        assert!(dv_get_audio_sample_count(&[0, 1, 2], false).is_err());
    }

    #[test]
    fn test_dv_extract_audio_16bit_and_12bit() {
        // Short frame returns None
        let short = VlcFrame::new(vec![0u8; 100]);
        assert!(dv_extract_audio(&short).is_none());

        // NTSC 16-bit frame with 1580 samples, 48kHz
        let mut ntsc = VlcFrame::new(vec![0u8; DV_NTSC_FRAME_SIZE]);
        ntsc.dts = 5_000;
        ntsc.pts = VLC_TICK_INVALID;
        ntsc.data[DV_AAUX_SRC_PACK_OFFSET] = 0x50;
        ntsc.data[DV_AAUX_SRC_PACK_OFFSET + 1] = 0x00; // +0 samples
        ntsc.data[DV_AAUX_SRC_PACK_OFFSET + 4] = 0x00; // 48kHz, 16-bit

        // First audio DIF payload at DIF seq 0, block 0: 6*80 + 8
        let payload0 = 6 * 80 + 8;
        // Write big-endian 0x1234 -> little-endian [0x34, 0x12] at shuffle[0][0] = 0
        ntsc.data[payload0] = 0x12;
        ntsc.data[payload0 + 1] = 0x34;
        // Write 0x8000 (invalid marker) at d=10 -> shuffle[0][0] + 90 = 90
        ntsc.data[payload0 + 2] = 0x80;
        ntsc.data[payload0 + 3] = 0x00;

        let extracted = dv_extract_audio(&ntsc).expect("valid NTSC 16-bit DV frame");
        assert_eq!(extracted.pts, 5_000);
        assert_eq!(extracted.dts, 5_000);
        assert_eq!(extracted.nb_samples, 1580);
        assert_eq!(extracted.data.len(), 4 * 1580);
        assert_eq!(extracted.data[0], 0x34);
        assert_eq!(extracted.data[1], 0x12);
        assert_eq!(extracted.data[90 * 2], 0x00);
        assert_eq!(extracted.data[90 * 2 + 1], 0x00);

        // PAL 12-bit frame
        let mut pal = VlcFrame::new(vec![0u8; DV_PAL_FRAME_SIZE]);
        pal.data[3] = 0x80; // DSF = 1 (PAL)
        pal.pts = 12_000;
        pal.dts = 10_000;
        pal.data[DV_AAUX_SRC_PACK_OFFSET] = 0x50;
        pal.data[DV_AAUX_SRC_PACK_OFFSET + 1] = 0x00;
        pal.data[DV_AAUX_SRC_PACK_OFFSET + 4] = 0x01 | (2 << 3); // 32kHz, 12-bit

        // Encode lc = 0x123, rc = 0x800 (muted -> 0)
        pal.data[payload0] = 0x12;
        pal.data[payload0 + 1] = 0x80;
        pal.data[payload0 + 2] = 0x30;

        let extracted_pal = dv_extract_audio(&pal).expect("valid PAL 12-bit DV frame");
        assert_eq!(extracted_pal.pts, 12_000);
        assert_eq!(extracted_pal.dts, 10_000);
        assert_eq!(extracted_pal.nb_samples, 1264);
        assert_eq!(extracted_pal.data.len(), 4 * 1264);
        // 0x123 -> 0x0123 LE
        assert_eq!(extracted_pal.data[0], 0x23);
        assert_eq!(extracted_pal.data[1], 0x01);
        // shuffle625[6][0] = 1 -> rc = 0x0000
        assert_eq!(extracted_pal.data[2], 0x00);
        assert_eq!(extracted_pal.data[3], 0x00);
    }
}
