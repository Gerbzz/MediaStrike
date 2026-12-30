//! Pure-Rust port of `videolan/vlc` header `modules/visualization/visual/fft.h`.
//!
//! Upstream provenance:
//! - File: `modules/visualization/visual/fft.h` (with iterative Radix-2 Cooley-Tukey
//!   algorithm from `modules/visualization/visual/fft.c`)
//! - Upstream license: GPL-2.0-or-later (adapted from XMMS by Richard Boulton
//!   and Ralph Loader)
//! - MediaStrike crate license: LGPL-2.1-or-later / GPL-2.0-or-later

use crate::prelude::*;

/// Base-2 logarithm of the FFT window length (`FFT_BUFFER_SIZE_LOG`).
pub const FFT_BUFFER_SIZE_LOG: usize = 9;

/// Number of time-domain audio samples consumed per FFT (`FFT_BUFFER_SIZE = 512`).
pub const FFT_BUFFER_SIZE: usize = 1 << FFT_BUFFER_SIZE_LOG;

/// Number of frequency-domain intensity bins produced per FFT (`FFT_BUFFER_SIZE / 2 + 1 = 257`).
pub const FFT_OUTPUT_SIZE: usize = FFT_BUFFER_SIZE / 2 + 1;

/// Maximum linear amplitude term used to scale FFT output intensities (`FFT_MAX_VALUE_OUTPUT`).
pub const FFT_MAX_VALUE_OUTPUT: u64 = (FFT_BUFFER_SIZE as u64 / 2) * (i16::MAX as u64);

/// Squared scaling constant for normalizing FFT power output (`FFT_SCALING_VALUE`).
pub const FFT_SCALING_VALUE: u64 = FFT_MAX_VALUE_OUTPUT * FFT_MAX_VALUE_OUTPUT * 2;

/// Signed 16-bit PCM audio sample (`typedef short int sound_sample`).
pub type sound_sample = i16;

/// Idiomatic alias for [`sound_sample`].
pub type SoundSample = sound_sample;

/// Internal state and precomputed lookup tables for the iterative FFT (`struct _struct_fft_state` / `fft_state`).
#[derive(Debug, Clone, PartialEq)]
pub struct FftState {
    /// Temporary real-part workspace used during FFT calculation.
    pub real: [f32; FFT_BUFFER_SIZE],
    /// Temporary imaginary-part workspace used during FFT calculation.
    pub imag: [f32; FFT_BUFFER_SIZE],
    /// Precomputed bit-reversal permutation table (`bitReverse` in C).
    pub bit_reverse: [usize; FFT_BUFFER_SIZE],
    /// Precomputed sine twiddle factors (`sin(2 * pi * i / FFT_BUFFER_SIZE)`).
    pub sintable: [f32; FFT_BUFFER_SIZE / 2],
    /// Precomputed cosine twiddle factors (`cos(2 * pi * i / FFT_BUFFER_SIZE)`).
    pub costable: [f32; FFT_BUFFER_SIZE / 2],
}

/// C-compatible type alias for [`FftState`] (`typedef struct _struct_fft_state fft_state`).
pub type fft_state = FftState;

impl Default for FftState {
    fn default() -> Self {
        Self::new()
    }
}

impl FftState {
    /// Allocates and initializes an [`FftState`] with bit-reversal and trigonometric tables.
    pub fn new() -> Self {
        let mut bit_reverse = [0usize; FFT_BUFFER_SIZE];
        for (i, slot) in bit_reverse.iter_mut().enumerate() {
            *slot = reverse_bits(i);
        }

        let mut costable = [0.0f32; FFT_BUFFER_SIZE / 2];
        let mut sintable = [0.0f32; FFT_BUFFER_SIZE / 2];
        for i in 0..(FFT_BUFFER_SIZE / 2) {
            let j = (2.0 * std::f64::consts::PI * (i as f64) / (FFT_BUFFER_SIZE as f64)) as f32;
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

    /// Executes the full iterative FFT pipeline on fixed-size arrays.
    ///
    /// Populates `output` with squared magnitude intensities for bins `0..=FFT_BUFFER_SIZE / 2`,
    /// scaling the DC (`0`) and Nyquist (`FFT_BUFFER_SIZE / 2`) bins by `1/4` to match
    /// the remaining bins, matching upstream `fft_perform`.
    pub fn perform(
        &mut self,
        input: &[sound_sample; FFT_BUFFER_SIZE],
        output: &mut [f32; FFT_OUTPUT_SIZE],
    ) {
        self.prepare(input);
        self.calculate();
        self.write_output(output);
    }

    /// Executes the FFT pipeline on slices after validating minimum required lengths.
    pub fn perform_slices(
        &mut self,
        input: &[sound_sample],
        output: &mut [f32],
    ) -> VlcResult<()> {
        let input_arr: &[sound_sample; FFT_BUFFER_SIZE] = input
            .get(..FFT_BUFFER_SIZE)
            .and_then(|s| s.try_into().ok())
            .ok_or_else(|| {
                VlcError::InvalidArg(format!(
                    "FFT input slice length {} is smaller than required {}",
                    input.len(),
                    FFT_BUFFER_SIZE
                ))
            })?;

        let output_len = output.len();
        let output_arr: &mut [f32; FFT_OUTPUT_SIZE] = output
            .get_mut(..FFT_OUTPUT_SIZE)
            .and_then(|s| s.try_into().ok())
            .ok_or_else(|| {
                VlcError::InvalidArg(format!(
                    "FFT output slice length {} is smaller than required {}",
                    output_len,
                    FFT_OUTPUT_SIZE
                ))
            })?;

        self.perform(input_arr, output_arr);
        Ok(())
    }

    /// Loads bit-reversed PCM input samples into the complex workspace (`fft_prepare`).
    fn prepare(&mut self, input: &[sound_sample; FFT_BUFFER_SIZE]) {
        for i in 0..FFT_BUFFER_SIZE {
            self.real[i] = input[self.bit_reverse[i]] as f32;
            self.imag[i] = 0.0;
        }
    }

    /// Runs the in-place iterative Cooley-Tukey decimation-in-time FFT (`fft_calculate`).
    fn calculate(&mut self) {
        let mut exchanges: usize = 1;
        let mut factfact: usize = FFT_BUFFER_SIZE / 2;

        for _ in 0..FFT_BUFFER_SIZE_LOG {
            for j in 0..exchanges {
                let fact_real = self.costable[j * factfact];
                let fact_imag = self.sintable[j * factfact];

                let mut k = j;
                while k < FFT_BUFFER_SIZE {
                    let k1 = k + exchanges;
                    let tmp_real = fact_real * self.real[k1] - fact_imag * self.imag[k1];
                    let tmp_imag = fact_real * self.imag[k1] + fact_imag * self.real[k1];
                    self.real[k1] = self.real[k] - tmp_real;
                    self.imag[k1] = self.imag[k] - tmp_imag;
                    self.real[k] += tmp_real;
                    self.imag[k] += tmp_imag;
                    k += exchanges << 1;
                }
            }
            exchanges <<= 1;
            factfact >>= 1;
        }
    }

    /// Computes squared-magnitude intensities for `0..=FFT_BUFFER_SIZE / 2` (`fft_output`).
    fn write_output(&self, output: &mut [f32; FFT_OUTPUT_SIZE]) {
        let half = FFT_BUFFER_SIZE / 2;
        for i in 0..=half {
            let re = self.real[i];
            let im = self.imag[i];
            output[i] = (re * re) + (im * im);
        }
        // Keep constant (DC) and highest-frequency (Nyquist) terms in scale with other bins.
        output[0] /= 4.0;
        output[half] /= 4.0;
    }
}

/// Reverses the lower `FFT_BUFFER_SIZE_LOG` bits of `initial` (`reverseBits`).
const fn reverse_bits(mut initial: usize) -> usize {
    let mut reversed = 0usize;
    let mut loop_idx = 0usize;
    while loop_idx < FFT_BUFFER_SIZE_LOG {
        reversed <<= 1;
        reversed += initial & 1;
        initial >>= 1;
        loop_idx += 1;
    }
    reversed
}

/// Initializes a heap-allocated FFT state (`fft_state *visual_fft_init(void)`).
pub fn visual_fft_init() -> Box<fft_state> {
    Box::new(FftState::new())
}

/// Performs an FFT on `input` (at least `FFT_BUFFER_SIZE` samples) and writes
/// frequency intensities into `output` (at least `FFT_BUFFER_SIZE / 2 + 1` floats)
/// (`void fft_perform(const sound_sample *input, float *output, fft_state *state)`).
///
/// # Panics
/// Panics if `input.len() < FFT_BUFFER_SIZE` or `output.len() < FFT_OUTPUT_SIZE`.
pub fn fft_perform(input: &[sound_sample], output: &mut [f32], state: &mut fft_state) {
    let input_arr: &[sound_sample; FFT_BUFFER_SIZE] = input[..FFT_BUFFER_SIZE]
        .try_into()
        .expect("input slice must contain at least FFT_BUFFER_SIZE samples");
    let output_arr: &mut [f32; FFT_OUTPUT_SIZE] = (&mut output[..FFT_OUTPUT_SIZE])
        .try_into()
        .expect("output slice must have room for FFT_BUFFER_SIZE / 2 + 1 floats");
    state.perform(input_arr, output_arr);
}

/// Releases an FFT state created by [`visual_fft_init`] (`void fft_close(fft_state *state)`).
pub fn fft_close(state: Box<fft_state>) {
    drop(state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_upstream_definitions() {
        assert_eq!(FFT_BUFFER_SIZE_LOG, 9);
        assert_eq!(FFT_BUFFER_SIZE, 512);
        assert_eq!(FFT_OUTPUT_SIZE, 257);
        assert_eq!(FFT_MAX_VALUE_OUTPUT, 256 * 32_767);
        assert_eq!(
            FFT_SCALING_VALUE,
            FFT_MAX_VALUE_OUTPUT * FFT_MAX_VALUE_OUTPUT * 2
        );
    }

    #[test]
    fn init_tables_are_valid_and_close_succeeds() {
        let state = visual_fft_init();
        assert_eq!(state.bit_reverse[0], 0);
        assert_eq!(state.bit_reverse[1], 256);
        assert_eq!(state.bit_reverse[256], 1);
        assert_eq!(state.bit_reverse[511], 511);

        for (i, &rev) in state.bit_reverse.iter().enumerate() {
            assert_eq!(state.bit_reverse[rev], i);
        }

        for i in 0..(FFT_BUFFER_SIZE / 2) {
            let norm_sq = state.costable[i] * state.costable[i]
                + state.sintable[i] * state.sintable[i];
            assert!((norm_sq - 1.0).abs() < 1e-5);
        }

        fft_close(state);
    }

    #[test]
    fn zero_and_dc_signals_produce_expected_intensities() {
        let mut state = visual_fft_init();
        let zeros = [0 as sound_sample; FFT_BUFFER_SIZE];
        let mut output = [1.0f32; FFT_OUTPUT_SIZE];
        fft_perform(&zeros, &mut output, &mut state);
        assert!(output.iter().all(|&v| v == 0.0));

        let dc_amp: sound_sample = 100;
        let dc = [dc_amp; FFT_BUFFER_SIZE];
        fft_perform(&dc, &mut output, &mut state);
        let expected_dc = (256.0f32 * dc_amp as f32).powi(2);
        assert!((output[0] - expected_dc).abs() < 1.0);
        for &bin in &output[1..] {
            assert!(bin < 1e-2);
        }
    }

    #[test]
    fn pure_tone_peaks_at_expected_bin_and_checks_slices() {
        let mut state = visual_fft_init();
        let target_bin = 16usize;
        let mut input = [0 as sound_sample; FFT_BUFFER_SIZE];
        for (n, sample) in input.iter_mut().enumerate() {
            let phase =
                2.0 * std::f64::consts::PI * (target_bin as f64) * (n as f64)
                    / (FFT_BUFFER_SIZE as f64);
            *sample = (10_000.0 * phase.cos()).round() as sound_sample;
        }

        let mut output = [0.0f32; FFT_OUTPUT_SIZE];
        state
            .perform_slices(&input, &mut output)
            .expect("exact slice sizes should succeed");

        let (peak_bin, _) = output
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .unwrap();
        assert_eq!(peak_bin, target_bin);

        let err = state.perform_slices(&input[..10], &mut output).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let err_out = state.perform_slices(&input, &mut output[..10]).unwrap_err();
        assert!(matches!(err_out, VlcError::InvalidArg(_)));
    }
}
