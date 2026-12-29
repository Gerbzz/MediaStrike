//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/karaoke.c`.
//!
//! Upstream provenance:
//! - File: `modules/audio_filter/karaoke.c`
//! - Copyright © 2011 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements VLC's simple karaoke audio filter with two modes:
//! 1. **Guides mode** (`OpenGuides` / `ProcessGuides` / `CloseGuides`): for streams flagged
//!    with `AOUT_CHANMODE_KARAOKE` that carry extra channels beyond stereo + LFE, downmixes
//!    to stereo while selectively mixing the center guide melody and surround guide vocal
//!    channels at `GUIDE_GAIN` (`1 / sqrt(2)`).
//! 2. **Stereo voice removal mode** (`Open` / `Process`): for standard 2-channel stereo
//!    streams, attenuates center-panned vocals by outputting `(L - R) * GUIDE_GAIN` on both
//!    channels.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::prelude::*;

/// Short display name from `set_shortname("Karaoke")`.
pub const MODULE_SHORTNAME: &str = "Karaoke";
/// Description from `set_description("Simple Karaoke filter")`.
pub const MODULE_DESCRIPTION: &str = "Simple Karaoke filter";

/// Configuration variable name for keeping the guide melody channel.
pub const CFG_GUIDE_MELODY: &str = "karaoke-guide-melody";
/// Configuration variable name for keeping the guide vocal channels.
pub const CFG_GUIDE_VOCAL: &str = "karaoke-guide-vocal";

/// Default value for `karaoke-guide-melody`.
pub const DEFAULT_GUIDE_MELODY: bool = true;
/// Default value for `karaoke-guide-vocal`.
pub const DEFAULT_GUIDE_VOCAL: bool = false;

/// Option label for guide melody (`MELODY_TEXT`).
pub const MELODY_TEXT: &str = "Guide melody";
/// Option long help text for guide melody (`MELODY_LONGTEXT`).
pub const MELODY_LONGTEXT: &str =
    "Keep the guide melody of karaoke streams that carry it on a channel of its own.";

/// Option label for guide vocal (`VOCAL_TEXT`).
pub const VOCAL_TEXT: &str = "Guide vocal";
/// Option long help text for guide vocal (`VOCAL_LONGTEXT`).
pub const VOCAL_LONGTEXT: &str =
    "Keep the guide vocals of karaoke streams that carry them on channels of their own.";

/// Attenuation / mixing factor `1 / sqrt(2)` (`GUIDE_GAIN`).
pub const GUIDE_GAIN: f32 = 0.70710678;

/// Maximum number of mapped physical audio channels (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;

/// Physical channel bitmasks from `include/vlc_es.h`.
pub const AOUT_CHAN_CENTER: u32 = 1 << 0;
pub const AOUT_CHAN_LEFT: u32 = 1 << 1;
pub const AOUT_CHAN_RIGHT: u32 = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u32 = 1 << 3;
pub const AOUT_CHAN_REARCENTER: u32 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u32 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u32 = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u32 = 1 << 7;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 1 << 8;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: u32 = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u32 = 1 << 11;
pub const AOUT_CHAN_LFE: u32 = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u32 = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u32 = 1 << 14;

/// Stereo physical channel mask (`AOUT_CHANS_STEREO`).
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;

/// Karaoke channel mode flag (`AOUT_CHANMODE_KARAOKE` from ATSC A/52 Annex C).
pub const AOUT_CHANMODE_KARAOKE: u16 = 0x8;

/// Little-endian 32-bit float audio FourCC (`VLC_CODEC_F32L`).
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
/// Big-endian 32-bit float audio FourCC (`VLC_CODEC_F32B`).
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// Native-endian 32-bit float audio FourCC (`VLC_CODEC_FL32`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
/// Native-endian 32-bit float audio FourCC (`VLC_CODEC_FL32`).
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

/// VLC's canonical WG4 channel ordering (`pi_vlc_chan_order_wg4` in `include/vlc_aout.h`).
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

/// Audio sample format subset used by the karaoke filter (`audio_format_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KaraokeAudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub chan_mode: u16,
    pub channels: u8,
}

impl Default for KaraokeAudioFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: AOUT_CHANS_STEREO,
            chan_mode: 0,
            channels: 2,
        }
    }
}

impl KaraokeAudioFormat {
    /// Updates derived `channels` count from `physical_channels` (`aout_FormatPrepare`).
    pub fn prepare(&mut self) {
        if self.physical_channels != 0 {
            self.channels = self.physical_channels.count_ones() as u8;
        }
    }
}

/// Shared atomic runtime controls for guide melody and guide vocal channels.
#[derive(Debug)]
pub struct KaraokeGuideControls {
    melody: AtomicBool,
    vocal: AtomicBool,
}

impl Default for KaraokeGuideControls {
    fn default() -> Self {
        Self::new(DEFAULT_GUIDE_MELODY, DEFAULT_GUIDE_VOCAL)
    }
}

impl KaraokeGuideControls {
    /// Creates a new control state initialized with the given melody/vocal enable flags.
    pub fn new(melody: bool, vocal: bool) -> Self {
        Self {
            melody: AtomicBool::new(melody),
            vocal: AtomicBool::new(vocal),
        }
    }

    /// Returns whether the guide melody channel is enabled.
    pub fn melody(&self) -> bool {
        self.melody.load(Ordering::Relaxed)
    }

    /// Updates whether the guide melody channel is enabled.
    pub fn set_melody(&self, enabled: bool) {
        self.melody.store(enabled, Ordering::Relaxed);
    }

    /// Returns whether guide vocal channels are enabled.
    pub fn vocal(&self) -> bool {
        self.vocal.load(Ordering::Relaxed)
    }

    /// Updates whether guide vocal channels are enabled.
    pub fn set_vocal(&self, enabled: bool) {
        self.vocal.store(enabled, Ordering::Relaxed);
    }

    /// Applies a VLC variable callback update (`GuideCallback`).
    pub fn guide_callback(&self, var_name: &str, cur: &VlcValue) -> VlcResult<()> {
        let enabled = match *cur {
            VlcValue::Bool(b) => b,
            _ => return Err(VlcError::BadVar),
        };
        match var_name {
            CFG_GUIDE_MELODY => {
                self.set_melody(enabled);
                Ok(())
            }
            CFG_GUIDE_VOCAL => {
                self.set_vocal(enabled);
                Ok(())
            }
            _ => Err(VlcError::NoVar),
        }
    }
}

/// Internal downmix matrix state for karaoke guide-channel processing (`filter_sys_t`).
#[derive(Debug, Clone)]
pub struct GuidesState {
    pub channels: usize,
    pub melody_index: Option<usize>,
    pub vocals: usize,
    pub vocal_index: [usize; AOUT_CHAN_MAX],
    pub left: [f32; AOUT_CHAN_MAX],
    pub right: [f32; AOUT_CHAN_MAX],
}

impl GuidesState {
    /// Initializes channel routing tables from `physical_channels` (`OpenGuides`).
    fn from_channel_mask(mask: u32) -> VlcResult<Self> {
        if (mask & AOUT_CHANS_STEREO) != AOUT_CHANS_STEREO {
            return Err(VlcError::Generic(
                "karaoke guides require stereo front channels".to_string(),
            ));
        }

        let mut state = Self {
            channels: 0,
            melody_index: None,
            vocals: 0,
            vocal_index: [0; AOUT_CHAN_MAX],
            left: [0.0; AOUT_CHAN_MAX],
            right: [0.0; AOUT_CHAN_MAX],
        };

        for &chan in &PI_VLC_CHAN_ORDER_WG4 {
            if (mask & chan) == 0 {
                continue;
            }
            let c = state.channels;
            state.channels += 1;
            state.left[c] = if chan == AOUT_CHAN_LEFT { 1.0 } else { 0.0 };
            state.right[c] = if chan == AOUT_CHAN_RIGHT { 1.0 } else { 0.0 };

            if chan == AOUT_CHAN_CENTER {
                state.melody_index = Some(c);
            } else if chan != AOUT_CHAN_LEFT && chan != AOUT_CHAN_RIGHT && chan != AOUT_CHAN_LFE {
                state.vocal_index[state.vocals] = c;
                state.vocals += 1;
            }
        }

        Ok(state)
    }

    /// Processes interleaved `f32` samples in place, writing downmixed stereo pairs (`ProcessGuides`).
    fn process_in_place(
        &mut self,
        samples: &mut [f32],
        nb_samples: usize,
        melody_enabled: bool,
        vocal_enabled: bool,
    ) -> VlcResult<usize> {
        let required = nb_samples.checked_mul(self.channels).ok_or_else(|| {
            VlcError::InvalidArg("sample count overflow in karaoke guides".to_string())
        })?;
        if samples.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "karaoke guides expected at least {required} samples, got {}",
                samples.len()
            )));
        }
        if self.channels < 2 {
            return Err(VlcError::InvalidArg(
                "karaoke guides require at least 2 input channels".to_string(),
            ));
        }

        let melody = if melody_enabled { GUIDE_GAIN } else { 0.0 };
        let vocal = if vocal_enabled { GUIDE_GAIN } else { 0.0 };

        if let Some(idx) = self.melody_index {
            self.left[idx] = melody;
            self.right[idx] = melody;
        }
        for i in 0..self.vocals {
            let idx = self.vocal_index[i];
            self.left[idx] = vocal;
            self.right[idx] = vocal;
        }

        for frame_idx in 0..nb_samples {
            let in_base = frame_idx * self.channels;
            let mut l = 0.0_f32;
            let mut r = 0.0_f32;
            for c in 0..self.channels {
                let sample = samples[in_base + c];
                l += self.left[c] * sample;
                r += self.right[c] * sample;
            }
            let out_base = frame_idx * 2;
            samples[out_base] = l;
            samples[out_base + 1] = r;
        }

        Ok(nb_samples * 2)
    }
}

/// Active processing mode of [`KaraokeFilter`].
#[derive(Debug, Clone)]
pub enum KaraokeMode {
    /// Multichannel ATSC A/52 karaoke guide downmix (`OpenGuides` / `ProcessGuides`).
    Guides(GuidesState),
    /// Standard 2-channel stereo vocal cancellation (`Open` / `Process`).
    StereoVoiceRemoval,
}

/// Pure-Rust karaoke audio filter corresponding to VLC's `karaoke.c` module.
#[derive(Debug, Clone)]
pub struct KaraokeFilter {
    fmt_in: KaraokeAudioFormat,
    fmt_out: KaraokeAudioFormat,
    controls: Arc<KaraokeGuideControls>,
    mode: KaraokeMode,
    closed: bool,
}

impl KaraokeFilter {
    /// Opens the karaoke filter for `fmt_in` using shared guide controls (`Open` / `OpenGuides`).
    pub fn open(
        mut fmt_in: KaraokeAudioFormat,
        controls: Arc<KaraokeGuideControls>,
    ) -> VlcResult<Self> {
        if (fmt_in.chan_mode & AOUT_CHANMODE_KARAOKE) != 0
            && (fmt_in.physical_channels & !(AOUT_CHANS_STEREO | AOUT_CHAN_LFE)) != 0
        {
            let guides = GuidesState::from_channel_mask(fmt_in.physical_channels)?;
            fmt_in.format = VLC_CODEC_FL32;
            fmt_in.prepare();

            let mut fmt_out = fmt_in;
            fmt_out.physical_channels = AOUT_CHANS_STEREO;
            fmt_out.chan_mode = 0;
            fmt_out.prepare();

            return Ok(Self {
                fmt_in,
                fmt_out,
                controls,
                mode: KaraokeMode::Guides(guides),
                closed: false,
            });
        }

        if fmt_in.channels != 2 {
            return Err(VlcError::Generic("voice removal requires stereo".to_string()));
        }

        fmt_in.format = VLC_CODEC_FL32;
        fmt_in.prepare();
        let fmt_out = fmt_in;

        Ok(Self {
            fmt_in,
            fmt_out,
            controls,
            mode: KaraokeMode::StereoVoiceRemoval,
            closed: false,
        })
    }

    /// Returns the negotiated input format (`filter->fmt_in.audio`).
    pub fn fmt_in(&self) -> &KaraokeAudioFormat {
        &self.fmt_in
    }

    /// Returns the negotiated output format (`filter->fmt_out.audio`).
    pub fn fmt_out(&self) -> &KaraokeAudioFormat {
        &self.fmt_out
    }

    /// Returns the active [`KaraokeMode`].
    pub fn mode(&self) -> &KaraokeMode {
        &self.mode
    }

    /// Returns the shared guide-channel controls handle.
    pub fn controls(&self) -> &Arc<KaraokeGuideControls> {
        &self.controls
    }

    /// Returns `true` after [`Self::close`] has been called.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// Marks the filter closed (`CloseGuides`).
    pub fn close(&mut self) {
        self.closed = true;
    }

    /// Processes `nb_samples` interleaved `f32` audio frames in place, returning the
    /// number of valid output `f32` values (`nb_samples * 2`).
    pub fn process_samples(&mut self, samples: &mut [f32], nb_samples: usize) -> VlcResult<usize> {
        if self.closed {
            return Err(VlcError::InvalidArg("karaoke filter is closed".to_string()));
        }

        match &mut self.mode {
            KaraokeMode::Guides(guides) => {
                let melody = self.controls.melody();
                let vocal = self.controls.vocal();
                guides.process_in_place(samples, nb_samples, melody, vocal)
            }
            KaraokeMode::StereoVoiceRemoval => {
                let required = nb_samples.checked_mul(2).ok_or_else(|| {
                    VlcError::InvalidArg("sample count overflow in karaoke filter".to_string())
                })?;
                if samples.len() < required {
                    return Err(VlcError::InvalidArg(format!(
                        "stereo karaoke expected at least {required} samples, got {}",
                        samples.len()
                    )));
                }
                for frame in samples[..required].chunks_exact_mut(2) {
                    let s = (frame[0] - frame[1]) * GUIDE_GAIN;
                    frame[0] = s;
                    frame[1] = s;
                }
                Ok(required)
            }
        }
    }

    /// Processes an audio [`VlcFrame`] containing native-endian `f32` samples in place,
    /// truncating `frame.data` to the stereo output size (`nb_samples * 2 * sizeof(f32)`).
    pub fn process_frame(&mut self, frame: &mut VlcFrame) -> VlcResult<()> {
        if frame.data.len() % std::mem::size_of::<f32>() != 0 {
            return Err(VlcError::InvalidArg(
                "frame byte length is not a multiple of f32 size".to_string(),
            ));
        }
        let nb_samples = frame.nb_samples as usize;
        let mut samples: Vec<f32> = frame
            .data
            .chunks_exact(4)
            .map(|b| f32::from_ne_bytes([b[0], b[1], b[2], b[3]]))
            .collect();

        let out_count = self.process_samples(&mut samples, nb_samples)?;
        frame.data.clear();
        frame.data.reserve(out_count * std::mem::size_of::<f32>());
        for &s in &samples[..out_count] {
            frame.data.extend_from_slice(&s.to_ne_bytes());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn approx_eq(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn stereo_voice_removal_cancels_center_and_scales_difference() {
        let fmt = KaraokeAudioFormat {
            channels: 2,
            physical_channels: AOUT_CHANS_STEREO,
            ..Default::default()
        };
        let controls = Arc::new(KaraokeGuideControls::default());
        let mut filter = KaraokeFilter::open(fmt, controls).expect("stereo open should succeed");

        assert!(matches!(filter.mode(), KaraokeMode::StereoVoiceRemoval));
        assert_eq!(filter.fmt_in().format, VLC_CODEC_FL32);
        assert_eq!(filter.fmt_out().channels, 2);

        // Frame 0: identical L/R (center vocal) cancels to 0.
        // Frame 1: L=1.0, R=-1.0 -> (1 - (-1)) * GUIDE_GAIN = 2 * GUIDE_GAIN.
        let mut samples = [0.75_f32, 0.75_f32, 1.0_f32, -1.0_f32];
        let out_len = filter.process_samples(&mut samples, 2).unwrap();
        assert_eq!(out_len, 4);
        assert!(approx_eq(samples[0], 0.0));
        assert!(approx_eq(samples[1], 0.0));
        assert!(approx_eq(samples[2], 2.0 * GUIDE_GAIN));
        assert!(approx_eq(samples[3], 2.0 * GUIDE_GAIN));
    }

    #[test]
    fn rejects_non_stereo_without_karaoke_guides() {
        let fmt = KaraokeAudioFormat {
            channels: 1,
            physical_channels: AOUT_CHAN_CENTER,
            chan_mode: 0,
            ..Default::default()
        };
        let controls = Arc::new(KaraokeGuideControls::default());
        let err = KaraokeFilter::open(fmt, controls).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn guides_mode_routes_wg4_channels_and_toggles_guides() {
        // 5.1 layout: WG4 order is L, R, RearL, RearR, Center, LFE.
        let mask = AOUT_CHANS_STEREO
            | AOUT_CHAN_REARLEFT
            | AOUT_CHAN_REARRIGHT
            | AOUT_CHAN_CENTER
            | AOUT_CHAN_LFE;
        let fmt = KaraokeAudioFormat {
            physical_channels: mask,
            chan_mode: AOUT_CHANMODE_KARAOKE,
            channels: 6,
            ..Default::default()
        };
        let controls = Arc::new(KaraokeGuideControls::new(true, false));
        let mut filter = KaraokeFilter::open(fmt, Arc::clone(&controls))
            .expect("guides mode should open for 5.1 karaoke");

        assert_eq!(filter.fmt_out().physical_channels, AOUT_CHANS_STEREO);
        assert_eq!(filter.fmt_out().chan_mode, 0);
        assert_eq!(filter.fmt_out().channels, 2);

        // Input: L=0.5, R=0.25, RearL=1.0 (vocal), RearR=2.0 (vocal), Center=1.0 (melody), LFE=9.0
        let mut frame = VlcFrame::new(
            [0.5_f32, 0.25, 1.0, 2.0, 1.0, 9.0]
                .iter()
                .flat_map(|s| s.to_ne_bytes())
                .collect(),
        );
        frame.nb_samples = 1;

        // Melody ON, Vocal OFF -> L = 0.5 + GUIDE_GAIN, R = 0.25 + GUIDE_GAIN
        filter.process_frame(&mut frame).unwrap();
        assert_eq!(frame.data.len(), 2 * std::mem::size_of::<f32>());
        let l0 = f32::from_ne_bytes(frame.data[0..4].try_into().unwrap());
        let r0 = f32::from_ne_bytes(frame.data[4..8].try_into().unwrap());
        assert!(approx_eq(l0, 0.5 + GUIDE_GAIN));
        assert!(approx_eq(r0, 0.25 + GUIDE_GAIN));

        // Toggle via GuideCallback: Melody OFF, Vocal ON
        controls
            .guide_callback(CFG_GUIDE_MELODY, &VlcValue::Bool(false))
            .unwrap();
        controls
            .guide_callback(CFG_GUIDE_VOCAL, &VlcValue::Bool(true))
            .unwrap();

        let mut samples = [0.5_f32, 0.25, 1.0, 2.0, 1.0, 9.0];
        let out_len = filter.process_samples(&mut samples, 1).unwrap();
        assert_eq!(out_len, 2);
        // Vocal channels RearL + RearR = 3.0 -> mixed at GUIDE_GAIN into both L and R
        assert!(approx_eq(samples[0], 0.5 + 3.0 * GUIDE_GAIN));
        assert!(approx_eq(samples[1], 0.25 + 3.0 * GUIDE_GAIN));
    }

    #[test]
    fn guide_callback_validates_name_and_type() {
        let controls = KaraokeGuideControls::default();
        assert!(matches!(
            controls.guide_callback(CFG_GUIDE_MELODY, &VlcValue::Int(1)),
            Err(VlcError::BadVar)
        ));
        assert!(matches!(
            controls.guide_callback("unknown-var", &VlcValue::Bool(true)),
            Err(VlcError::NoVar)
        ));
    }
}
