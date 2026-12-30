//! Pure-Rust port of `videolan/vlc` `modules/video_output/decklink.cpp`.
//!
//! Blackmagic DeckLink SDI video and audio output module.
//!
//! Upstream provenance:
//! - Source: `modules/video_output/decklink.cpp` (`videolan/vlc`)
//! - Copyright (C) 2012-2013 Rafaël Carré
//! - Copyright (C) 2009 Michael Niedermayer
//! - Copyright (c) 2009 Baptiste Coudurier
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// Default audio frame length in samples (`FRAME_SIZE`).
pub const FRAME_SIZE: u32 = 1920;

/// Maximum channel map size defined in upstream (`CHANNELS_MAX`).
pub const CHANNELS_MAX: usize = 6;

/// Configuration prefixes (`CFG_PREFIX`, `VIDEO_CFG_PREFIX`, `AUDIO_CFG_PREFIX`).
pub const CFG_PREFIX: &str = "decklink-output-";
pub const VIDEO_CFG_PREFIX: &str = "decklink-vout-";
pub const AUDIO_CFG_PREFIX: &str = "decklink-aout-";

/// Option keys from `vlc_module_begin()`.
pub const OPT_CARD_INDEX: &str = "decklink-output-card-index";
pub const OPT_VIDEO_CONNECTION: &str = "decklink-vout-video-connection";
pub const OPT_MODE: &str = "decklink-vout-mode";
pub const OPT_TENBITS: &str = "decklink-vout-tenbits";
pub const OPT_NOSIGNAL_DELAY: &str = "decklink-vout-nosignal-delay";
pub const OPT_AFD_LINE: &str = "decklink-vout-afd-line";
pub const OPT_AFD: &str = "decklink-vout-afd";
pub const OPT_AR: &str = "decklink-vout-ar";
pub const OPT_NOSIGNAL_IMAGE: &str = "decklink-vout-nosignal-image";
pub const OPT_AUDIO_RATE: &str = "decklink-aout-audio-rate";
pub const OPT_AUDIO_CHANNELS: &str = "decklink-aout-audio-channels";

/// Option UI strings matching `decklink.cpp`.
pub const NOSIGNAL_INDEX_TEXT: &str = "Timelength after which we assume there is no signal.";
pub const NOSIGNAL_INDEX_LONGTEXT: &str =
    "Timelength after which we assume there is no signal.\nAfter this delay we black out the video.";
pub const AFD_INDEX_TEXT: &str = "Active Format Descriptor value";
pub const AR_INDEX_TEXT: &str = "Aspect Ratio";
pub const AR_INDEX_LONGTEXT: &str = "Aspect Ratio of the source picture.";
pub const AFDLINE_INDEX_TEXT: &str = "Active Format Descriptor line";
pub const AFDLINE_INDEX_LONGTEXT: &str = "VBI line on which to output Active Format Descriptor.";
pub const NOSIGNAL_IMAGE_TEXT: &str = "Picture to display on input signal loss";
pub const CARD_INDEX_TEXT: &str = "Output card";
pub const CARD_INDEX_LONGTEXT: &str =
    "DeckLink output card, if multiple exist. The cards are numbered from 0.";
pub const MODE_TEXT: &str = "Desired output mode";
pub const MODE_LONGTEXT: &str =
    "Desired output mode for DeckLink output. This value should be a FOURCC code in textual form, e.g. \"ntsc\".";
pub const RATE_TEXT: &str = "Audio samplerate (Hz)";
pub const RATE_LONGTEXT: &str =
    "Audio sampling rate (in hertz) for DeckLink output. 0 disables audio output.";
pub const CHANNELS_TEXT: &str = "Number of audio channels";
pub const CHANNELS_LONGTEXT: &str =
    "Number of output channels for DeckLink output. Must be 2, 8 or 16. 0 disables audio output.";
pub const VIDEO_CONNECTION_TEXT: &str = "Video connection";
pub const VIDEO_CONNECTION_LONGTEXT: &str = "Video connection for DeckLink output.";
pub const VIDEO_TENBITS_TEXT: &str = "10 bits";
pub const VIDEO_TENBITS_LONGTEXT: &str = "Use 10 bits per pixel for video frames.";

/// Video connection identifiers (`ppsz_videoconns`).
pub const VIDEO_CONNS: [&str; 6] = [
    "sdi",
    "hdmi",
    "opticalsdi",
    "component",
    "composite",
    "svideo",
];

/// Human-readable video connection labels (`ppsz_videoconns_text`).
pub const VIDEO_CONNS_TEXT: [&str; 6] = [
    "SDI",
    "HDMI",
    "Optical SDI",
    "Component",
    "Composite",
    "S-video",
];

/// Active Format Descriptor numeric values (`rgi_afd_values`).
pub const AFD_VALUES: [i32; 11] = [0, 2, 3, 4, 8, 9, 10, 11, 13, 14, 15];

/// Active Format Descriptor labels (`rgsz_afd_text`).
pub const AFD_TEXT: [&str; 11] = [
    "Undefined",
    "Box 16:9 (top aligned)",
    "Box 14:9 (top aligned)",
    "Box > 16:9 (centre aligned)",
    "Same as coded frame (full frame)",
    "4:3  (centre aligned)",
    "16:9 (centre aligned)",
    "14:9 (centre aligned)",
    "4:3  (with shoot and protect 14:9 centre)",
    "16:9 (with shoot and protect 14:9 centre)",
    "16:9 (with shoot and protect  4:3 centre)",
];

/// Aspect ratio numeric values (`rgi_ar_values`).
pub const AR_VALUES: [i32; 2] = [0, 1];

/// Aspect ratio labels (`rgsz_ar_text`).
pub const AR_TEXT: [&str; 2] = ["4:3", "16:9"];

/// Clock drift compensation threshold and step (`PrepareVideo`).
pub const CLOCK_DRIFT_THRESHOLD_TICKS: VlcTick = 400_000;
pub const CLOCK_DRIFT_STEP_TICKS: VlcTick = 50_000;

/// VLC FourCC chroma/sample format constants used by the DeckLink output module.
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");

#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;

/// Channel layout bitmasks from `include/vlc_es.h`.
pub const AOUT_CHAN_FRONT_CENTER: u32 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u32 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u32 = 1 << 2;
pub const AOUT_CHAN_REAR_LEFT: u32 = 1 << 5;
pub const AOUT_CHAN_REAR_RIGHT: u32 = 1 << 6;
pub const AOUT_CHAN_LFE: u32 = 1 << 12;

pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHAN_FRONT_LEFT | AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHANS_3_0: u32 = AOUT_CHANS_STEREO | AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_STEREO | AOUT_CHAN_REAR_LEFT | AOUT_CHAN_REAR_RIGHT;
pub const AOUT_CHANS_5_0: u32 = AOUT_CHANS_4_0 | AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHANS_5_1: u32 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;

pub type BmdTimeScale = i64;
pub type BmdTimeValue = i64;

/// Blackmagic DeckLink `BMDVideoConnection` bitmask values.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum BmdVideoConnection {
    #[default]
    Unspecified = 0,
    Sdi = 1 << 0,
    Hdmi = 1 << 1,
    OpticalSdi = 1 << 2,
    Component = 1 << 3,
    Composite = 1 << 4,
    SVideo = 1 << 5,
}

impl BmdVideoConnection {
    pub const fn bits(self) -> u32 {
        self as u32
    }

    pub const fn from_bits(bits: u32) -> Self {
        match bits {
            1 => Self::Sdi,
            2 => Self::Hdmi,
            4 => Self::OpticalSdi,
            8 => Self::Component,
            16 => Self::Composite,
            32 => Self::SVideo,
            _ => Self::Unspecified,
        }
    }
}

/// Ordered table matching `rgbmd_videoconns` in `decklink.cpp`.
pub const BMD_VIDEO_CONNS: [BmdVideoConnection; 6] = [
    BmdVideoConnection::Sdi,
    BmdVideoConnection::Hdmi,
    BmdVideoConnection::OpticalSdi,
    BmdVideoConnection::Component,
    BmdVideoConnection::Composite,
    BmdVideoConnection::SVideo,
];

/// FourCC display mode identifier (`BMDDisplayMode`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct BmdDisplayMode(pub [u8; 4]);

impl BmdDisplayMode {
    pub const UNKNOWN: Self = Self([0, 0, 0, 0]);
    pub const NTSC: Self = Self(*b"ntsc");
    pub const NTSC2398: Self = Self(*b"nt23");
    pub const PAL: Self = Self(*b"pal ");

    /// Parses a mode string using the `strnlen(mode, 5) > 4` + `strncpy(..., 4)` rule.
    pub fn parse_mode_str(mode: &str) -> VlcResult<Self> {
        let bytes = mode.as_bytes();
        if bytes.len() > 4 {
            return Err(VlcError::InvalidArg(format!("Invalid mode {mode}")));
        }
        let mut raw = [0u8; 4];
        raw[..bytes.len()].copy_from_slice(bytes);
        Ok(Self(raw))
    }

    pub fn as_fourcc_str(&self) -> String {
        self.0
            .iter()
            .take_while(|&&b| b != 0)
            .map(|&b| {
                if b.is_ascii_graphic() || b == b' ' {
                    b as char
                } else {
                    '?'
                }
            })
            .collect()
    }
}

impl std::fmt::Debug for BmdDisplayMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "BmdDisplayMode({:?})", self.as_fourcc_str())
    }
}

/// Pixel formats used by DeckLink video frames (`BMDPixelFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BmdPixelFormat {
    Format8BitYuv,
    Format10BitYuv,
}

/// Video output flags (`BMDVideoOutputFlags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BmdVideoOutputFlags {
    Default,
    Vanc,
    Vitc,
}

/// Audio sample formats (`BMDAudioSampleType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum BmdAudioSampleType {
    Int16Bit,
}

/// Descriptor for a module option from `vlc_module_begin()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecklinkOptionSpec {
    pub name: &'static str,
    pub short_text: &'static str,
    pub long_text: Option<&'static str>,
    pub default_value: &'static str,
}

/// Returns the static list of module option descriptors matching `decklink.cpp`.
pub fn module_options() -> Vec<DecklinkOptionSpec> {
    vec![
        DecklinkOptionSpec {
            name: OPT_CARD_INDEX,
            short_text: CARD_INDEX_TEXT,
            long_text: Some(CARD_INDEX_LONGTEXT),
            default_value: "0",
        },
        DecklinkOptionSpec {
            name: OPT_VIDEO_CONNECTION,
            short_text: VIDEO_CONNECTION_TEXT,
            long_text: Some(VIDEO_CONNECTION_LONGTEXT),
            default_value: "sdi",
        },
        DecklinkOptionSpec {
            name: OPT_MODE,
            short_text: MODE_TEXT,
            long_text: Some(MODE_LONGTEXT),
            default_value: "",
        },
        DecklinkOptionSpec {
            name: OPT_TENBITS,
            short_text: VIDEO_TENBITS_TEXT,
            long_text: Some(VIDEO_TENBITS_LONGTEXT),
            default_value: "true",
        },
        DecklinkOptionSpec {
            name: OPT_NOSIGNAL_DELAY,
            short_text: NOSIGNAL_INDEX_TEXT,
            long_text: Some(NOSIGNAL_INDEX_LONGTEXT),
            default_value: "5",
        },
        DecklinkOptionSpec {
            name: OPT_AFD_LINE,
            short_text: AFDLINE_INDEX_TEXT,
            long_text: Some(AFDLINE_INDEX_LONGTEXT),
            default_value: "16",
        },
        DecklinkOptionSpec {
            name: OPT_AFD,
            short_text: AFD_INDEX_TEXT,
            long_text: None,
            default_value: "8",
        },
        DecklinkOptionSpec {
            name: OPT_AR,
            short_text: AR_INDEX_TEXT,
            long_text: Some(AR_INDEX_LONGTEXT),
            default_value: "1",
        },
        DecklinkOptionSpec {
            name: OPT_NOSIGNAL_IMAGE,
            short_text: NOSIGNAL_IMAGE_TEXT,
            long_text: None,
            default_value: "",
        },
        DecklinkOptionSpec {
            name: OPT_AUDIO_RATE,
            short_text: RATE_TEXT,
            long_text: Some(RATE_LONGTEXT),
            default_value: "48000",
        },
        DecklinkOptionSpec {
            name: OPT_AUDIO_CHANNELS,
            short_text: CHANNELS_TEXT,
            long_text: Some(CHANNELS_LONGTEXT),
            default_value: "2",
        },
    ]
}

/// Configuration values inherited from VLC's variable system.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecklinkConfig {
    pub card_index: i32,
    pub video_connection: Option<String>,
    pub mode: Option<String>,
    pub tenbits: bool,
    pub nosignal_delay: i32,
    pub afd_line: i32,
    pub afd: u8,
    pub ar: u8,
    pub nosignal_image: Option<String>,
    pub audio_rate: i32,
    pub audio_channels: i32,
}

impl Default for DecklinkConfig {
    fn default() -> Self {
        Self {
            card_index: 0,
            video_connection: Some("sdi".to_string()),
            mode: None,
            tenbits: true,
            nosignal_delay: 5,
            afd_line: 16,
            afd: 8,
            ar: 1,
            nosignal_image: None,
            audio_rate: 48_000,
            audio_channels: 2,
        }
    }
}

/// Minimal `video_format_t` representation used by `OpenDecklink`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub chroma: VlcFourcc,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// A single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PicturePlane {
    pub lines: usize,
    pub pitch: usize,
    pub pixels: Vec<u8>,
}

/// Decoded video frame (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
}

/// Audio channel mode (`AUDIO_CHANNEL_TYPE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio sample format (`audio_sample_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub channels: u16,
    pub physical_channels: u32,
    pub channel_type: AudioChannelType,
    pub rate: u32,
    pub bits_per_sample: u16,
    pub block_align: u16,
    pub frame_length: u32,
}

/// SDI V210 10-bit 4:2:2 packer (`sdi::V210`).
pub struct SdiV210;

impl SdiV210 {
    pub const ALIGNMENT_U16: usize = 6;

    #[inline]
    const fn clip(a: u16) -> u32 {
        if a < 4 {
            4
        } else if a > 1019 {
            1019
        } else {
            a as u32
        }
    }

    #[inline]
    fn write_le32(dst: &mut Vec<u8>, val: u32) {
        dst.extend_from_slice(&val.to_le_bytes());
    }

    #[inline]
    fn read_u16_ne(plane: &[u8], idx: usize) -> u16 {
        let off = idx * 2;
        if off + 1 < plane.len() {
            u16::from_ne_bytes([plane[off], plane[off + 1]])
        } else {
            0
        }
    }

    /// Converts an `I422_10L` `Picture` into packed V210 bytes.
    pub fn convert_picture(pic: &Picture, dst_stride: usize, frame_bytes: &mut [u8]) -> VlcResult<()> {
        if pic.planes.len() < 3 {
            return Err(VlcError::InvalidArg("I422_10L picture requires 3 planes".into()));
        }
        let width = pic.format.width as usize;
        let height = pic.format.height as usize;
        let payload_size = ((width * 8 + 11) / 12) * 4;
        let line_padding = dst_stride.saturating_sub(payload_size);

        let y_plane = &pic.planes[0];
        let u_plane = &pic.planes[1];
        let v_plane = &pic.planes[2];

        let mut out = Vec::with_capacity(height.saturating_mul(dst_stride.max(payload_size)));
        for h in 0..height {
            let y_row_off = h * (y_plane.pitch / 2);
            let u_row_off = h * (u_plane.pitch / 2);
            let v_row_off = h * (v_plane.pitch / 2);

            let mut yi = 0usize;
            let mut ui = 0usize;
            let mut vi = 0usize;
            let mut w = 0usize;

            while w + 5 < width {
                let d0 = Self::clip(Self::read_u16_ne(&u_plane.pixels, u_row_off + ui))
                    | (Self::clip(Self::read_u16_ne(&y_plane.pixels, y_row_off + yi)) << 10)
                    | (Self::clip(Self::read_u16_ne(&v_plane.pixels, v_row_off + vi)) << 20);
                ui += 1;
                yi += 1;
                vi += 1;
                Self::write_le32(&mut out, d0);

                let d1 = Self::clip(Self::read_u16_ne(&y_plane.pixels, y_row_off + yi))
                    | (Self::clip(Self::read_u16_ne(&u_plane.pixels, u_row_off + ui)) << 10)
                    | (Self::clip(Self::read_u16_ne(&y_plane.pixels, y_row_off + yi + 1)) << 20);
                yi += 2;
                ui += 1;
                Self::write_le32(&mut out, d1);

                let d2 = Self::clip(Self::read_u16_ne(&v_plane.pixels, v_row_off + vi))
                    | (Self::clip(Self::read_u16_ne(&y_plane.pixels, y_row_off + yi)) << 10)
                    | (Self::clip(Self::read_u16_ne(&u_plane.pixels, u_row_off + ui)) << 20);
                vi += 1;
                yi += 1;
                ui += 1;
                Self::write_le32(&mut out, d2);

                let d3 = Self::clip(Self::read_u16_ne(&y_plane.pixels, y_row_off + yi))
                    | (Self::clip(Self::read_u16_ne(&v_plane.pixels, v_row_off + vi)) << 10)
                    | (Self::clip(Self::read_u16_ne(&y_plane.pixels, y_row_off + yi + 1)) << 20);
                yi += 2;
                vi += 1;
                Self::write_le32(&mut out, d3);

                w += 6;
            }

            let mut val = 0u32;
            if w + 1 < width {
                let d0 = Self::clip(Self::read_u16_ne(&u_plane.pixels, u_row_off + ui))
                    | (Self::clip(Self::read_u16_ne(&y_plane.pixels, y_row_off + yi)) << 10)
                    | (Self::clip(Self::read_u16_ne(&v_plane.pixels, v_row_off + vi)) << 20);
                ui += 1;
                yi += 1;
                vi += 1;
                Self::write_le32(&mut out, d0);

                val = Self::clip(Self::read_u16_ne(&y_plane.pixels, y_row_off + yi));
                yi += 1;
                if w + 2 == width {
                    Self::write_le32(&mut out, val);
                }
            }
            if w + 3 < width {
                val |= (Self::clip(Self::read_u16_ne(&u_plane.pixels, u_row_off + ui)) << 10)
                    | (Self::clip(Self::read_u16_ne(&y_plane.pixels, y_row_off + yi)) << 20);
                ui += 1;
                yi += 1;
                Self::write_le32(&mut out, val);

                let d_last = Self::clip(Self::read_u16_ne(&v_plane.pixels, v_row_off + vi))
                    | (Self::clip(Self::read_u16_ne(&y_plane.pixels, y_row_off + yi)) << 10);
                Self::write_le32(&mut out, d_last);
            }

            out.resize(out.len() + line_padding, 0);
        }

        let copy_len = out.len().min(frame_bytes.len());
        frame_bytes[..copy_len].copy_from_slice(&out[..copy_len]);
        Ok(())
    }

    /// Converts 10-bit ancillary words (groups of 6 `u16`) into V210 bytes.
    pub fn convert_words(src: &[u16], out: &mut [u8]) {
        let groups = src.len() / Self::ALIGNMENT_U16;
        let needed = groups * 16;
        if out.len() < needed {
            return;
        }
        for i in 0..groups {
            let base = i * 6;
            let o = i * 16;
            let w0 = (src[base] as u32) << 10;
            let w1 = (src[base + 1] as u32) | ((src[base + 2] as u32) << 20);
            let w2 = (src[base + 3] as u32) << 10;
            let w3 = (src[base + 4] as u32) | ((src[base + 5] as u32) << 20);
            out[o..o + 4].copy_from_slice(&w0.to_le_bytes());
            out[o + 4..o + 8].copy_from_slice(&w1.to_le_bytes());
            out[o + 8..o + 12].copy_from_slice(&w2.to_le_bytes());
            out[o + 12..o + 16].copy_from_slice(&w3.to_le_bytes());
        }
    }
}

/// SMPTE 2016-1 Active Format Descriptor ancillary packet generator (`sdi::AFD`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SdiAfd {
    pub afd_code: u8,
    pub ar: u8,
}

impl SdiAfd {
    pub const fn new(afd_code: u8, ar: u8) -> Self {
        Self { afd_code, ar }
    }

    #[inline]
    const fn with_parity_bit(v: u8) -> u16 {
        let odd = (v.count_ones() & 1) == 1;
        (v as u16) | if odd { 0x100 } else { 0x200 }
    }

    /// Encodes the SMPTE 2016-1 AFD packet into V210 bytes in `buf`.
    pub fn fill_buffer(&self, buf: &mut [u8]) {
        let afd_data: [u8; 8] = [
            ((self.afd_code & 0x0F) << 3) | ((self.ar & 0x01) << 2),
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ];

        let mut words = Vec::with_capacity(18);
        words.push(0x000);
        words.push(0x3ff);
        words.push(0x3ff);
        words.push(Self::with_parity_bit(0x41));
        words.push(Self::with_parity_bit(0x05));
        words.push(Self::with_parity_bit(afd_data.len() as u8));
        for &b in &afd_data {
            words.push(Self::with_parity_bit(b));
        }
        let mut sum: u16 = 0;
        for &w in &words[3..] {
            sum = (sum + w) & 0x1ff;
        }
        words.push(sum | ((!sum & 0x100) << 1));
        while words.len() % SdiV210::ALIGNMENT_U16 != 0 {
            words.push(0x40);
        }

        let byte_len = words.len() * 2;
        if byte_len > buf.len() {
            return;
        }
        SdiV210::convert_words(&words, buf);
    }
}

/// Ancillary VBI line buffer container (`IDeckLinkVideoFrameAncillary`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecklinkAncillaryData {
    pub pixel_format: BmdPixelFormat,
    pub line_bytes: usize,
    pub lines: Vec<(i32, Vec<u8>)>,
}

impl DecklinkAncillaryData {
    pub fn new(pixel_format: BmdPixelFormat, line_bytes: usize) -> Self {
        Self {
            pixel_format,
            line_bytes,
            lines: Vec::new(),
        }
    }

    pub fn get_buffer_for_vbi_line_mut(&mut self, line: i32) -> VlcResult<&mut [u8]> {
        if line < 0 {
            return Err(VlcError::InvalidArg(format!("Invalid VBI line {line}")));
        }
        if let Some(pos) = self.lines.iter().position(|(l, _)| *l == line) {
            return Ok(&mut self.lines[pos].1);
        }
        self.lines.push((line, vec![0u8; self.line_bytes]));
        let idx = self.lines.len() - 1;
        Ok(&mut self.lines[idx].1)
    }
}

/// Mutable DeckLink video frame (`IDeckLinkMutableVideoFrame`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecklinkVideoFrame {
    pub width: i32,
    pub height: i32,
    pub row_bytes: i32,
    pub pixel_format: BmdPixelFormat,
    pub bytes: Vec<u8>,
    pub ancillary: Option<DecklinkAncillaryData>,
}

impl DecklinkVideoFrame {
    pub fn new(width: i32, height: i32, row_bytes: i32, pixel_format: BmdPixelFormat) -> Self {
        let len = (row_bytes.max(0) as usize).saturating_mul(height.max(0) as usize);
        Self {
            width,
            height,
            row_bytes,
            pixel_format,
            bytes: vec![0u8; len],
            ancillary: None,
        }
    }

    pub fn bytes_mut(&mut self) -> &mut [u8] {
        &mut self.bytes
    }

    pub fn set_ancillary_data(&mut self, vanc: DecklinkAncillaryData) -> VlcResult<()> {
        self.ancillary = Some(vanc);
        Ok(())
    }
}

/// Display mode description (`IDeckLinkDisplayMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DecklinkDisplayMode {
    pub mode: BmdDisplayMode,
    pub width: i32,
    pub height: i32,
    pub frame_duration: BmdTimeValue,
    pub time_scale: BmdTimeScale,
}

/// Safe abstraction of `IDeckLinkOutput`.
pub trait DecklinkOutput: Send {
    fn does_support_video_mode(
        &self,
        connection: BmdVideoConnection,
        mode: BmdDisplayMode,
        pixel_format: BmdPixelFormat,
    ) -> VlcResult<bool>;

    fn enable_video_output(
        &mut self,
        mode: BmdDisplayMode,
        flags: BmdVideoOutputFlags,
    ) -> VlcResult<()>;

    fn disable_video_output(&mut self) -> VlcResult<()>;

    fn enable_audio_output(
        &mut self,
        sample_rate: u32,
        sample_type: BmdAudioSampleType,
        channel_count: u32,
        timestamped: bool,
    ) -> VlcResult<()>;

    fn disable_audio_output(&mut self) -> VlcResult<()>;

    fn start_scheduled_playback(
        &mut self,
        playback_start_time: BmdTimeValue,
        time_scale: BmdTimeScale,
        playback_speed: f64,
    ) -> VlcResult<()>;

    fn stop_scheduled_playback(
        &mut self,
        stop_playback_at_time: BmdTimeValue,
        time_scale: BmdTimeScale,
    ) -> VlcResult<()>;

    fn create_video_frame(
        &mut self,
        width: i32,
        height: i32,
        row_bytes: i32,
        pixel_format: BmdPixelFormat,
    ) -> VlcResult<DecklinkVideoFrame>;

    fn create_ancillary_data(
        &mut self,
        pixel_format: BmdPixelFormat,
    ) -> VlcResult<DecklinkAncillaryData>;

    fn schedule_video_frame(
        &mut self,
        frame: DecklinkVideoFrame,
        display_time: BmdTimeValue,
        display_duration: BmdTimeValue,
        time_scale: BmdTimeScale,
    ) -> VlcResult<()>;

    fn get_scheduled_stream_time(&self, time_scale: BmdTimeScale) -> VlcResult<(BmdTimeValue, f64)>;

    fn flush_buffered_audio_samples(&mut self) -> VlcResult<()>;

    fn get_buffered_audio_sample_frame_count(&self) -> VlcResult<u32>;

    fn schedule_audio_samples(
        &mut self,
        data: &[u8],
        sample_frame_count: u32,
        stream_time: BmdTimeValue,
        time_scale: BmdTimeScale,
    ) -> VlcResult<u32>;
}

/// Safe abstraction of `IDeckLink` + `IDeckLinkProfileAttributes` + `IDeckLinkConfiguration`.
pub trait DecklinkCard {
    fn model_name(&self) -> VlcResult<String>;
    fn video_output_connections_mask(&self) -> VlcResult<u32>;
    fn set_video_output_connection(&mut self, conn: BmdVideoConnection) -> VlcResult<()>;
    fn match_display_mode(
        &self,
        source_fmt: &VideoFormat,
        wanted_mode: BmdDisplayMode,
    ) -> Option<DecklinkDisplayMode>;
    fn open_output(&mut self) -> VlcResult<Box<dyn DecklinkOutput>>;
}

/// Safe abstraction of `IDeckLinkIterator`.
pub trait DecklinkDriver {
    fn open_card(&mut self, card_index: usize) -> VlcResult<Box<dyn DecklinkCard>>;
}

/// Video-specific fields inside `decklink_sys_t`.
#[derive(Debug, Clone, Default)]
pub struct DecklinkVideoState {
    pub tenbits: bool,
    pub afd: u8,
    pub ar: u8,
    pub afd_line: i32,
    pub nosignal_delay: i32,
    pub pic_nosignal: Option<Picture>,
}

/// Drain timer state replacing `vlc_timer_t drain_timer`.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct DrainTimerState {
    pub armed: bool,
    pub fire_after: Option<VlcTick>,
}

/// Inner state protected by `decklink_sys_t::lock`.
pub struct DecklinkSysInner {
    pub output: Option<Box<dyn DecklinkOutput>>,
    pub users: u8,
    pub b_videomodule: bool,
    pub b_recycling: bool,
    pub i_rate: i32,
    pub timescale: BmdTimeScale,
    pub frameduration: BmdTimeValue,
    pub offset: VlcTick,
    pub drain_timer: DrainTimerState,
    pub video: DecklinkVideoState,
}

impl std::fmt::Debug for DecklinkSysInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DecklinkSysInner")
            .field("has_output", &self.output.is_some())
            .field("users", &self.users)
            .field("b_videomodule", &self.b_videomodule)
            .field("b_recycling", &self.b_recycling)
            .field("i_rate", &self.i_rate)
            .field("timescale", &self.timescale)
            .field("frameduration", &self.frameduration)
            .field("offset", &self.offset)
            .field("drain_timer", &self.drain_timer)
            .field("video", &self.video)
            .finish()
    }
}

/// Shared DeckLink subsystem state (`decklink_sys_t`).
pub struct DecklinkSys {
    pub inner: Mutex<DecklinkSysInner>,
    pub cond: Condvar,
}

impl DecklinkSys {
    fn new(cat: EsCategory, configured_audio_rate: i32) -> Self {
        let i_rate = if configured_audio_rate > 0 { -1 } else { configured_audio_rate };
        Self {
            inner: Mutex::new(DecklinkSysInner {
                output: None,
                users: 1,
                b_videomodule: cat == EsCategory::Video,
                b_recycling: false,
                i_rate,
                timescale: 0,
                frameduration: 0,
                offset: 0,
                drain_timer: DrainTimerState::default(),
                video: DecklinkVideoState::default(),
            }),
            cond: Condvar::new(),
        }
    }
}

/// Process/instance registry replacing `sys_lock`, `cond_video`, and `"decklink-sys"` variable.
pub struct DecklinkRegistry {
    sys: Mutex<Option<Arc<DecklinkSys>>>,
    cond_video: Condvar,
}

impl Default for DecklinkRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl DecklinkRegistry {
    pub const fn new() -> Self {
        Self {
            sys: Mutex::new(None),
            cond_video: Condvar::new(),
        }
    }

    /// Acquires or creates `decklink_sys_t` (`HoldDLSys`).
    ///
    /// When `cat == EsCategory::Video` and an existing video module is active,
    /// waits until the previous video module releases (`cond_video`).
    pub fn hold_dl_sys(&self, cat: EsCategory, configured_audio_rate: i32) -> Arc<DecklinkSys> {
        let mut guard = self.sys.lock().expect("decklink registry mutex poisoned");
        if let Some(existing) = guard.as_ref().cloned() {
            {
                let mut inner = existing.inner.lock().expect("decklink sys mutex poisoned");
                inner.users = inner.users.saturating_add(1);
            }
            if cat == EsCategory::Video {
                loop {
                    let is_video_active = existing
                        .inner
                        .lock()
                        .expect("decklink sys mutex poisoned")
                        .b_videomodule;
                    if !is_video_active {
                        break;
                    }
                    guard = self
                        .cond_video
                        .wait(guard)
                        .expect("decklink registry condvar poisoned");
                }
            }
            return existing;
        }

        let created = Arc::new(DecklinkSys::new(cat, configured_audio_rate));
        *guard = Some(Arc::clone(&created));
        created
    }

    /// Releases a reference to `decklink_sys_t` (`ReleaseDLSys`).
    pub fn release_dl_sys(&self, cat: EsCategory) {
        let mut guard = self.sys.lock().expect("decklink registry mutex poisoned");
        let Some(existing) = guard.as_ref().cloned() else {
            return;
        };

        let destroy = {
            let mut inner = existing.inner.lock().expect("decklink sys mutex poisoned");
            inner.users = inner.users.saturating_sub(1);
            if inner.users == 0 {
                if let Some(mut output) = inner.output.take() {
                    let _ = output.stop_scheduled_playback(0, 0);
                    let _ = output.disable_video_output();
                    let _ = output.disable_audio_output();
                }
                inner.video.pic_nosignal = None;
                true
            } else {
                if cat == EsCategory::Video {
                    inner.b_videomodule = false;
                    inner.b_recycling = true;
                    self.cond_video.notify_one();
                }
                false
            }
        };

        if destroy {
            *guard = None;
        }
    }
}

/// Converts `VlcTick` into DeckLink `BMDTimeValue` at `timescale` (`samples_from_vlc_tick`).
pub const fn samples_from_vlc_tick(tick: VlcTick, timescale: BmdTimeScale) -> BmdTimeValue {
    if timescale <= 0 {
        return 0;
    }
    ((tick as i128 * timescale as i128) / CLOCK_FREQ as i128) as BmdTimeValue
}

/// Converts sample count at `rate` Hz into `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: u32, rate: i32) -> VlcTick {
    if rate <= 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
}

/// Selects the DeckLink video connection matching configuration and capability bitmask (`getVConn`).
pub fn get_vconn(configured: Option<&str>, mask: u32) -> BmdVideoConnection {
    if let Some(name) = configured {
        for (idx, &candidate) in VIDEO_CONNS.iter().enumerate() {
            if name == candidate && (mask & BMD_VIDEO_CONNS[idx].bits()) != 0 {
                return BMD_VIDEO_CONNS[idx];
            }
        }
        BmdVideoConnection::Unspecified
    } else if mask == 0 {
        BmdVideoConnection::Sdi
    } else {
        let iconn = mask.trailing_zeros();
        if iconn != 0 {
            BmdVideoConnection::from_bits(1u32 << iconn)
        } else {
            BmdVideoConnection::Sdi
        }
    }
}

/// Opens and configures the DeckLink card (`OpenDecklink`).
pub fn open_decklink(
    sys: &DecklinkSys,
    driver: &mut dyn DecklinkDriver,
    cfg: &DecklinkConfig,
    source_fmt: &VideoFormat,
    now: VlcTick,
    wait_timeout: Option<Duration>,
) -> VlcResult<VideoFormat> {
    let mut inner = sys.inner.lock().expect("decklink sys mutex poisoned");

    while inner.i_rate == -1 {
        if let Some(timeout) = wait_timeout {
            let (next_guard, wait_res) = sys
                .cond
                .wait_timeout(inner, timeout)
                .expect("decklink condvar poisoned");
            inner = next_guard;
            if wait_res.timed_out() && inner.i_rate == -1 {
                return Err(VlcError::Timeout);
            }
        } else {
            inner = sys.cond.wait(inner).expect("decklink condvar poisoned");
        }
    }

    let wanted_mode = match cfg.mode.as_deref() {
        Some(m) if !m.is_empty() => BmdDisplayMode::parse_mode_str(m)?,
        _ => BmdDisplayMode::UNKNOWN,
    };

    if cfg.card_index < 0 {
        return Err(VlcError::InvalidArg(format!(
            "Invalid card index {}",
            cfg.card_index
        )));
    }

    let mut card = driver.open_card(cfg.card_index as usize)?;
    let _model_name = card.model_name()?;
    let conn_mask = card.video_output_connections_mask()?;

    let mut output = card.open_output()?;
    let vconn = get_vconn(cfg.video_connection.as_deref(), conn_mask);
    if vconn == BmdVideoConnection::Unspecified {
        return Err(VlcError::Generic("Invalid video connection specified".into()));
    }
    card.set_video_output_connection(vconn)?;

    let display_mode = card
        .match_display_mode(source_fmt, wanted_mode)
        .ok_or_else(|| VlcError::Generic("Could not negotiate a compatible display mode".into()))?;

    let mode_id = display_mode.mode;
    let pixel_format = if inner.video.tenbits {
        BmdPixelFormat::Format10BitYuv
    } else {
        BmdPixelFormat::Format8BitYuv
    };

    let flags = if mode_id == BmdDisplayMode::NTSC
        || mode_id == BmdDisplayMode::NTSC2398
        || mode_id == BmdDisplayMode::PAL
    {
        BmdVideoOutputFlags::Vitc
    } else {
        BmdVideoOutputFlags::Vanc
    };

    let supported = output.does_support_video_mode(vconn, mode_id, pixel_format)?;
    if !supported {
        return Err(VlcError::Unsupported("Video mode not supported".into()));
    }

    if display_mode.width <= 0 || (display_mode.width & 1) != 0 {
        return Err(VlcError::InvalidArg("Unknown video mode specified.".into()));
    }

    inner.frameduration = display_mode.frame_duration;
    inner.timescale = display_mode.time_scale;
    if inner.timescale <= 0 {
        return Err(VlcError::InvalidArg("Invalid display mode timescale".into()));
    }

    output.enable_video_output(mode_id, flags)?;

    let mut out_fmt = source_fmt.clone();
    out_fmt.width = display_mode.width as u32;
    out_fmt.visible_width = display_mode.width as u32;
    out_fmt.height = display_mode.height as u32;
    out_fmt.visible_height = display_mode.height as u32;
    out_fmt.x_offset = 0;
    out_fmt.y_offset = 0;
    out_fmt.sar_num = 0;
    out_fmt.sar_den = 0;
    out_fmt.chroma = if inner.video.tenbits {
        VLC_CODEC_I422_10L
    } else {
        VLC_CODEC_UYVY
    };
    out_fmt.frame_rate = inner.frameduration as u32;
    out_fmt.frame_rate_base = inner.timescale as u32;

    if inner.i_rate > 0 {
        output.enable_audio_output(
            inner.i_rate as u32,
            BmdAudioSampleType::Int16Bit,
            2,
            true,
        )?;
    }

    let start_samples = samples_from_vlc_tick(now, inner.timescale);
    output.start_scheduled_playback(start_samples, inner.timescale, 1.0)?;

    inner.output = Some(output);
    Ok(out_fmt)
}

/// Outcome returned by `prepare_video`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PrepareVideoOutcome {
    pub nosignal_triggered: bool,
    pub scheduled_date: VlcTick,
    pub frame_duration_ticks: VlcTick,
    pub offset_after: VlcTick,
}

/// Fills a picture with black (`0x00` Y, `0x200` 10-bit or `0x80` 8-bit chroma) on signal loss.
pub fn blackout_picture(picture: &mut Picture, tenbits: bool) {
    if tenbits {
        if let Some(y) = picture.planes.first_mut() {
            let len = (y.lines * y.pitch).min(y.pixels.len());
            y.pixels[..len].fill(0x00);
        }
        let neutral = 0x0200u16.to_ne_bytes();
        for plane in picture.planes.iter_mut().skip(1) {
            let len = (plane.lines * plane.pitch).min(plane.pixels.len());
            for chunk in plane.pixels[..len].chunks_exact_mut(2) {
                chunk.copy_from_slice(&neutral);
            }
        }
    } else if let Some(p0) = picture.planes.first_mut() {
        let len = (p0.lines * p0.pitch).min(p0.pixels.len());
        for pair in p0.pixels[..len].chunks_exact_mut(2) {
            pair[0] = 0x80;
            pair[1] = 0x00;
        }
    }
}

/// Prepares and schedules a video frame (`PrepareVideo`).
pub fn prepare_video(
    sys: &DecklinkSys,
    fmt: &VideoFormat,
    picture: Option<&mut Picture>,
    mut date: VlcTick,
    now: VlcTick,
) -> VlcResult<Option<PrepareVideoOutcome>> {
    let Some(pic) = picture else {
        return Ok(None);
    };

    let mut guard = sys.inner.lock().expect("decklink sys mutex poisoned");
    let inner = &mut *guard;

    let mut nosignal_triggered = false;
    let active_pic: &Picture = if now - date > vlc_tick_from_sec(inner.video.nosignal_delay as i64) {
        nosignal_triggered = true;
        date = now;
        if let Some(ref fallback) = inner.video.pic_nosignal {
            fallback
        } else {
            blackout_picture(pic, inner.video.tenbits);
            pic
        }
    } else {
        pic
    };

    let w = fmt.width as i32;
    let h = fmt.height as i32;
    let tenbits = inner.video.tenbits;
    let afd_code = inner.video.afd;
    let ar = inner.video.ar;
    let afd_line = inner.video.afd_line;
    let frameduration = inner.frameduration;
    let timescale = inner.timescale;
    let offset = inner.offset;

    let pixel_format = if tenbits {
        BmdPixelFormat::Format10BitYuv
    } else {
        BmdPixelFormat::Format8BitYuv
    };

    let output = inner
        .output
        .as_mut()
        .ok_or_else(|| VlcError::Generic("DeckLink output not initialized".into()))?;

    let mut dl_frame = output.create_video_frame(w, h, w * 3, pixel_format)?;
    let stride = dl_frame.row_bytes.max(0) as usize;

    if tenbits {
        let mut vanc = output.create_ancillary_data(pixel_format)?;
        let line_buf = vanc.get_buffer_for_vbi_line_mut(afd_line)?;
        let afd = SdiAfd::new(afd_code, ar);
        afd.fill_buffer(line_buf);
        SdiV210::convert_picture(active_pic, stride, dl_frame.bytes_mut())?;
        dl_frame.set_ancillary_data(vanc)?;
    } else if let Some(p0) = active_pic.planes.first() {
        let row_copy = (w.max(0) as usize) * 2;
        let frame_bytes = dl_frame.bytes_mut();
        for y in 0..(h.max(0) as usize) {
            let dst_off = stride * y;
            let src_off = p0.pitch * y;
            if dst_off + row_copy <= frame_bytes.len() && src_off + row_copy <= p0.pixels.len() {
                frame_bytes[dst_off..dst_off + row_copy]
                    .copy_from_slice(&p0.pixels[src_off..src_off + row_copy]);
            }
        }
    }

    if timescale <= 0 {
        return Err(VlcError::InvalidArg("Invalid timescale".into()));
    }
    let length = ((frameduration as i128 * CLOCK_FREQ as i128) / timescale as i128) as VlcTick;
    let scheduled_date = date - offset;

    output.schedule_video_frame(dl_frame, scheduled_date, length, CLOCK_FREQ)?;

    let adj_now = now - offset;
    let (decklink_now, _speed) = output.get_scheduled_stream_time(CLOCK_FREQ)?;
    if (adj_now - decklink_now) > CLOCK_DRIFT_THRESHOLD_TICKS {
        inner.offset += CLOCK_DRIFT_STEP_TICKS;
    }

    Ok(Some(PrepareVideoOutcome {
        nosignal_triggered,
        scheduled_date,
        frame_duration_ticks: length,
        offset_after: inner.offset,
    }))
}

/// Video display handle returned by `open_video`.
pub struct DecklinkVideoHandle {
    pub sys: Arc<DecklinkSys>,
    pub format: VideoFormat,
}

/// Opens the DeckLink video output module (`OpenVideo`).
pub fn open_video<F>(
    registry: &DecklinkRegistry,
    driver: &mut dyn DecklinkDriver,
    cfg: &DecklinkConfig,
    source_fmt: &VideoFormat,
    now: VlcTick,
    wait_timeout: Option<Duration>,
    nosignal_loader: Option<F>,
) -> VlcResult<DecklinkVideoHandle>
where
    F: FnOnce(&str, &VideoFormat) -> Option<Picture>,
{
    let sys = registry.hold_dl_sys(EsCategory::Video, cfg.audio_rate);

    let b_init = {
        let inner = sys.inner.lock().expect("decklink sys mutex poisoned");
        !inner.b_recycling
    };

    let format = if b_init {
        {
            let mut inner = sys.inner.lock().expect("decklink sys mutex poisoned");
            inner.video.tenbits = cfg.tenbits;
            inner.video.nosignal_delay = cfg.nosignal_delay;
            inner.video.afd = cfg.afd;
            inner.video.ar = cfg.ar;
            inner.video.afd_line = cfg.afd_line;
            inner.video.pic_nosignal = None;
        }

        let fmt = match open_decklink(&sys, driver, cfg, source_fmt, now, wait_timeout) {
            Ok(fmt) => fmt,
            Err(e) => {
                registry.release_dl_sys(EsCategory::Video);
                return Err(e);
            }
        };

        if let (Some(path), Some(loader)) = (cfg.nosignal_image.as_deref(), nosignal_loader) {
            if let Some(pic) = loader(path, &fmt) {
                let mut inner = sys.inner.lock().expect("decklink sys mutex poisoned");
                inner.video.pic_nosignal = Some(pic);
            }
        }
        fmt
    } else {
        source_fmt.clone()
    };

    Ok(DecklinkVideoHandle { sys, format })
}

/// Closes the DeckLink video output module (`CloseVideo`).
pub fn close_video(registry: &DecklinkRegistry, _handle: DecklinkVideoHandle) {
    registry.release_dl_sys(EsCategory::Video);
}

/// Resets any pending drain timer (`DrainReset`).
pub fn drain_reset(sys: &DecklinkSys) {
    let mut inner = sys.inner.lock().expect("decklink sys mutex poisoned");
    inner.drain_timer = DrainTimerState::default();
}

/// Flushes buffered audio samples (`Flush`).
pub fn flush_audio(sys: &DecklinkSys) -> VlcResult<()> {
    let mut inner = sys.inner.lock().expect("decklink sys mutex poisoned");
    inner.drain_timer = DrainTimerState::default();
    let Some(output) = inner.output.as_mut() else {
        return Ok(());
    };
    output.flush_buffered_audio_samples()
}

/// Drain status returned by `drain_audio`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DrainAction {
    NoOutput,
    DrainedImmediately,
    TimerArmed { delay: VlcTick },
}

/// Drains buffered audio samples or arms a drain notification delay (`Drain`).
pub fn drain_audio(sys: &DecklinkSys) -> VlcResult<DrainAction> {
    let mut inner = sys.inner.lock().expect("decklink sys mutex poisoned");
    let Some(output) = inner.output.as_ref() else {
        return Ok(DrainAction::NoOutput);
    };

    let samples = output.get_buffered_audio_sample_frame_count()?;
    if samples == 0 {
        return Ok(DrainAction::DrainedImmediately);
    }

    let delay = vlc_tick_from_samples(samples, inner.i_rate);
    inner.drain_timer = DrainTimerState {
        armed: true,
        fire_after: Some(delay),
    };
    Ok(DrainAction::TimerArmed { delay })
}

/// Negotiates audio sample format (`Start`).
pub fn start_audio(sys: &DecklinkSys, fmt: &mut AudioSampleFormat) -> VlcResult<()> {
    let inner = sys.inner.lock().expect("decklink sys mutex poisoned");
    if inner.i_rate == 0 {
        return Err(VlcError::Generic("DeckLink audio output is disabled".into()));
    }
    fmt.format = VLC_CODEC_S16N;
    fmt.channels = 2;
    fmt.physical_channels = AOUT_CHANS_STEREO;
    fmt.channel_type = AudioChannelType::Bitmap;
    fmt.rate = inner.i_rate as u32;
    fmt.bits_per_sample = 16;
    fmt.block_align = fmt.channels * fmt.bits_per_sample / 8;
    fmt.frame_length = FRAME_SIZE;
    Ok(())
}

/// Schedules a block of 16-bit stereo audio samples (`PlayAudio`).
pub fn play_audio(
    sys: &DecklinkSys,
    audio: &mut VlcFrame,
    system_pts: VlcTick,
) -> VlcResult<u32> {
    let mut inner = sys.inner.lock().expect("decklink sys mutex poisoned");
    if audio.pts != VLC_TICK_INVALID {
        audio.pts -= inner.offset;
    }
    let Some(output) = inner.output.as_mut() else {
        return Ok(0);
    };

    let sample_frame_count = (audio.data.len() / (2 * 2)) as u32;
    output.schedule_audio_samples(&audio.data, sample_frame_count, system_pts, CLOCK_FREQ)
}

/// Audio output handle returned by `open_audio`.
pub struct DecklinkAudioHandle {
    pub sys: Arc<DecklinkSys>,
}

/// Opens the DeckLink audio output module (`OpenAudio`) and wakes waiting video init.
pub fn open_audio(registry: &DecklinkRegistry, cfg: &DecklinkConfig) -> DecklinkAudioHandle {
    let sys = registry.hold_dl_sys(EsCategory::Audio, cfg.audio_rate);
    {
        let mut inner = sys.inner.lock().expect("decklink sys mutex poisoned");
        inner.i_rate = cfg.audio_rate;
        inner.drain_timer = DrainTimerState::default();
        sys.cond.notify_all();
    }
    DecklinkAudioHandle { sys }
}

/// Closes the DeckLink audio output module (`CloseAudio`).
pub fn close_audio(registry: &DecklinkRegistry, handle: DecklinkAudioHandle) {
    {
        let _guard = handle.sys.inner.lock().expect("decklink sys mutex poisoned");
    }
    registry.release_dl_sys(EsCategory::Audio);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockOutput {
        supported: bool,
        buffered_audio_frames: u32,
        stream_time: BmdTimeValue,
        scheduled_video_count: usize,
        last_video_date: Option<BmdTimeValue>,
        last_video_len: Option<BmdTimeValue>,
        last_frame_bytes: Vec<u8>,
        last_has_vanc: bool,
        flushed: bool,
    }

    impl MockOutput {
        fn new() -> Self {
            Self {
                supported: true,
                buffered_audio_frames: 0,
                stream_time: 0,
                scheduled_video_count: 0,
                last_video_date: None,
                last_video_len: None,
                last_frame_bytes: Vec::new(),
                last_has_vanc: false,
                flushed: false,
            }
        }
    }

    impl DecklinkOutput for MockOutput {
        fn does_support_video_mode(
            &self,
            _connection: BmdVideoConnection,
            _mode: BmdDisplayMode,
            _pixel_format: BmdPixelFormat,
        ) -> VlcResult<bool> {
            Ok(self.supported)
        }

        fn enable_video_output(
            &mut self,
            _mode: BmdDisplayMode,
            _flags: BmdVideoOutputFlags,
        ) -> VlcResult<()> {
            Ok(())
        }

        fn disable_video_output(&mut self) -> VlcResult<()> {
            Ok(())
        }

        fn enable_audio_output(
            &mut self,
            _sample_rate: u32,
            _sample_type: BmdAudioSampleType,
            _channel_count: u32,
            _timestamped: bool,
        ) -> VlcResult<()> {
            Ok(())
        }

        fn disable_audio_output(&mut self) -> VlcResult<()> {
            Ok(())
        }

        fn start_scheduled_playback(
            &mut self,
            _playback_start_time: BmdTimeValue,
            _time_scale: BmdTimeScale,
            _playback_speed: f64,
        ) -> VlcResult<()> {
            Ok(())
        }

        fn stop_scheduled_playback(
            &mut self,
            _stop_playback_at_time: BmdTimeValue,
            _time_scale: BmdTimeScale,
        ) -> VlcResult<()> {
            Ok(())
        }

        fn create_video_frame(
            &mut self,
            width: i32,
            height: i32,
            row_bytes: i32,
            pixel_format: BmdPixelFormat,
        ) -> VlcResult<DecklinkVideoFrame> {
            Ok(DecklinkVideoFrame::new(width, height, row_bytes, pixel_format))
        }

        fn create_ancillary_data(
            &mut self,
            pixel_format: BmdPixelFormat,
        ) -> VlcResult<DecklinkAncillaryData> {
            Ok(DecklinkAncillaryData::new(pixel_format, 256))
        }

        fn schedule_video_frame(
            &mut self,
            frame: DecklinkVideoFrame,
            display_time: BmdTimeValue,
            display_duration: BmdTimeValue,
            _time_scale: BmdTimeScale,
        ) -> VlcResult<()> {
            self.scheduled_video_count += 1;
            self.last_video_date = Some(display_time);
            self.last_video_len = Some(display_duration);
            self.last_has_vanc = frame.ancillary.is_some();
            self.last_frame_bytes = frame.bytes;
            Ok(())
        }

        fn get_scheduled_stream_time(
            &self,
            _time_scale: BmdTimeScale,
        ) -> VlcResult<(BmdTimeValue, f64)> {
            Ok((self.stream_time, 1.0))
        }

        fn flush_buffered_audio_samples(&mut self) -> VlcResult<()> {
            self.flushed = true;
            self.buffered_audio_frames = 0;
            Ok(())
        }

        fn get_buffered_audio_sample_frame_count(&self) -> VlcResult<u32> {
            Ok(self.buffered_audio_frames)
        }

        fn schedule_audio_samples(
            &mut self,
            _data: &[u8],
            sample_frame_count: u32,
            _stream_time: BmdTimeValue,
            _time_scale: BmdTimeScale,
        ) -> VlcResult<u32> {
            self.buffered_audio_frames += sample_frame_count;
            Ok(sample_frame_count)
        }
    }

    struct MockCard {
        conn_mask: u32,
        selected_conn: Option<BmdVideoConnection>,
        display_mode: DecklinkDisplayMode,
        buffered_audio: u32,
        stream_time: BmdTimeValue,
    }

    impl DecklinkCard for MockCard {
        fn model_name(&self) -> VlcResult<String> {
            Ok("DeckLink SDI 4K (Mock)".to_string())
        }

        fn video_output_connections_mask(&self) -> VlcResult<u32> {
            Ok(self.conn_mask)
        }

        fn set_video_output_connection(&mut self, conn: BmdVideoConnection) -> VlcResult<()> {
            self.selected_conn = Some(conn);
            Ok(())
        }

        fn match_display_mode(
            &self,
            _source_fmt: &VideoFormat,
            wanted_mode: BmdDisplayMode,
        ) -> Option<DecklinkDisplayMode> {
            if wanted_mode == BmdDisplayMode::UNKNOWN || wanted_mode == self.display_mode.mode {
                Some(self.display_mode)
            } else {
                None
            }
        }

        fn open_output(&mut self) -> VlcResult<Box<dyn DecklinkOutput>> {
            let mut out = MockOutput::new();
            out.buffered_audio_frames = self.buffered_audio;
            out.stream_time = self.stream_time;
            Ok(Box::new(out))
        }
    }

    struct MockDriver {
        conn_mask: u32,
        display_mode: DecklinkDisplayMode,
        stream_time: BmdTimeValue,
    }

    impl DecklinkDriver for MockDriver {
        fn open_card(&mut self, card_index: usize) -> VlcResult<Box<dyn DecklinkCard>> {
            if card_index != 0 {
                return Err(VlcError::NotFound(format!("Card {card_index} not found")));
            }
            Ok(Box::new(MockCard {
                conn_mask: self.conn_mask,
                selected_conn: None,
                display_mode: self.display_mode,
                buffered_audio: 4800,
                stream_time: self.stream_time,
            }))
        }
    }

    #[test]
    fn test_video_connection_and_mode_parsing() {
        let mask = BmdVideoConnection::Sdi.bits() | BmdVideoConnection::Hdmi.bits();
        assert_eq!(get_vconn(Some("hdmi"), mask), BmdVideoConnection::Hdmi);
        assert_eq!(get_vconn(Some("component"), mask), BmdVideoConnection::Unspecified);
        assert_eq!(get_vconn(None, BmdVideoConnection::Hdmi.bits()), BmdVideoConnection::Hdmi);
        assert_eq!(get_vconn(None, mask), BmdVideoConnection::Sdi);

        let parsed = BmdDisplayMode::parse_mode_str("ntsc").unwrap();
        assert_eq!(parsed, BmdDisplayMode::NTSC);
        assert_eq!(parsed.as_fourcc_str(), "ntsc");
        assert!(BmdDisplayMode::parse_mode_str("1080p").is_err());
    }

    #[test]
    fn test_open_audio_video_start_and_drain() {
        let registry = DecklinkRegistry::new();
        let cfg = DecklinkConfig {
            tenbits: false,
            audio_rate: 48_000,
            mode: Some("ntsc".into()),
            ..DecklinkConfig::default()
        };
        let mut driver = MockDriver {
            conn_mask: BmdVideoConnection::Sdi.bits(),
            display_mode: DecklinkDisplayMode {
                mode: BmdDisplayMode::NTSC,
                width: 720,
                height: 486,
                frame_duration: 1001,
                time_scale: 30_000,
            },
            stream_time: 1_000_000,
        };
        let src_fmt = VideoFormat {
            width: 720,
            height: 486,
            ..VideoFormat::default()
        };

        let aout = open_audio(&registry, &cfg);
        let mut afmt = AudioSampleFormat::default();
        start_audio(&aout.sys, &mut afmt).unwrap();
        assert_eq!(afmt.format, VLC_CODEC_S16N);
        assert_eq!(afmt.channels, 2);
        assert_eq!(afmt.physical_channels, AOUT_CHANS_STEREO);
        assert_eq!(afmt.rate, 48_000);
        assert_eq!(afmt.block_align, 4);
        assert_eq!(afmt.frame_length, FRAME_SIZE);

        let vout = open_video(
            &registry,
            &mut driver,
            &cfg,
            &src_fmt,
            1_000_000,
            Some(Duration::from_millis(5)),
            None::<fn(&str, &VideoFormat) -> Option<Picture>>,
        )
        .unwrap();
        assert_eq!(vout.format.chroma, VLC_CODEC_UYVY);
        assert_eq!(vout.format.width, 720);
        assert_eq!(vout.format.height, 486);

        let drain_res = drain_audio(&aout.sys).unwrap();
        assert_eq!(
            drain_res,
            DrainAction::TimerArmed {
                delay: vlc_tick_from_samples(4800, 48_000)
            }
        );

        flush_audio(&aout.sys).unwrap();
        assert_eq!(drain_audio(&aout.sys).unwrap(), DrainAction::DrainedImmediately);

        close_video(&registry, vout);
        close_audio(&registry, aout);
    }

    #[test]
    fn test_prepare_video_nosignal_blackout_and_drift_compensation() {
        let registry = DecklinkRegistry::new();
        let cfg = DecklinkConfig {
            tenbits: false,
            nosignal_delay: 5,
            audio_rate: 0, // audio disabled
            ..DecklinkConfig::default()
        };
        let mut driver = MockDriver {
            conn_mask: BmdVideoConnection::Sdi.bits(),
            display_mode: DecklinkDisplayMode {
                mode: BmdDisplayMode::PAL,
                width: 8,
                height: 2,
                frame_duration: 1,
                time_scale: 25,
            },
            stream_time: 1_000_000,
        };
        let src_fmt = VideoFormat {
            width: 8,
            height: 2,
            ..VideoFormat::default()
        };

        let vout = open_video(
            &registry,
            &mut driver,
            &cfg,
            &src_fmt,
            1_000_000,
            Some(Duration::from_millis(1)),
            None::<fn(&str, &VideoFormat) -> Option<Picture>>,
        )
        .unwrap();

        let mut pic = Picture {
            format: vout.format.clone(),
            planes: vec![PicturePlane {
                lines: 2,
                pitch: 16,
                pixels: vec![0xAA; 32],
            }],
        };

        // 7 seconds stale (> 5s nosignal_delay), and now - decklink_now = 6_000_000 > 400_000
        let outcome = prepare_video(&vout.sys, &vout.format, Some(&mut pic), 1_000_000, 7_000_000)
            .unwrap()
            .unwrap();
        assert!(outcome.nosignal_triggered);
        assert_eq!(outcome.scheduled_date, 7_000_000);
        assert_eq!(outcome.frame_duration_ticks, 40_000);
        assert_eq!(outcome.offset_after, CLOCK_DRIFT_STEP_TICKS);
        assert_eq!(&pic.planes[0].pixels[0..4], &[0x80, 0x00, 0x80, 0x00]);

        close_video(&registry, vout);
    }

    #[test]
    fn test_tenbit_afd_and_v210_prepare_video() {
        let registry = DecklinkRegistry::new();
        let cfg = DecklinkConfig {
            tenbits: true,
            afd: 8,
            ar: 1,
            afd_line: 16,
            audio_rate: 0,
            ..DecklinkConfig::default()
        };
        let mut driver = MockDriver {
            conn_mask: BmdVideoConnection::Sdi.bits(),
            display_mode: DecklinkDisplayMode {
                mode: BmdDisplayMode::PAL,
                width: 6,
                height: 2,
                frame_duration: 1,
                time_scale: 25,
            },
            stream_time: 1_000_000,
        };
        let src_fmt = VideoFormat {
            width: 6,
            height: 2,
            ..VideoFormat::default()
        };

        let vout = open_video(
            &registry,
            &mut driver,
            &cfg,
            &src_fmt,
            1_000_000,
            Some(Duration::from_millis(1)),
            None::<fn(&str, &VideoFormat) -> Option<Picture>>,
        )
        .unwrap();
        assert_eq!(vout.format.chroma, VLC_CODEC_I422_10L);

        let mut pic = Picture {
            format: vout.format.clone(),
            planes: vec![
                PicturePlane {
                    lines: 2,
                    pitch: 12,
                    pixels: vec![0xFF; 24],
                },
                PicturePlane {
                    lines: 2,
                    pitch: 6,
                    pixels: vec![0xFF; 12],
                },
                PicturePlane {
                    lines: 2,
                    pitch: 6,
                    pixels: vec![0xFF; 12],
                },
            ],
        };

        let outcome = prepare_video(&vout.sys, &vout.format, Some(&mut pic), 1_200_000, 1_200_000)
            .unwrap()
            .unwrap();
        assert!(!outcome.nosignal_triggered);
        assert_eq!(outcome.frame_duration_ticks, 40_000);

        close_video(&registry, vout);
    }
}
