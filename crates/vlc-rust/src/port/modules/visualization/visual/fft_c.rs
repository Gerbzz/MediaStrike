//! Pure-Rust port of `videolan/vlc` `modules/visualization/visual/fft.c`
//! (with associated declarations from `modules/visualization/visual/fft.h`).
//!
//! Iterative decimation-in-time radix-2 Fast Fourier Transform originally
//! adapted from XMMS for VLC's `visual` audio visualization module.
//!
//! Upstream provenance:
//! - Source: `modules/visualization/visual/fft.c`
//! - Authors: Richard Boulton <richard@tartarus.org>, Ralph Loader <suckfish@ihug.co.nz>
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`)

use std::f64::consts::PI;

use crate::prelude::*;

/// Base-2 logarithm of [`FFT_BUFFER_SIZE`].
pub const FFT_BUFFER_SIZE_LOG: usize = 9;

/// Number of input time-domain samples processed by [`fft_perform`].
pub const FFT_BUFFER_SIZE: usize = 1 << FFT_BUFFER_SIZE_LOG;

/// Number of frequency-domain intensity bins produced by [`fft_perform`] (`DC..=Nyquist`).
pub const FFT_OUTPUT_SIZE: usize = FFT_BUFFER_SIZE / 2 + 1;

/// Maximum unscaled magnitude-domain value (`(FFT_BUFFER_SIZE / 2) * INT16_MAX`).
pub const FFT_MAX_VALUE_OUTPUT: u64 = (FFT_BUFFER_SIZE as u64 / 2) * (i16::MAX as u64);

/// Scaling denominator for normalizing squared FFT intensity values.
pub const FFT_SCALING_VALUE: u64 = FFT_MAX_VALUE_OUTPUT * FFT_MAX_VALUE_OUTPUT * 2;

/// Signed 16-bit PCM audio sample (`sound_sample` in `fft.h`).
pub type SoundSample = i16;

/// Precomputed lookup tables and scratch buffers for iterative FFT execution
/// (`fft_state` / `struct _struct_fft_state` in `fft.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct FftState {
    /// Temporary real-part workspace for in-place FFT computation.
    pub real: [f32; FFT_BUFFER_SIZE],
    /// Temporary imaginary-part workspace for in-place FFT computation.
    pub imag: [f32; FFT_BUFFER_SIZE],
    /// Bit-reversed permutation table of length [`FFT_BUFFER_SIZE`].
    pub bit_reverse: [usize; FFT_BUFFER_SIZE],
    /// Precomputed sine twiddle factors (`sin(2 * pi * i / N)`).
    pub sintable: [f32; FFT_BUFFER_SIZE / 2],
    /// Precomputed cosine twiddle factors (`cos(2 * pi * i / N)`).
    pub costable: [f32; FFT_BUFFER_SIZE / 2],
}

impl Default for FftState {
    fn default() -> Self {
        Self::new()
    }
}

impl FftState {
    /// Constructs and initializes a stack/owned [`FftState`] with bit-reversal
    /// indices and sine/cosine twiddle tables.
    pub fn new() -> Self {
        let mut bit_reverse = [0usize; FFT_BUFFER_SIZE];
        for (i, slot) in bit_reverse.iter_mut().enumerate() {
            *slot = reverse_bits(i);
        }

        let mut costable = [0.0f32; FFT_BUFFER_SIZE / 2];
        let mut sintable = [0.0f32; FFT_BUFFER_SIZE / 2];
        for i in 0..(FFT_BUFFER_SIZE / 2) {
            let j = (2.0 * PI * (i as f64) / (FFT_BUFFER_SIZE as f64)) as f32;
            costable[i] = (j as f64).cos() as f32;
            sintable[i] = (j as f64).sin() as f32;
        }

        Self {
            real: [0.0; FFT_BUFFER_SIZE],
            imag: [0.0; FFT_BUFFER_SIZE],
            bit_reverse,
            sintable,
            costable,
        }
    }

    /// Executes the FFT on `input` (at least [`FFT_BUFFER_SIZE`] samples) and writes
    /// squared spectral intensities into `output` (at least [`FFT_OUTPUT_SIZE`] bins).
    pub fn perform(&mut self, input: &[SoundSample], output: &mut [f32]) -> VlcResult<()> {
        fft_perform(input, output, self)
    }

    /// Executes the FFT using fixed-size array references.
    pub fn perform_exact(
        &mut self,
        input: &[SoundSample; FFT_BUFFER_SIZE],
        output: &mut [f32; FFT_OUTPUT_SIZE],
    ) {
        fft_prepare(input, &mut self.real, &mut self.imag, &self.bit_reverse);
        fft_calculate(&mut self.real, &mut self.imag, &self.costable, &self.sintable);
        fft_output(&self.real, &self.imag, output);
    }
}

/// Initializes a heap-allocated [`FftState`] (`visual_fft_init` in `fft.c`).
///
/// The returned state should be dropped (or passed to [`fft_close`]) when no
/// longer needed.
pub fn visual_fft_init() -> Box<FftState> {
    Box::new(FftState::new())
}

/// Performs all steps of the iterative FFT (`fft_perform` in `fft.c`).
///
/// Takes `input` sound samples (requiring at least [`FFT_BUFFER_SIZE`] elements)
/// and writes frequency bin intensities in the range `0.0` to
/// `((FFT_BUFFER_SIZE / 2) * 32768)^2` into `output` (requiring at least
/// [`FFT_OUTPUT_SIZE`] = `FFT_BUFFER_SIZE / 2 + 1` elements).
pub fn fft_perform(
    input: &[SoundSample],
    output: &mut [f32],
    state: &mut FftState,
) -> VlcResult<()> {
    if input.len() < FFT_BUFFER_SIZE {
        return Err(VlcError::InvalidArg(format!(
            "fft_perform input length {} is smaller than FFT_BUFFER_SIZE ({})",
            input.len(),
            FFT_BUFFER_SIZE
        )));
    }
    if output.len() < FFT_OUTPUT_SIZE {
        return Err(VlcError::InvalidArg(format!(
            "fft_perform output length {} is smaller than FFT_OUTPUT_SIZE ({})",
            output.len(),
            FFT_OUTPUT_SIZE
        )));
    }

    fft_prepare(input, &mut state.real, &mut state.imag, &state.bit_reverse);
    fft_calculate(
        &mut state.real,
        &mut state.imag,
        &state.costable,
        &state.sintable,
    );
    fft_output(&state.real, &state.imag, output);
    Ok(())
}

/// Frees the allocated [`FftState`] (`fft_close` in `fft.c`).
pub fn fft_close(state: Box<FftState>) {
    drop(state);
}

/// Prepares input samples in bit-reversed order for in-place FFT (`fft_prepare`).
fn fft_prepare(
    input: &[SoundSample],
    re: &mut [f32; FFT_BUFFER_SIZE],
    im: &mut [f32; FFT_BUFFER_SIZE],
    bit_reverse: &[usize; FFT_BUFFER_SIZE],
) {
    for i in 0..FFT_BUFFER_SIZE {
        re[i] = input[bit_reverse[i]] as f32;
        im[i] = 0.0;
    }
}

/// Computes squared spectral magnitudes for bins `0..=FFT_BUFFER_SIZE / 2` (`fft_output`).
fn fft_output(
    re: &[f32; FFT_BUFFER_SIZE],
    im: &[f32; FFT_BUFFER_SIZE],
    output: &mut [f32],
) {
    let half = FFT_BUFFER_SIZE / 2;
    for i in 0..=half {
        output[i] = (re[i] * re[i]) + (im[i] * im[i]);
    }
    // Keep the constant (DC) and highest-frequency (Nyquist) terms in scale
    // with the other terms.
    output[0] /= 4.0;
    output[half] /= 4.0;
}

/// Performs the iterative radix-2 butterfly stages (`fft_calculate`).
fn fft_calculate(
    re: &mut [f32; FFT_BUFFER_SIZE],
    im: &mut [f32; FFT_BUFFER_SIZE],
    costable: &[f32; FFT_BUFFER_SIZE / 2],
    sintable: &[f32; FFT_BUFFER_SIZE / 2],
) {
    let mut exchanges: usize = 1;
    let mut factfact: usize = FFT_BUFFER_SIZE / 2;

    // Loop through the divide-and-conquer steps.
    for _ in (1..=FFT_BUFFER_SIZE_LOG).rev() {
        // In each step, loop through the exchanges in a group.
        for j in 0..exchanges {
            let fact_real = costable[j * factfact];
            let fact_imag = sintable[j * factfact];

            // Loop through all the exchange groups.
            let mut k = j;
            while k < FFT_BUFFER_SIZE {
                let k1 = k + exchanges;
                let tmp_real = fact_real * re[k1] - fact_imag * im[k1];
                let tmp_imag = fact_real * im[k1] + fact_imag * re[k1];
                re[k1] = re[k] - tmp_real;
                im[k1] = im[k] - tmp_imag;
                re[k] += tmp_real;
                im[k] += tmp_imag;
                k += exchanges << 1;
            }
        }
        exchanges <<= 1;
        factfact >>= 1;
    }
}

/// Reverses the lower [`FFT_BUFFER_SIZE_LOG`] bits of `initial` (`reverseBits`).
fn reverse_bits(mut initial: usize) -> usize {
    let mut reversed = 0usize;
    for _ in 0..FFT_BUFFER_SIZE_LOG {
        reversed <<= 1;
        reversed += initial & 1;
        initial >>= 1;
    }
    reversed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_bit_reversal_table() {
        assert_eq!(FFT_BUFFER_SIZE, 512);
        assert_eq!(FFT_OUTPUT_SIZE, 257);
        assert_eq!(FFT_MAX_VALUE_OUTPUT, 256 * 32767);
        assert_eq!(FFT_SCALING_VALUE, 2 * FFT_MAX_VALUE_OUTPUT * FFT_MAX_VALUE_OUTPUT);

        let state = visual_fft_init();
        assert_eq!(state.bit_reverse[0], 0);
        assert_eq!(state.bit_reverse[1], 256);
        assert_eq!(state.bit_reverse[511], 511);
        for i in 0..FFT_BUFFER_SIZE {
            assert_eq!(state.bit_reverse[state.bit_reverse[i]], i);
        }
        assert!((state.costable[0] - 1.0).abs() < 1e-6);
        assert!(state.sintable[0].abs() < 1e-6);
        fft_close(state);
    }

    #[test]
    fn zero_and_dc_signals() {
        let mut state = visual_fft_init();
        let zeros = [0 as SoundSample; FFT_BUFFER_SIZE];
        let mut output = [0.0f32; FFT_OUTPUT_SIZE];

        fft_perform(&zeros, &mut output, &mut state).unwrap();
        for &val in &output {
            assert_eq!(val, 0.0);
        }

        let dc_val: SoundSample = 1000;
        let dc = [dc_val; FFT_BUFFER_SIZE];
        fft_perform(&dc, &mut output, &mut state).unwrap();

        let expected_dc = (256.0f32 * dc_val as f32).powi(2);
        assert!((output[0] - expected_dc).abs() / expected_dc < 1e-5);
        for &val in &output[1..] {
            assert!(val < 1e-2, "unexpected non-zero non-DC bin energy: {val}");
        }
    }

    #[test]
    fn pure_sine_wave_peaks_at_target_bin() {
        let mut state = visual_fft_init();
        let target_bin = 16usize;
        let amplitude = 10_000.0f64;
        let mut input = [0 as SoundSample; FFT_BUFFER_SIZE];
        for (n, sample) in input.iter_mut().enumerate() {
            let phase = 2.0 * PI * (target_bin as f64) * (n as f64) / (FFT_BUFFER_SIZE as f64);
            *sample = (amplitude * phase.sin()).round() as SoundSample;
        }

        let mut output = [0.0f32; FFT_OUTPUT_SIZE];
        state.perform_exact(&input, &mut output);

        let expected_peak = (256.0f32 * amplitude as f32).powi(2);
        assert!(
            (output[target_bin] - expected_peak).abs() / expected_peak < 1e-3,
            "bin {target_bin} got {}, expected ~{expected_peak}",
            output[target_bin]
        );
        for (idx, &val) in output.iter().enumerate() {
            if idx != target_bin {
                assert!(
                    val < expected_peak * 1e-4,
                    "unexpected leakage at bin {idx}: {val}"
                );
            }
        }
    }

    #[test]
    fn nyquist_alternating_signal_peaks_at_last_bin() {
        let mut state = visual_fft_init();
        let mut input = [0 as SoundSample; FFT_BUFFER_SIZE];
        for (n, sample) in input.iter_mut().enumerate() {
            *sample = if n % 2 == 0 { 1000 } else { -1000 };
        }

        let mut output = [0.0f32; FFT_OUTPUT_SIZE];
        fft_perform(&input, &mut output, &mut state).unwrap();

        let expected = (256.0f32 * 1000.0).powi(2);
        let nyquist = FFT_BUFFER_SIZE / 2;
        assert!((output[nyquist] - expected).abs() / expected < 1e-5);
        for &val in &output[..nyquist] {
            assert!(val < 1e-2, "unexpected energy outside Nyquist bin: {val}");
        }
    }

    #[test]
    fn rejects_undersized_buffers() {
        let mut state = visual_fft_init();
        let short_input = [0 as SoundSample; FFT_BUFFER_SIZE - 1];
        let full_input = [0 as SoundSample; FFT_BUFFER_SIZE];
        let mut short_output = [0.0f32; FFT_OUTPUT_SIZE - 1];
        let mut full_output = [0.0f32; FFT_OUTPUT_SIZE];

        assert!(matches!(
            fft_perform(&short_input, &mut full_output, &mut state),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            fft_perform(&full_input, &mut short_output, &mut state),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
