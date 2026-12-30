//! Pure-Rust port of `videolan/vlc` `modules/audio_output/adummy.c`.
//!
//! Upstream provenance:
//! - Source: `modules/audio_output/adummy.c` (Dummy audio output plugin, ~158 LOC)
//! - Copyright (C) 2002 VLC authors and VideoLAN
//! - Author: Christophe Massiot
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later.
//!
//! Implements the dummy audio output module (`"dummy"`), which discards audio
//! frames while tracking playback timing, pause offset adjustments, stream
//! flush/stop resets, and S/PDIF vs. linear PCM format negotiation.

use std::time::Instant;

use crate::prelude::*;

/// Module short name (`set_shortname(N_("Dummy"))`).
pub const MODULE_SHORTNAME: &str = "Dummy";
/// Module description (`set_description(N_("Dummy audio output"))`).
pub const MODULE_DESCRIPTION: &str = "Dummy audio output";
/// Module capability (`set_capability("audio output", 0)`).
pub const MODULE_CAPABILITY: &str = "audio output";
/// Module capability priority score.
pub const MODULE_SCORE: i32 = 0;
/// Module shortcut name (`add_shortcut("dummy")`).
pub const MODULE_SHORTCUT: &str = "dummy";

/// Whether floating-point audio output (`VLC_CODEC_FL32`) is preferred over
/// native 16-bit signed integer (`VLC_CODEC_S16N`), matching `HAVE_FPU`.
pub const HAVE_FPU: bool = true;

/// Minimum interval between consecutive `aout_TimingReport` notifications (1 second).
pub const TIMING_REPORT_INTERVAL: VlcTick = vlc_tick_from_sec(1);

/// S/PDIF sample rate enforced for DTS / DTS-HD / TrueHD / MLP passthrough.
pub const SPDIF_HIGH_BITRATE_RATE: u32 = 768_000;

// FourCC constants from `include/vlc_fourcc.h` and `include/vlc_aout.h`.
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_DTSHD: VlcFourcc = VlcFourcc::from_bytes(*b"dtsh");
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"mlpa");
pub const VLC_CODEC_SPDIFL: VlcFourcc = VlcFourcc::from_bytes(*b"spdi");

pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_U16L: VlcFourcc = VlcFourcc::from_bytes(*b"u16l");
pub const VLC_CODEC_U16B: VlcFourcc = VlcFourcc::from_bytes(*b"u16b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_U24L: VlcFourcc = VlcFourcc::from_bytes(*b"u24l");
pub const VLC_CODEC_U24B: VlcFourcc = VlcFourcc::from_bytes(*b"u24b");
pub const VLC_CODEC_S24L32: VlcFourcc = VlcFourcc::from_bytes(*b"s244");
pub const VLC_CODEC_S24B32: VlcFourcc = VlcFourcc::from_bytes(*b"S244");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_U32L: VlcFourcc = VlcFourcc::from_bytes(*b"u32l");
pub const VLC_CODEC_U32B: VlcFourcc = VlcFourcc::from_bytes(*b"u32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

/// Audio channel representation (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    /// Channel positions represented as a bitmap mask (`AUDIO_CHANNEL_TYPE_BITMAP`).
    #[default]
    Bitmap,
    /// Ambisonics channels (`AUDIO_CHANNEL_TYPE_AMBISONICS`).
    Ambisonics,
}

/// Audio sample format description (`audio_sample_format_t` / `struct audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioSampleFormat {
    /// Audio format fourcc (`i_format`).
    pub format: VlcFourcc,
    /// Audio sample rate in Hz (`i_rate`).
    pub rate: u32,
    /// Physical channel bitmask (`i_physical_channels`).
    pub physical_channels: u16,
    /// Channel mode flags (`i_chan_mode`).
    pub chan_mode: u16,
    /// Channel layout representation (`channel_type`).
    pub channel_type: AudioChannelType,
    /// Bytes per compressed or PCM frame (`i_bytes_per_frame`).
    pub bytes_per_frame: u32,
    /// Sample frames per packet (`i_frame_length`).
    pub frame_length: u32,
    /// Bits per sample (`i_bitspersample`).
    pub bits_per_sample: u32,
    /// Block alignment (`i_blockalign`).
    pub block_align: u32,
    /// Channel count (`i_channels`).
    pub channels: u8,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: 0x06, // AOUT_CHANS_STEREO (LEFT | RIGHT)
            chan_mode: 0,
            channel_type: AudioChannelType::Bitmap,
            bytes_per_frame: 8,
            frame_length: 1,
            bits_per_sample: 32,
            block_align: 8,
            channels: 2,
        }
    }
}

impl AudioSampleFormat {
    /// Returns the number of physical channels (`aout_FormatNbChannels`).
    pub const fn nb_channels(&self) -> u32 {
        self.physical_channels.count_ones()
    }

    /// Returns `true` if `format` is a linear PCM format (`AOUT_FMT_LINEAR`).
    pub const fn is_linear(&self) -> bool {
        aout_bits_per_sample(self.format) != 0
    }
}

/// Returns bits per sample for linear audio formats, or `0` for non-linear/compressed formats
/// (`aout_BitsPerSample` from `src/audio_output/common.c`).
pub const fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    match format.0 {
        x if x == VLC_CODEC_U8.0
            || x == VLC_CODEC_S8.0
            || x == VLC_CODEC_ALAW.0
            || x == VLC_CODEC_MULAW.0 =>
        {
            8
        }
        x if x == VLC_CODEC_U16L.0
            || x == VLC_CODEC_S16L.0
            || x == VLC_CODEC_U16B.0
            || x == VLC_CODEC_S16B.0 =>
        {
            16
        }
        x if x == VLC_CODEC_U24L.0
            || x == VLC_CODEC_S24L.0
            || x == VLC_CODEC_U24B.0
            || x == VLC_CODEC_S24B.0 =>
        {
            24
        }
        x if x == VLC_CODEC_S24L32.0
            || x == VLC_CODEC_S24B32.0
            || x == VLC_CODEC_U32L.0
            || x == VLC_CODEC_U32B.0
            || x == VLC_CODEC_S32L.0
            || x == VLC_CODEC_S32B.0
            || x == VLC_CODEC_F32L.0
            || x == VLC_CODEC_F32B.0 =>
        {
            32
        }
        x if x == VLC_CODEC_F64L.0 || x == VLC_CODEC_F64B.0 => 64,
        _ => 0,
    }
}

/// Playback timing report emitted via `aout_TimingReport`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TimingReport {
    /// System timestamp (`system_ts`) when `audio_pts` is rendered.
    pub system_ts: VlcTick,
    /// Audio presentation timestamp (`audio_ts`) rendered at `system_ts`.
    pub audio_pts: VlcTick,
}

/// Internal timing state (`struct aout_sys` in `adummy.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AoutSys {
    pub first_pts: VlcTick,
    pub first_play_date: VlcTick,
    pub last_timing_date: VlcTick,
    pub paused_date: VlcTick,
}

impl Default for AoutSys {
    fn default() -> Self {
        Self::new()
    }
}

impl AoutSys {
    /// Creates an initialized `AoutSys` with all timestamps set to `VLC_TICK_INVALID`.
    pub const fn new() -> Self {
        Self {
            first_pts: VLC_TICK_INVALID,
            first_play_date: VLC_TICK_INVALID,
            last_timing_date: VLC_TICK_INVALID,
            paused_date: VLC_TICK_INVALID,
        }
    }

    /// Resets all timing state to `VLC_TICK_INVALID`.
    pub fn reset(&mut self) {
        self.first_play_date = VLC_TICK_INVALID;
        self.last_timing_date = VLC_TICK_INVALID;
        self.first_pts = VLC_TICK_INVALID;
        self.paused_date = VLC_TICK_INVALID;
    }
}

/// Pure-Rust representation of the `adummy.c` dummy audio output instance.
#[derive(Debug, Clone)]
pub struct DummyAudioOutput {
    sys: AoutSys,
    epoch: Instant,
}

impl Default for DummyAudioOutput {
    fn default() -> Self {
        Self::open()
    }
}

impl DummyAudioOutput {
    /// Opens and initializes a new dummy audio output (`Open`).
    pub fn open() -> Self {
        Self {
            sys: AoutSys::new(),
            epoch: Instant::now(),
        }
    }

    /// Returns a read-only view of the internal timing state (`aout->sys`).
    pub const fn sys(&self) -> &AoutSys {
        &self.sys
    }

    /// Closes and drops the dummy audio output (`Close`).
    pub fn close(self) {
        drop(self);
    }

    /// Negotiates the output sample format for a new stream (`Start`).
    ///
    /// - A/52 and E-AC-3 pass through as `VLC_CODEC_SPDIFL` with 4-byte frames.
    /// - DTS, DTS-HD, TrueHD, and MLP pass through as `VLC_CODEC_SPDIFL` at 768 kHz
    ///   with 16-byte frames.
    /// - Linear PCM formats with at least one physical channel are negotiated to
    ///   `VLC_CODEC_FL32` (when `HAVE_FPU` is true) or `VLC_CODEC_S16N` with bitmap
    ///   channel layout.
    pub fn start(&mut self, fmt: &mut AudioSampleFormat) -> VlcResult<()> {
        match fmt.format {
            f if f == VLC_CODEC_A52 || f == VLC_CODEC_EAC3 => {
                fmt.format = VLC_CODEC_SPDIFL;
                fmt.bytes_per_frame = 4;
                fmt.frame_length = 1;
            }
            f if f == VLC_CODEC_DTS
                || f == VLC_CODEC_DTSHD
                || f == VLC_CODEC_TRUEHD
                || f == VLC_CODEC_MLP =>
            {
                fmt.format = VLC_CODEC_SPDIFL;
                fmt.rate = SPDIF_HIGH_BITRATE_RATE;
                fmt.bytes_per_frame = 16;
                fmt.frame_length = 1;
            }
            _ => {
                if !fmt.is_linear() {
                    return Err(VlcError::InvalidArg(format!(
                        "non-linear format {} is not supported for PCM negotiation",
                        fmt.format
                    )));
                }
                if fmt.nb_channels() == 0 {
                    return Err(VlcError::InvalidArg(
                        "linear audio format must have at least one physical channel".to_string(),
                    ));
                }
                fmt.format = if HAVE_FPU { VLC_CODEC_FL32 } else { VLC_CODEC_S16N };
                fmt.channel_type = AudioChannelType::Bitmap;
            }
        }
        Ok(())
    }

    /// Consumes an audio frame (`block_Release`) and computes an optional
    /// `aout_TimingReport` at the supplied monotonic system timestamp `now` (`Play`).
    pub fn play(&mut self, block: VlcFrame, date: VlcTick, now: VlcTick) -> Option<TimingReport> {
        if self.sys.first_play_date == VLC_TICK_INVALID {
            debug_assert_eq!(self.sys.first_pts, VLC_TICK_INVALID);
            self.sys.first_play_date = date;
            self.sys.first_pts = block.pts;
        }

        // Mirrors `block_Release(block)` in upstream `adummy.c`.
        drop(block);

        if now < self.sys.first_play_date {
            return None;
        }

        if self.sys.last_timing_date == VLC_TICK_INVALID
            || now.wrapping_sub(self.sys.last_timing_date) >= TIMING_REPORT_INTERVAL
        {
            self.sys.last_timing_date = now;
            let audio_pts = now
                .wrapping_sub(self.sys.first_play_date)
                .wrapping_add(self.sys.first_pts);
            return Some(TimingReport {
                system_ts: now,
                audio_pts,
            });
        }

        None
    }

    /// Consumes an audio frame using the instance's monotonic clock (`vlc_tick_now`)
    /// and invokes `report` whenever a timing point is emitted.
    pub fn play_now<F>(&mut self, block: VlcFrame, date: VlcTick, mut report: F)
    where
        F: FnMut(TimingReport),
    {
        let elapsed_us = i64::try_from(self.epoch.elapsed().as_micros()).unwrap_or(i64::MAX);
        let now = VLC_TICK_0.saturating_add(elapsed_us);
        if let Some(timing) = self.play(block, date, now) {
            report(timing);
        }
    }

    /// Pauses or resumes playback, shifting `first_play_date` by the paused
    /// duration upon resume (`Pause`).
    pub fn pause(&mut self, paused: bool, date: VlcTick) {
        if paused {
            self.sys.paused_date = date;
        } else {
            if self.sys.first_play_date != VLC_TICK_INVALID
                && self.sys.paused_date != VLC_TICK_INVALID
            {
                self.sys.first_play_date = self
                    .sys
                    .first_play_date
                    .wrapping_sub(self.sys.paused_date.wrapping_sub(date));
            }
            self.sys.paused_date = VLC_TICK_INVALID;
        }
    }

    /// Flushes the dummy output state (`Flush`).
    pub fn flush(&mut self) {
        self.sys.reset();
    }

    /// Stops the dummy output stream (`aout->stop = Flush`).
    pub fn stop(&mut self) {
        self.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_negotiates_spdif_and_linear_formats() {
        let mut aout = DummyAudioOutput::open();

        let mut ac3 = AudioSampleFormat {
            format: VLC_CODEC_A52,
            rate: 48_000,
            bytes_per_frame: 0,
            frame_length: 0,
            ..Default::default()
        };
        aout.start(&mut ac3).expect("A52 should negotiate to SPDIFL");
        assert_eq!(ac3.format, VLC_CODEC_SPDIFL);
        assert_eq!(ac3.bytes_per_frame, 4);
        assert_eq!(ac3.frame_length, 1);
        assert_eq!(ac3.rate, 48_000);

        let mut dts = AudioSampleFormat {
            format: VLC_CODEC_DTSHD,
            rate: 48_000,
            bytes_per_frame: 0,
            frame_length: 0,
            ..Default::default()
        };
        aout.start(&mut dts).expect("DTSHD should negotiate to high-rate SPDIFL");
        assert_eq!(dts.format, VLC_CODEC_SPDIFL);
        assert_eq!(dts.rate, 768_000);
        assert_eq!(dts.bytes_per_frame, 16);
        assert_eq!(dts.frame_length, 1);

        let mut pcm = AudioSampleFormat {
            format: VLC_CODEC_S16N,
            channel_type: AudioChannelType::Ambisonics,
            physical_channels: 0x06,
            ..Default::default()
        };
        aout.start(&mut pcm).expect("linear PCM should succeed");
        assert_eq!(pcm.format, if HAVE_FPU { VLC_CODEC_FL32 } else { VLC_CODEC_S16N });
        assert_eq!(pcm.channel_type, AudioChannelType::Bitmap);

        let mut invalid = AudioSampleFormat {
            format: VlcFourcc::from_bytes(*b"mp4a"),
            ..Default::default()
        };
        assert!(aout.start(&mut invalid).is_err());
    }

    #[test]
    fn play_throttles_timing_reports_to_one_second() {
        let mut aout = DummyAudioOutput::open();

        let make_block = |pts: VlcTick| -> VlcFrame {
            let mut f = VlcFrame::new(vec![0u8; 16]);
            f.pts = pts;
            f
        };

        let first_date = VLC_TICK_0 + vlc_tick_from_ms(500);
        let first_pts = VLC_TICK_0 + vlc_tick_from_sec(10);

        // Before `first_play_date`, no report is emitted, but initial timestamps are latched.
        assert_eq!(
            aout.play(make_block(first_pts), first_date, first_date - vlc_tick_from_ms(100)),
            None
        );
        assert_eq!(aout.sys().first_play_date, first_date);
        assert_eq!(aout.sys().first_pts, first_pts);

        // First call at or after `first_play_date` emits immediately.
        let t1 = first_date + vlc_tick_from_ms(20);
        let r1 = aout.play(make_block(first_pts + vlc_tick_from_ms(20)), first_date + vlc_tick_from_ms(20), t1);
        assert_eq!(
            r1,
            Some(TimingReport {
                system_ts: t1,
                audio_pts: first_pts + vlc_tick_from_ms(20),
            })
        );

        // Within < 1s of last report, no report is emitted.
        let t2 = t1 + vlc_tick_from_ms(999);
        assert_eq!(aout.play(make_block(first_pts + vlc_tick_from_sec(1)), t2, t2), None);

        // At >= 1s after `last_timing_date`, a new report is emitted.
        let t3 = t1 + vlc_tick_from_sec(1);
        let r3 = aout.play(make_block(first_pts + vlc_tick_from_sec(2)), t3, t3);
        assert_eq!(
            r3,
            Some(TimingReport {
                system_ts: t3,
                audio_pts: (t3 - first_date) + first_pts,
            })
        );
    }

    #[test]
    fn pause_and_flush_adjust_and_reset_timing_state() {
        let mut aout = DummyAudioOutput::open();

        let mut frame = VlcFrame::new(Vec::new());
        frame.pts = VLC_TICK_0 + vlc_tick_from_sec(5);
        let play_date = VLC_TICK_0 + vlc_tick_from_sec(1);
        assert!(aout.play(frame, play_date, play_date).is_some());

        // Pause at t=2s, resume at t=5s -> first_play_date shifts by +3s.
        let pause_at = VLC_TICK_0 + vlc_tick_from_sec(2);
        let resume_at = VLC_TICK_0 + vlc_tick_from_sec(5);
        aout.pause(true, pause_at);
        assert_eq!(aout.sys().paused_date, pause_at);

        aout.pause(false, resume_at);
        assert_eq!(aout.sys().paused_date, VLC_TICK_INVALID);
        assert_eq!(aout.sys().first_play_date, play_date + vlc_tick_from_sec(3));

        // Stop (aliased to Flush) clears all timing fields back to VLC_TICK_INVALID.
        aout.stop();
        assert_eq!(aout.sys(), &AoutSys::new());
    }
}
