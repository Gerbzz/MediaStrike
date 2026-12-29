//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/scaletempo.c`.
//!
//! Upstream provenance:
//! - File: `modules/audio_filter/scaletempo.c`
//! - Copyright © 2008 VLC authors and VideoLAN
//! - Authors: Rov Juvano <rovjuvano@users.sourceforge.net>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Scales audio tempo while maintaining pitch by producing constant-sized
//! output strides, consuming rate-proportional input strides, and blending
//! overlapped boundaries using cross-correlation search. Also includes the
//! `PITCH_SHIFTER` wrapper mode (`OpenPitch`, `ClosePitch`, `DoPitchWork`).

use std::sync::atomic::{AtomicU32, Ordering};

use crate::prelude::*;

/// Module description for the Scaletempo audio filter.
pub const MODULE_DESC_SCALETEMPO: &str = "Audio tempo scaler synched with rate";
/// Module short name for the Scaletempo audio filter.
pub const MODULE_SHORTNAME_SCALETEMPO: &str = "Scaletempo";
/// Module description for the Pitch Shifter audio filter.
pub const MODULE_DESC_PITCH: &str = "Pitch Shifter";
/// Module short name for the Pitch Shifter audio filter.
pub const MODULE_SHORTNAME_PITCH: &str = "Audio pitch changer";

/// VLC module option names.
pub const CFG_STRIDE: &str = "scaletempo-stride";
pub const CFG_OVERLAP: &str = "scaletempo-overlap";
pub const CFG_SEARCH: &str = "scaletempo-search";
pub const CFG_PITCH_SHIFT: &str = "pitch-shift";

/// Option defaults and valid ranges matching `vlc_module_begin ()`.
pub const DEFAULT_STRIDE_MS: u32 = 30;
pub const MIN_STRIDE_MS: u32 = 1;
pub const MAX_STRIDE_MS: u32 = 2000;

pub const DEFAULT_OVERLAP_PERCENT: f64 = 0.20;
pub const MIN_OVERLAP_PERCENT: f64 = 0.0;
pub const MAX_OVERLAP_PERCENT: f64 = 1.0;

pub const DEFAULT_SEARCH_MS: u32 = 14;
pub const MIN_SEARCH_MS: u32 = 0;
pub const MAX_SEARCH_MS: u32 = 200;

pub const DEFAULT_PITCH_SHIFT_SEMITONES: f32 = 0.0;
pub const MIN_PITCH_SHIFT_SEMITONES: f32 = -12.0;
pub const MAX_PITCH_SHIFT_SEMITONES: f32 = 12.0;

/// 32-bit native-endian IEEE float PCM FourCC (`VLC_CODEC_FL32`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// Converts a sample count at `sample_rate` Hz into `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: u32, sample_rate: u32) -> VlcTick {
    if sample_rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128 * samples as i128) / sample_rate as i128) as VlcTick
}

/// Computes the resampled intermediate rate for a pitch shift in semitones
/// (`p_sys->sample_rate / powf(2, pitch_shift / 12)`).
pub fn rate_shift_from_pitch(sample_rate: u32, pitch_shift_semitones: f32) -> f32 {
    sample_rate as f32 / 2.0_f32.powf(pitch_shift_semitones / 12.0)
}

/// Audio stream format descriptor corresponding to `audio_format_t` fields used by scaletempo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
    pub physical_channels: u32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

impl AudioFormat {
    /// Creates a new `AudioFormat` with `VLC_CODEC_FL32` and prepared frame sizing.
    pub fn new_fl32(rate: u32, channels: u16) -> Self {
        let mut fmt = Self {
            format: VLC_CODEC_FL32,
            rate,
            channels,
            physical_channels: 0,
            bytes_per_frame: 0,
            frame_length: 0,
        };
        fmt.prepare();
        fmt
    }

    /// Mirrors `aout_FormatNbChannels` when `channels` is populated or derived from `physical_channels`.
    pub const fn nb_channels(&self) -> u16 {
        if self.channels > 0 {
            self.channels
        } else {
            self.physical_channels.count_ones() as u16
        }
    }

    /// Mirrors `aout_FormatPrepare` for `VLC_CODEC_FL32` (4 bytes per sample).
    pub fn prepare(&mut self) {
        let nch = self.nb_channels();
        self.channels = nch;
        self.bytes_per_frame = u32::from(nch) * 4;
        self.frame_length = 1;
    }
}

/// Static configuration parameters for [`ScaletempoFilter`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaletempoConfig {
    pub ms_stride: u32,
    pub percent_overlap: f64,
    pub ms_search: u32,
}

impl Default for ScaletempoConfig {
    fn default() -> Self {
        Self {
            ms_stride: DEFAULT_STRIDE_MS,
            percent_overlap: DEFAULT_OVERLAP_PERCENT,
            ms_search: DEFAULT_SEARCH_MS,
        }
    }
}

impl ScaletempoConfig {
    /// Returns a validated and range-clamped configuration matching VLC's module ranges.
    pub fn clamped(self) -> VlcResult<Self> {
        if self.percent_overlap.is_nan() {
            return Err(VlcError::InvalidArg(
                "scaletempo-overlap must not be NaN".to_owned(),
            ));
        }
        Ok(Self {
            ms_stride: self.ms_stride.clamp(MIN_STRIDE_MS, MAX_STRIDE_MS),
            percent_overlap: self
                .percent_overlap
                .clamp(MIN_OVERLAP_PERCENT, MAX_OVERLAP_PERCENT),
            ms_search: self.ms_search.clamp(MIN_SEARCH_MS, MAX_SEARCH_MS),
        })
    }
}

#[inline]
fn read_f32_ne(bytes: &[u8], sample_idx: usize) -> f32 {
    let start = sample_idx * 4;
    let arr = [
        bytes[start],
        bytes[start + 1],
        bytes[start + 2],
        bytes[start + 3],
    ];
    f32::from_ne_bytes(arr)
}

#[inline]
fn write_f32_ne(bytes: &mut [u8], sample_idx: usize, val: f32) {
    let start = sample_idx * 4;
    bytes[start..start + 4].copy_from_slice(&val.to_ne_bytes());
}

/// Pure-Rust Scaletempo audio filter (`filter_sys_t` + `filter_t` state).
#[derive(Debug, Clone)]
pub struct ScaletempoFilter {
    fmt_in: AudioFormat,
    fmt_out: AudioFormat,

    // Filter static config
    scale: f64,
    // Parameters
    ms_stride: u32,
    percent_overlap: f64,
    ms_search: u32,

    // Audio format
    samples_per_frame: usize,
    bytes_per_sample: usize,
    bytes_per_frame: usize,
    sample_rate: u32,

    // Stride
    frames_stride_scaled: f64,
    frames_stride_error: f64,
    bytes_stride: usize,
    bytes_stride_scaled: f64,
    bytes_queue_max: usize,
    bytes_queued: usize,
    bytes_to_slide: usize,
    buf_queue: Vec<u8>,

    // Overlap
    samples_overlap: usize,
    samples_standing: usize,
    bytes_overlap: usize,
    bytes_standing: usize,
    buf_overlap: Vec<f32>,
    table_blend: Vec<f32>,
    use_overlap: bool,

    // Best overlap
    frames_search: usize,
    buf_pre_corr: Vec<f32>,
    table_window: Vec<f32>,
    use_best_overlap: bool,
}

impl ScaletempoFilter {
    /// Opens and initializes a Scaletempo filter (`Open`).
    pub fn open(mut fmt_in: AudioFormat, config: ScaletempoConfig) -> VlcResult<Self> {
        let cfg = config.clamped()?;
        let nch = fmt_in.nb_channels() as usize;
        if fmt_in.rate == 0 || nch == 0 {
            return Err(VlcError::InvalidArg(
                "audio rate and channel count must be non-zero".to_owned(),
            ));
        }

        let bytes_per_sample = 4usize;
        let bytes_per_frame = nch * bytes_per_sample;
        let sample_rate = fmt_in.rate;

        fmt_in.format = VLC_CODEC_FL32;
        fmt_in.prepare();
        let fmt_out = fmt_in;

        let mut filter = Self {
            fmt_in,
            fmt_out,
            scale: 1.0,
            ms_stride: cfg.ms_stride,
            percent_overlap: cfg.percent_overlap,
            ms_search: cfg.ms_search,
            samples_per_frame: nch,
            bytes_per_sample,
            bytes_per_frame,
            sample_rate,
            frames_stride_scaled: 0.0,
            frames_stride_error: 0.0,
            bytes_stride: 0,
            bytes_stride_scaled: 0.0,
            bytes_queue_max: 0,
            bytes_queued: 0,
            bytes_to_slide: 0,
            buf_queue: Vec::new(),
            samples_overlap: 0,
            samples_standing: 0,
            bytes_overlap: 0,
            bytes_standing: 0,
            buf_overlap: Vec::new(),
            table_blend: Vec::new(),
            use_overlap: false,
            frames_search: 0,
            buf_pre_corr: Vec::new(),
            table_window: Vec::new(),
            use_best_overlap: false,
        };

        filter.reinit_buffers()?;
        Ok(filter)
    }

    /// Reinitializes internal stride, overlap, search, and queue buffers (`reinit_buffers`).
    pub fn reinit_buffers(&mut self) -> VlcResult<()> {
        let frames_stride = (self.ms_stride as f64 * self.sample_rate as f64 / 1000.0) as usize;
        if frames_stride == 0 {
            return Err(VlcError::InvalidArg(
                "stride length yields 0 frames at current sample rate".to_owned(),
            ));
        }
        self.bytes_stride = frames_stride * self.bytes_per_frame;

        // Overlap
        let frames_overlap = (frames_stride as f64 * self.percent_overlap) as usize;
        if frames_overlap < 1 {
            self.bytes_overlap = 0;
            self.samples_overlap = 0;
            self.bytes_standing = self.bytes_stride;
            self.samples_standing = self.bytes_standing / self.bytes_per_sample;
            self.use_overlap = false;
            self.buf_overlap.clear();
            self.table_blend.clear();
        } else {
            let prev_overlap_samples = self.bytes_overlap / self.bytes_per_sample;
            self.bytes_overlap = frames_overlap * self.bytes_per_frame;
            self.samples_overlap = frames_overlap * self.samples_per_frame;
            self.bytes_standing = self.bytes_stride - self.bytes_overlap;
            self.samples_standing = self.bytes_standing / self.bytes_per_sample;

            self.buf_overlap.resize(self.samples_overlap, 0.0);
            if self.samples_overlap > prev_overlap_samples {
                self.buf_overlap[prev_overlap_samples..].fill(0.0);
            }

            self.table_blend.clear();
            self.table_blend.reserve_exact(self.samples_overlap);
            let t = frames_overlap as f32;
            for i in 0..frames_overlap {
                let v = i as f32 / t;
                for _ in 0..self.samples_per_frame {
                    self.table_blend.push(v);
                }
            }
            self.use_overlap = true;
        }

        // Best overlap search
        self.frames_search = if frames_overlap <= 1 {
            0
        } else {
            (self.ms_search as f64 * self.sample_rate as f64 / 1000.0) as usize
        };

        if self.frames_search < 1 {
            self.use_best_overlap = false;
            self.buf_pre_corr.clear();
            self.table_window.clear();
        } else {
            let pre_corr_samples = self.samples_overlap - self.samples_per_frame;
            self.buf_pre_corr = vec![0.0; pre_corr_samples];
            self.table_window.clear();
            self.table_window.reserve_exact(pre_corr_samples);
            for i in 1..frames_overlap {
                let v = (i * (frames_overlap - i)) as f32;
                for _ in 0..self.samples_per_frame {
                    self.table_window.push(v);
                }
            }
            self.use_best_overlap = true;
        }

        let new_size = (self.frames_search + frames_stride + frames_overlap) * self.bytes_per_frame;
        if self.bytes_queued > new_size {
            if self.bytes_to_slide > self.bytes_queued {
                self.bytes_to_slide -= self.bytes_queued;
                self.bytes_queued = 0;
            } else {
                let new_queued = (self.bytes_queued - self.bytes_to_slide).min(new_size);
                let src_start = self.bytes_queued - new_queued;
                self.buf_queue
                    .copy_within(src_start..self.bytes_queued, 0);
                self.bytes_to_slide = 0;
                self.bytes_queued = new_queued;
            }
        }
        self.bytes_queue_max = new_size;
        self.buf_queue.resize(self.bytes_queue_max, 0);

        self.bytes_stride_scaled = self.bytes_stride as f64 * self.scale;
        self.frames_stride_scaled = self.bytes_stride_scaled / self.bytes_per_frame as f64;

        Ok(())
    }

    /// Updates the input sample rate (`fmt_in.audio.i_rate`), which drives tempo scaling relative
    /// to the nominal `sample_rate` configured at `open`.
    pub fn set_input_rate(&mut self, rate: u32) {
        self.fmt_in.rate = rate;
    }

    pub fn fmt_in(&self) -> &AudioFormat {
        &self.fmt_in
    }

    pub fn fmt_out(&self) -> &AudioFormat {
        &self.fmt_out
    }

    pub fn config(&self) -> ScaletempoConfig {
        ScaletempoConfig {
            ms_stride: self.ms_stride,
            percent_overlap: self.percent_overlap,
            ms_search: self.ms_search,
        }
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn channels(&self) -> usize {
        self.samples_per_frame
    }

    pub fn stride_bytes(&self) -> usize {
        self.bytes_stride
    }

    pub fn overlap_bytes(&self) -> usize {
        self.bytes_overlap
    }

    pub fn standing_bytes(&self) -> usize {
        self.bytes_standing
    }

    pub fn queue_max_bytes(&self) -> usize {
        self.bytes_queue_max
    }

    pub fn queued_bytes(&self) -> usize {
        self.bytes_queued
    }

    pub fn search_frames(&self) -> usize {
        self.frames_search
    }

    /// Resets queued and overlap state (mirrors state reset without destroying the filter).
    pub fn flush(&mut self) {
        self.bytes_queued = 0;
        self.bytes_to_slide = 0;
        self.frames_stride_error = 0.0;
        self.buf_queue.fill(0);
        self.buf_overlap.fill(0.0);
        self.buf_pre_corr.fill(0.0);
    }

    /// Calculates best offset (in bytes) for overlap via windowed cross-correlation (`best_overlap_offset_float`).
    fn best_overlap_offset_float(&mut self) -> usize {
        let mut best_corr: f32 = i32::MIN as f32;
        let mut best_off: usize = 0;

        let start = self.samples_per_frame;
        let end = self.samples_overlap;
        let corr_len = end - start;

        for (k, (w, o)) in self.table_window[..corr_len]
            .iter()
            .zip(self.buf_overlap[start..end].iter())
            .enumerate()
        {
            self.buf_pre_corr[k] = *w * *o;
        }

        let mut search_sample_start = self.samples_per_frame;
        for off in 0..self.frames_search {
            let mut corr: f32 = 0.0;
            for (k, ppc) in self.buf_pre_corr[..corr_len].iter().enumerate() {
                let s = read_f32_ne(&self.buf_queue, search_sample_start + k);
                corr += *ppc * s;
            }
            if corr > best_corr {
                best_corr = corr;
                best_off = off;
            }
            search_sample_start += self.samples_per_frame;
        }

        best_off * self.bytes_per_frame
    }

    /// Blends end of previous stride with beginning of current stride (`output_overlap_float`).
    fn output_overlap_float(&self, out_buf: &mut [u8], bytes_off: usize) {
        let in_sample_base = bytes_off / self.bytes_per_sample;
        for i in 0..self.samples_overlap {
            let po = self.buf_overlap[i];
            let pb = self.table_blend[i];
            let pin = read_f32_ne(&self.buf_queue, in_sample_base + i);
            let out_val = po - pb * (po - pin);
            write_f32_ne(out_buf, i, out_val);
        }
    }

    /// Fills `buf_queue` as much as possible, skipping `bytes_to_slide` samples (`fill_queue`).
    fn fill_queue(&mut self, in_buf: &[u8], mut offset: usize) -> usize {
        let mut bytes_in = in_buf.len().saturating_sub(offset);
        let offset_unchanged = offset;

        if self.bytes_to_slide > 0 {
            if self.bytes_to_slide < self.bytes_queued {
                let bytes_in_move = self.bytes_queued - self.bytes_to_slide;
                self.buf_queue
                    .copy_within(self.bytes_to_slide..self.bytes_queued, 0);
                self.bytes_to_slide = 0;
                self.bytes_queued = bytes_in_move;
            } else {
                self.bytes_to_slide -= self.bytes_queued;
                let bytes_in_skip = self.bytes_to_slide.min(bytes_in);
                self.bytes_queued = 0;
                self.bytes_to_slide -= bytes_in_skip;
                offset += bytes_in_skip;
                bytes_in -= bytes_in_skip;
            }
        }

        if bytes_in > 0 {
            let bytes_in_copy = (self.bytes_queue_max - self.bytes_queued).min(bytes_in);
            self.buf_queue[self.bytes_queued..self.bytes_queued + bytes_in_copy]
                .copy_from_slice(&in_buf[offset..offset + bytes_in_copy]);
            self.bytes_queued += bytes_in_copy;
            offset += bytes_in_copy;
        }

        offset - offset_unchanged
    }

    /// Produces one output stride from `buf_queue` (`transform_buffer`).
    fn transform_buffer(&mut self, out_buf: &mut [u8]) -> usize {
        debug_assert!(out_buf.len() >= self.bytes_stride);
        let mut bytes_off = 0usize;

        if self.use_overlap {
            if self.use_best_overlap {
                bytes_off = self.best_overlap_offset_float();
            }
            self.output_overlap_float(out_buf, bytes_off);
        }

        let src_standing_start = bytes_off + self.bytes_overlap;
        out_buf[self.bytes_overlap..self.bytes_overlap + self.bytes_standing].copy_from_slice(
            &self.buf_queue[src_standing_start..src_standing_start + self.bytes_standing],
        );
        let bytes_out = self.bytes_stride;

        // Save tail of current input stride for the next overlap
        let overlap_src_byte_start = bytes_off + self.bytes_stride;
        let overlap_src_sample_start = overlap_src_byte_start / self.bytes_per_sample;
        for i in 0..self.samples_overlap {
            self.buf_overlap[i] = read_f32_ne(&self.buf_queue, overlap_src_sample_start + i);
        }

        let frames_to_slide = self.frames_stride_scaled + self.frames_stride_error;
        let frames_to_stride_whole = frames_to_slide.max(0.0) as usize;
        self.bytes_to_slide = frames_to_stride_whole * self.bytes_per_frame;
        self.frames_stride_error = frames_to_slide - frames_to_stride_whole as f64;

        bytes_out
    }

    /// Estimates required output buffer byte size (`calculate_output_buffer_size`).
    pub fn calculate_output_buffer_size(&self, bytes_in: usize) -> usize {
        if self.bytes_stride_scaled <= 0.0 {
            return 0;
        }
        let mut bytes_out = 0usize;
        let bytes_to_out =
            bytes_in as i64 + self.bytes_queued as i64 - self.bytes_to_slide as i64;
        if bytes_to_out >= self.bytes_queue_max as i64 {
            let num = (bytes_to_out - self.bytes_queue_max as i64 + self.bytes_per_frame as i64)
                as f64;
            let extra_strides = (num / self.bytes_stride_scaled).max(0.0) as usize;
            bytes_out = self.bytes_stride * (extra_strides + 1);
        }
        bytes_out
    }

    /// Processes one input audio block (`DoWork`).
    ///
    /// Returns `Some(in_buf)` unchanged when `fmt_in.rate == sample_rate`,
    /// `None` if more input frames must be queued before emitting a stride,
    /// or `Some(out_buf)` with scaled-tempo audio.
    pub fn do_work(&mut self, in_buf: VlcFrame) -> Option<VlcFrame> {
        if self.fmt_in.rate == self.sample_rate {
            return Some(in_buf);
        }
        if self.fmt_in.rate == 0 {
            return None;
        }

        let scale = self.fmt_in.rate as f64 / self.sample_rate as f64;
        if scale != self.scale {
            self.scale = scale;
            self.bytes_stride_scaled = self.bytes_stride as f64 * self.scale;
            self.frames_stride_scaled = self.bytes_stride_scaled / self.bytes_per_frame as f64;
            self.bytes_to_slide = 0;
        }

        let out_size = self.calculate_output_buffer_size(in_buf.data.len());
        let mut offset_in = self.fill_queue(&in_buf.data, 0);

        if out_size > 0 {
            let mut out_data = vec![0u8; out_size];
            let mut bytes_out = 0usize;

            while self.bytes_queued >= self.bytes_queue_max {
                if bytes_out + self.bytes_stride > out_data.len() {
                    out_data.resize(bytes_out + self.bytes_stride, 0);
                }
                bytes_out += self.transform_buffer(&mut out_data[bytes_out..bytes_out + self.bytes_stride]);
                offset_in += self.fill_queue(&in_buf.data, offset_in);
            }

            out_data.truncate(bytes_out);
            let nb_samples = (bytes_out / self.bytes_per_frame) as u32;
            let mut out_frame = VlcFrame::new(out_data);
            out_frame.nb_samples = nb_samples;
            out_frame.dts = in_buf.dts;
            out_frame.pts = in_buf.pts;
            out_frame.length = vlc_tick_from_samples(nb_samples, self.fmt_out.rate);
            return Some(out_frame);
        }

        None
    }
}

/// Abstract audio resampler interface used by [`PitchShifterFilter`] (`PITCH_SHIFTER`).
pub trait AudioResampler {
    /// Updates the resampler's output sample rate (`p_resampler->fmt_out.audio.i_rate`).
    fn set_output_rate(&mut self, rate: u32);

    /// Resamples the incoming audio frame (`p_resampler->ops->filter_audio`).
    fn filter_audio(&mut self, frame: VlcFrame) -> Option<VlcFrame>;
}

/// Pitch Shifter filter (`#ifdef PITCH_SHIFTER` in `scaletempo.c`).
///
/// Combines an [`AudioResampler`] with [`ScaletempoFilter`] to shift pitch
/// while preserving playback tempo.
#[derive(Debug)]
pub struct PitchShifterFilter<R: AudioResampler> {
    scaletempo: ScaletempoFilter,
    resampler: R,
    rate_shift_bits: AtomicU32,
}

impl<R: AudioResampler> PitchShifterFilter<R> {
    /// Opens the pitch shifter (`OpenPitch`).
    pub fn open(
        fmt_in: AudioFormat,
        config: ScaletempoConfig,
        pitch_shift_semitones: f32,
        mut resampler: R,
    ) -> VlcResult<Self> {
        let scaletempo = ScaletempoFilter::open(fmt_in, config)?;
        let initial_rate = rate_shift_from_pitch(scaletempo.sample_rate(), pitch_shift_semitones);
        resampler.set_output_rate(initial_rate.max(0.0) as u32);
        Ok(Self {
            scaletempo,
            resampler,
            rate_shift_bits: AtomicU32::new(initial_rate.to_bits()),
        })
    }

    /// Updates pitch shift in semitones (`PitchSetRateShift` / `PitchCallback`).
    pub fn set_pitch_shift(&self, pitch_shift_semitones: f32) {
        let rate_shift =
            rate_shift_from_pitch(self.scaletempo.sample_rate(), pitch_shift_semitones);
        self.rate_shift_bits
            .store(rate_shift.to_bits(), Ordering::Relaxed);
    }

    /// Loads the current target resampled rate (`atomic_load(&p->rate_shift)`).
    pub fn rate_shift(&self) -> f32 {
        f32::from_bits(self.rate_shift_bits.load(Ordering::Relaxed))
    }

    pub fn scaletempo(&self) -> &ScaletempoFilter {
        &self.scaletempo
    }

    pub fn scaletempo_mut(&mut self) -> &mut ScaletempoFilter {
        &mut self.scaletempo
    }

    /// Resamples input audio to shift pitch, then scales tempo back via Scaletempo (`DoPitchWork`).
    pub fn do_pitch_work(&mut self, in_buf: VlcFrame) -> Option<VlcFrame> {
        let rate_shift = self.rate_shift().max(0.0) as u32;
        self.resampler.set_output_rate(rate_shift);
        self.scaletempo.set_input_rate(rate_shift);

        let resampled = self.resampler.filter_audio(in_buf)?;
        self.scaletempo.do_work(resampled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prelude::*;

    fn make_fl32_frame(samples: &[f32], pts: VlcTick) -> VlcFrame {
        let mut data = Vec::with_capacity(samples.len() * 4);
        for &s in samples {
            data.extend_from_slice(&s.to_ne_bytes());
        }
        let mut frame = VlcFrame::new(data);
        frame.pts = pts;
        frame.dts = pts;
        frame
    }

    #[test]
    fn buffer_geometry_and_passthrough_at_unit_rate() {
        let fmt = AudioFormat::new_fl32(48_000, 2);
        let mut filter = ScaletempoFilter::open(fmt, ScaletempoConfig::default()).unwrap();

        // 30 ms @ 48 kHz = 1440 frames; 20% overlap = 288 frames; 14 ms search = 672 frames.
        assert_eq!(filter.stride_bytes(), 1440 * 8);
        assert_eq!(filter.overlap_bytes(), 288 * 8);
        assert_eq!(filter.standing_bytes(), (1440 - 288) * 8);
        assert_eq!(filter.search_frames(), 672);
        assert_eq!(filter.queue_max_bytes(), (672 + 1440 + 288) * 8);

        let input = make_fl32_frame(&[0.25, -0.25, 0.5, -0.5], VLC_TICK_0);
        let out = filter.do_work(input.clone()).expect("passthrough returns input");
        assert_eq!(out, input);
    }

    #[test]
    fn tempo_scaling_2x_emits_expected_strides_and_timestamps() {
        let fmt = AudioFormat::new_fl32(1000, 1);
        let cfg = ScaletempoConfig {
            ms_stride: 10,
            percent_overlap: 0.20,
            ms_search: 4,
        };
        let mut filter = ScaletempoFilter::open(fmt, cfg).unwrap();

        // Simulate 2.0x playback rate: input rate is doubled relative to output rate (1000 Hz).
        filter.set_input_rate(2000);

        // Generate 40 frames (40 samples) of a clean sine wave so overlap + search run fully.
        let samples: Vec<f32> = (0..40).map(|i| (i as f32 * 0.3).sin()).collect();
        let in_frame = make_fl32_frame(&samples, vlc_tick_from_ms(100));

        let out = filter
            .do_work(in_frame)
            .expect("40 samples exceeds queue_max=16 at 2x speed");
        assert_eq!(out.pts, vlc_tick_from_ms(100));
        assert_eq!(out.dts, vlc_tick_from_ms(100));
        assert!(out.nb_samples > 0);
        assert_eq!(out.data.len(), out.nb_samples as usize * 4);
        assert_eq!(out.length, vlc_tick_from_samples(out.nb_samples, 1000));
    }

    #[test]
    fn no_overlap_mode_processes_standing_frames_only() {
        let fmt = AudioFormat::new_fl32(1000, 1);
        let cfg = ScaletempoConfig {
            ms_stride: 10,
            percent_overlap: 0.0,
            ms_search: 10,
        };
        let mut filter = ScaletempoFilter::open(fmt, cfg).unwrap();
        assert_eq!(filter.overlap_bytes(), 0);
        assert_eq!(filter.standing_bytes(), 10 * 4);
        assert_eq!(filter.search_frames(), 0);

        filter.set_input_rate(2000);
        let samples: Vec<f32> = (0..25).map(|i| i as f32).collect();
        let out = filter
            .do_work(make_fl32_frame(&samples, VLC_TICK_0))
            .expect("should emit stride");
        // First stride at offset 0 copies samples 0..10 verbatim when overlap is disabled.
        let first_ten: Vec<f32> = (0..10).map(|i| read_f32_ne(&out.data, i)).collect();
        assert_eq!(first_ten, (0..10).map(|i| i as f32).collect::<Vec<f32>>());
    }

    #[test]
    fn pitch_shifter_computes_rate_shift_and_runs_resampler() {
        struct MockResampler {
            last_rate: u32,
            drop_next: bool,
        }
        impl AudioResampler for MockResampler {
            fn set_output_rate(&mut self, rate: u32) {
                self.last_rate = rate;
            }
            fn filter_audio(&mut self, frame: VlcFrame) -> Option<VlcFrame> {
                if self.drop_next {
                    None
                } else {
                    Some(frame)
                }
            }
        }

        let fmt = AudioFormat::new_fl32(48_000, 2);
        let resampler = MockResampler {
            last_rate: 0,
            drop_next: false,
        };
        // +12 semitones => rate_shift = 48000 / 2 = 24000 Hz.
        let mut shifter =
            PitchShifterFilter::open(fmt, ScaletempoConfig::default(), 12.0, resampler).unwrap();
        assert!((shifter.rate_shift() - 24_000.0).abs() < 1e-3);

        // -12 semitones => rate_shift = 48000 / 0.5 = 96000 Hz.
        shifter.set_pitch_shift(-12.0);
        assert!((shifter.rate_shift() - 96_000.0).abs() < 1e-3);

        // Verify do_pitch_work updates resampler + scaletempo rate and propagates None if buffered.
        let out = shifter.do_pitch_work(make_fl32_frame(&[0.1; 16], VLC_TICK_0));
        assert!(out.is_none());
        assert_eq!(shifter.scaletempo().fmt_in().rate, 96_000);
        assert_eq!(shifter.resampler.last_rate, 96_000);

        shifter.resampler.drop_next = true;
        assert!(shifter
            .do_pitch_work(make_fl32_frame(&[0.1; 16], VLC_TICK_0))
            .is_none());
    }

    #[test]
    fn invalid_inputs_return_errors() {
        assert!(matches!(
            ScaletempoFilter::open(AudioFormat::new_fl32(0, 2), ScaletempoConfig::default()),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            ScaletempoFilter::open(AudioFormat::new_fl32(48_000, 0), ScaletempoConfig::default()),
            Err(VlcError::InvalidArg(_))
        ));
        let bad_cfg = ScaletempoConfig {
            percent_overlap: f64::NAN,
            ..Default::default()
        };
        assert!(matches!(
            ScaletempoFilter::open(AudioFormat::new_fl32(48_000, 2), bad_cfg),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
