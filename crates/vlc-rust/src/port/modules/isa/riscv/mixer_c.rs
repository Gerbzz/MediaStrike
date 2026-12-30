//! Pure-Rust port of `videolan/vlc` `modules/isa/riscv/mixer.c`
//! (RISC-V V audio volume mixer module).
//!
//! Upstream copyright and license:
//! Copyright (C) 2012, 2022 Rémi Denis-Courmont
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use crate::prelude::*;

/// Module subcategory matching `SUBCAT_AUDIO_AFILTER`.
pub const SUBCAT_AUDIO_AFILTER: &str = "audio_afilter";

/// Module description from `set_description(...)`.
pub const MODULE_DESCRIPTION: &str = "RISC-V V optimisation for audio volume";

/// Module capability from `set_capability("audio volume", 20)`.
pub const MODULE_CAPABILITY: &str = "audio volume";

/// Module priority score from `set_capability("audio volume", 20)`.
pub const MODULE_SCORE: i32 = 20;

/// Unsigned 8-bit PCM (`VLC_CODEC_U8`).
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");

/// Signed 16-bit little-endian PCM (`VLC_CODEC_S16L`).
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
/// Signed 16-bit big-endian PCM (`VLC_CODEC_S16B`).
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");

/// Signed 32-bit little-endian PCM (`VLC_CODEC_S32L`).
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
/// Signed 32-bit big-endian PCM (`VLC_CODEC_S32B`).
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");

/// 32-bit little-endian IEEE float PCM (`VLC_CODEC_F32L`).
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
/// 32-bit big-endian IEEE float PCM (`VLC_CODEC_F32B`).
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// 64-bit little-endian IEEE float PCM (`VLC_CODEC_F64L`).
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
/// 64-bit big-endian IEEE float PCM (`VLC_CODEC_F64B`).
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

/// Native-endian signed 16-bit PCM (`VLC_CODEC_S16N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
/// Native-endian signed 16-bit PCM (`VLC_CODEC_S16N`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;

/// Native-endian signed 32-bit PCM (`VLC_CODEC_S32N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32B;
/// Native-endian signed 32-bit PCM (`VLC_CODEC_S32N`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;

/// Native-endian 32-bit float PCM (`VLC_CODEC_FL32`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
/// Native-endian 32-bit float PCM (`VLC_CODEC_FL32`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

/// Native-endian 64-bit float PCM (`VLC_CODEC_FL64`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64B;
/// Native-endian 64-bit float PCM (`VLC_CODEC_FL64`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;

/// RISC-V ISA extension flags checked by `Probe` (`vlc_CPU_RV_V()` and `vlc_CPU_RV_B()`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct RiscvCpuFeatures {
    /// RISC-V Vector extension (`V`).
    pub rv_v: bool,
    /// RISC-V Bit-manipulation extension (`B`).
    pub rv_b: bool,
}

impl RiscvCpuFeatures {
    /// Creates an explicit RISC-V CPU capability descriptor.
    pub const fn new(rv_v: bool, rv_b: bool) -> Self {
        Self { rv_v, rv_b }
    }

    /// Queries host compile-time RISC-V extension support.
    pub const fn host() -> Self {
        #[cfg(any(target_arch = "riscv32", target_arch = "riscv64"))]
        {
            Self {
                rv_v: cfg!(target_feature = "v"),
                rv_b: cfg!(target_feature = "zba")
                    && cfg!(target_feature = "zbb")
                    && cfg!(target_feature = "zbs"),
            }
        }
        #[cfg(not(any(target_arch = "riscv32", target_arch = "riscv64")))]
        {
            Self {
                rv_v: false,
                rv_b: false,
            }
        }
    }

    /// Returns `true` iff both `RV_V` and `RV_B` are available, matching `!vlc_CPU_RV_V() || !vlc_CPU_RV_B()`.
    pub const fn supports_rvv_mixer(self) -> bool {
        self.rv_v && self.rv_b
    }
}

/// Amplifier callback signature mirroring `void (*amplify)(audio_volume_t *, block_t *, float)`.
pub type AmplifyFn = fn(&mut AudioVolume, &mut VlcFrame, f32);

/// Audio volume context mirroring `struct audio_volume` (`audio_volume_t`).
#[derive(Clone, Debug, Default)]
pub struct AudioVolume {
    /// Audio sample format (`vlc_fourcc_t`).
    pub format: VlcFourcc,
    /// Active amplification callback set by `probe` / `probe_with_features`.
    pub amplify: Option<AmplifyFn>,
}

impl AudioVolume {
    /// Creates a new `AudioVolume` configured for the given sample format.
    pub const fn new(format: VlcFourcc) -> Self {
        Self {
            format,
            amplify: None,
        }
    }

    /// Invokes the probed amplifier callback on `block`.
    pub fn apply(&mut self, block: &mut VlcFrame, amp: f32) -> VlcResult<()> {
        let Some(amplify_fn) = self.amplify else {
            return Err(VlcError::Unsupported(format!(
                "audio volume module not probed for format {}",
                self.format
            )));
        };
        amplify_fn(self, block, amp);
        Ok(())
    }
}

/// Pure-Rust equivalent of `rvv_amplify_f32` (`modules/isa/riscv/rvv_amplify.S`):
/// scales `len / 4` native-endian `f32` samples in-place by `amp`.
pub fn rvv_amplify_f32(buf: &mut [u8], amp: f32) {
    for chunk in buf.chunks_exact_mut(4) {
        let sample = f32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let scaled = sample * amp;
        chunk.copy_from_slice(&scaled.to_ne_bytes());
    }
}

/// Pure-Rust equivalent of `rvv_amplify_f64` (`modules/isa/riscv/rvv_amplify.S`):
/// scales `len / 8` native-endian `f64` samples in-place by `amp`.
pub fn rvv_amplify_f64(buf: &mut [u8], amp: f64) {
    for chunk in buf.chunks_exact_mut(8) {
        let sample = f64::from_ne_bytes([
            chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
        ]);
        let scaled = sample * amp;
        chunk.copy_from_slice(&scaled.to_ne_bytes());
    }
}

/// Pure-Rust equivalent of `rvv_amplify_i16` (`modules/isa/riscv/rvv_amplify.S`):
/// computes `vmulhsu.vx` `(sample as i32 * fixed_amp as i32) >> 16` for `len / 2` `i16` samples.
pub fn rvv_amplify_i16(buf: &mut [u8], fixed_amp: u16) {
    let mul = fixed_amp as i32;
    for chunk in buf.chunks_exact_mut(2) {
        let sample = i16::from_ne_bytes([chunk[0], chunk[1]]);
        let scaled = ((sample as i32 * mul) >> 16) as i16;
        chunk.copy_from_slice(&scaled.to_ne_bytes());
    }
}

/// Pure-Rust equivalent of `rvv_amplify_i32` (`modules/isa/riscv/rvv_amplify.S`):
/// computes `vmulhsu.vx` `(sample as i64 * fixed_amp as i64) >> 32` for `len / 4` `i32` samples.
pub fn rvv_amplify_i32(buf: &mut [u8], fixed_amp: u32) {
    let mul = fixed_amp as i64;
    for chunk in buf.chunks_exact_mut(4) {
        let sample = i32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let scaled = ((sample as i64 * mul) >> 32) as i32;
        chunk.copy_from_slice(&scaled.to_ne_bytes());
    }
}

/// Pure-Rust equivalent of `rvv_amplify_u8` (`modules/isa/riscv/rvv_amplify.S`):
/// computes `vmulhu.vx` `(sample as u16 * fixed_amp as u16) >> 8` for each `u8` sample.
pub fn rvv_amplify_u8(buf: &mut [u8], fixed_amp: u8) {
    let mul = fixed_amp as u16;
    for byte in buf.iter_mut() {
        *byte = ((*byte as u16 * mul) >> 8) as u8;
    }
}

/// Scales `VLC_CODEC_FL32` samples in `block` (`AmplifyFloat`).
pub fn amplify_float(_volume: &mut AudioVolume, block: &mut VlcFrame, amp: f32) {
    if amp != 1.0_f32 {
        rvv_amplify_f32(&mut block.data, amp);
    }
}

/// Scales `VLC_CODEC_FL64` samples in `block` (`AmplifyDouble`).
pub fn amplify_double(_volume: &mut AudioVolume, block: &mut VlcFrame, amp: f32) {
    if amp != 1.0_f32 {
        rvv_amplify_f64(&mut block.data, amp as f64);
    }
}

/// Scales `VLC_CODEC_S16N` samples in `block` (`AmplifyShort`).
pub fn amplify_short(_volume: &mut AudioVolume, block: &mut VlcFrame, amp: f32) {
    let fixed_amp = ((amp * 65_536.0_f32).round() as i64) as u16;
    if amp != 1.0_f32 {
        rvv_amplify_i16(&mut block.data, fixed_amp);
    }
}

/// Scales `VLC_CODEC_S32N` samples in `block` (`AmplifyInt`).
pub fn amplify_int(_volume: &mut AudioVolume, block: &mut VlcFrame, amp: f32) {
    let fixed_amp = ((amp * 4_294_967_296.0_f32).round() as i64) as u32;
    if amp != 1.0_f32 {
        rvv_amplify_i32(&mut block.data, fixed_amp);
    }
}

/// Scales `VLC_CODEC_U8` samples in `block` (`AmplifyByte`).
pub fn amplify_byte(_volume: &mut AudioVolume, block: &mut VlcFrame, amp: f32) {
    let fixed_amp = ((amp * 256.0_f32).round() as i64) as u8;
    if amp != 1.0_f32 {
        rvv_amplify_u8(&mut block.data, fixed_amp);
    }
}

/// Probes the RISC-V V audio volume module against host CPU features (`Probe`).
pub fn probe(volume: &mut AudioVolume) -> VlcResult<()> {
    probe_with_features(volume, RiscvCpuFeatures::host())
}

/// Probes the RISC-V V audio volume module with explicit `RiscvCpuFeatures`.
pub fn probe_with_features(
    volume: &mut AudioVolume,
    cpu: RiscvCpuFeatures,
) -> VlcResult<()> {
    if !cpu.supports_rvv_mixer() {
        return Err(VlcError::Unsupported(
            "RISC-V V and B extensions are required".to_string(),
        ));
    }

    let func: AmplifyFn = match volume.format {
        f if f == VLC_CODEC_FL32 => amplify_float,
        f if f == VLC_CODEC_FL64 => amplify_double,
        f if f == VLC_CODEC_S16N => amplify_short,
        f if f == VLC_CODEC_S32N => amplify_int,
        f if f == VLC_CODEC_U8 => amplify_byte,
        other => {
            return Err(VlcError::Unsupported(format!(
                "unsupported audio format: {other}"
            )));
        }
    };

    volume.amplify = Some(func);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RVVB: RiscvCpuFeatures = RiscvCpuFeatures::new(true, true);

    #[test]
    fn probe_requires_both_rv_v_and_rv_b() {
        let mut vol = AudioVolume::new(VLC_CODEC_FL32);
        assert!(matches!(
            probe_with_features(&mut vol, RiscvCpuFeatures::new(false, true)),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            probe_with_features(&mut vol, RiscvCpuFeatures::new(true, false)),
            Err(VlcError::Unsupported(_))
        ));
        assert!(vol.amplify.is_none());

        assert_eq!(probe_with_features(&mut vol, RVVB), Ok(()));
        assert!(vol.amplify.is_some());

        let mut bad_fmt = AudioVolume::new(VlcFourcc::from_bytes(*b"mp4a"));
        assert!(matches!(
            probe_with_features(&mut bad_fmt, RVVB),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn amplify_float_and_double_scale_and_preserve_unity() {
        let mut vol_f32 = AudioVolume::new(VLC_CODEC_FL32);
        probe_with_features(&mut vol_f32, RVVB).unwrap();

        let mut bytes = Vec::new();
        for s in [1.0_f32, -2.0_f32, 0.5_f32] {
            bytes.extend_from_slice(&s.to_ne_bytes());
        }
        let mut frame = VlcFrame::new(bytes.clone());
        vol_f32.apply(&mut frame, 1.0).unwrap();
        assert_eq!(frame.data, bytes);

        vol_f32.apply(&mut frame, 0.25).unwrap();
        let out_f32: Vec<f32> = frame
            .data
            .chunks_exact(4)
            .map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        assert_eq!(out_f32, vec![0.25, -0.5, 0.125]);

        let mut vol_f64 = AudioVolume::new(VLC_CODEC_FL64);
        probe_with_features(&mut vol_f64, RVVB).unwrap();
        let mut dbytes = Vec::new();
        for s in [4.0_f64, -8.0_f64] {
            dbytes.extend_from_slice(&s.to_ne_bytes());
        }
        let mut dframe = VlcFrame::new(dbytes);
        vol_f64.apply(&mut dframe, 0.5).unwrap();
        let out_f64: Vec<f64> = dframe
            .data
            .chunks_exact(8)
            .map(|c| {
                f64::from_ne_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]])
            })
            .collect();
        assert_eq!(out_f64, vec![2.0, -4.0]);
    }

    #[test]
    fn amplify_fixed_point_formats_i16_i32_u8() {
        let mut vol_s16 = AudioVolume::new(VLC_CODEC_S16N);
        probe_with_features(&mut vol_s16, RVVB).unwrap();
        let mut s16_bytes = Vec::new();
        for s in [1000_i16, -2000_i16, -32768_i16] {
            s16_bytes.extend_from_slice(&s.to_ne_bytes());
        }
        let mut s16_frame = VlcFrame::new(s16_bytes);
        vol_s16.apply(&mut s16_frame, 0.5).unwrap();
        let out_s16: Vec<i16> = s16_frame
            .data
            .chunks_exact(2)
            .map(|c| i16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(out_s16, vec![500, -1000, -16384]);

        let mut vol_s32 = AudioVolume::new(VLC_CODEC_S32N);
        probe_with_features(&mut vol_s32, RVVB).unwrap();
        let mut s32_bytes = Vec::new();
        for s in [1_000_000_i32, -4_000_000_i32] {
            s32_bytes.extend_from_slice(&s.to_ne_bytes());
        }
        let mut s32_frame = VlcFrame::new(s32_bytes);
        vol_s32.apply(&mut s32_frame, 0.5).unwrap();
        let out_s32: Vec<i32> = s32_frame
            .data
            .chunks_exact(4)
            .map(|c| i32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        assert_eq!(out_s32, vec![500_000, -2_000_000]);

        let mut vol_u8 = AudioVolume::new(VLC_CODEC_U8);
        probe_with_features(&mut vol_u8, RVVB).unwrap();
        let mut u8_frame = VlcFrame::new(vec![200, 100, 0]);
        vol_u8.apply(&mut u8_frame, 0.5).unwrap();
        assert_eq!(u8_frame.data, vec![100, 50, 0]);

        // Unity amplification must leave fixed-point data unchanged instead of overflowing fixed_amp.
        let mut unity_u8 = VlcFrame::new(vec![42, 255]);
        vol_u8.apply(&mut unity_u8, 1.0).unwrap();
        assert_eq!(unity_u8.data, vec![42, 255]);
    }
}
