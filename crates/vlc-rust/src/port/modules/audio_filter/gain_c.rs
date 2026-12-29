//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/gain.c` (gain control filter).
//!
//! Upstream provenance:
//! - File: `modules/audio_filter/gain.c`
//! - Copyright (C) 2012 VLC authors and VideoLAN
//! - Authors: Ludovic Fauvet <etix@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Module name matching `modules/audio_filter/gain.c`.
pub const MODULE_NAME: &str = "gain";
/// Short display name (`set_shortname( N_("Gain") )`).
pub const MODULE_SHORTNAME: &str = "Gain";
/// Module description (`set_description( N_("Gain control filter") )`).
pub const MODULE_DESCRIPTION: &str = "Gain control filter";
/// Module capability (`set_capability( "audio filter", 0 )`).
pub const MODULE_CAPABILITY: &str = "audio filter";
/// Module capability priority score.
pub const MODULE_SCORE: i32 = 0;

/// Configuration variable name for the gain multiplier (`"gain-value"`).
pub const CFG_GAIN_VALUE: &str = "gain-value";
/// Default gain multiplier (`1.0`).
pub const DEFAULT_GAIN_VALUE: f32 = 1.0;
/// Configuration label (`GAIN_VALUE_TEXT`).
pub const GAIN_VALUE_TEXT: &str = "Gain multiplier";
/// Configuration help text (`GAIN_VALUE_LONGTEXT`).
pub const GAIN_VALUE_LONGTEXT: &str = "Increase or decrease the gain (default 1.0)";

/// VLC audio filter subcategory identifier (`SUBCAT_AUDIO_AFILTER`).
pub const SUBCAT_AUDIO_AFILTER: i32 = 204;

/// Common VLC PCM/float audio fourcc codes handled by `"audio volume"` modules.
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"fl32");
pub const VLC_CODEC_FL64: VlcFourcc = VlcFourcc::from_bytes(*b"fl64");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");

/// Static module descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleDescriptor {
    pub name: &'static str,
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: i32,
    pub capability: &'static str,
    pub score: i32,
    pub gain_var_name: &'static str,
    pub gain_default: f32,
    pub gain_text: &'static str,
    pub gain_longtext: &'static str,
}

/// Returns the static descriptor for the `gain` audio filter module.
pub const fn module_descriptor() -> ModuleDescriptor {
    ModuleDescriptor {
        name: MODULE_NAME,
        shortname: MODULE_SHORTNAME,
        description: MODULE_DESCRIPTION,
        subcategory: SUBCAT_AUDIO_AFILTER,
        capability: MODULE_CAPABILITY,
        score: MODULE_SCORE,
        gain_var_name: CFG_GAIN_VALUE,
        gain_default: DEFAULT_GAIN_VALUE,
        gain_text: GAIN_VALUE_TEXT,
        gain_longtext: GAIN_VALUE_LONGTEXT,
    }
}

/// Audio format metadata mirroring VLC's `audio_format_t` (`p_filter->fmt_in.audio`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AudioFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_channels: u16,
    pub i_physical_channels: u32,
    pub i_bitspersample: u16,
    pub i_blockalign: u16,
}

impl AudioFormat {
    /// Creates an `AudioFormat` for the given codec fourcc, sample rate, and channel count.
    pub const fn new(i_format: VlcFourcc, i_rate: u32, i_channels: u16) -> Self {
        let bits: u16 = match i_format.0 {
            x if x == VLC_CODEC_FL64.0 => 64,
            x if x == VLC_CODEC_FL32.0 || x == VLC_CODEC_S32L.0 => 32,
            x if x == VLC_CODEC_S16L.0 => 16,
            x if x == VLC_CODEC_S8.0 || x == VLC_CODEC_U8.0 => 8,
            _ => 0,
        };
        let blockalign = (bits / 8).saturating_mul(i_channels);
        Self {
            i_format,
            i_rate,
            i_channels,
            i_physical_channels: 0,
            i_bitspersample: bits,
            i_blockalign: blockalign,
        }
    }
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self::new(VLC_CODEC_FL32, 48_000, 2)
    }
}

/// Amplification callback signature matching `audio_volume_t::amplify`.
pub type AmplifyFn = fn(&mut AudioVolume, &mut VlcFrame, f32);

/// Audio volume context mirroring VLC's `audio_volume_t`.
#[derive(Copy, Clone)]
pub struct AudioVolume {
    pub format: VlcFourcc,
    pub amplify: Option<AmplifyFn>,
}

impl std::fmt::Debug for AudioVolume {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioVolume")
            .field("format", &self.format)
            .field("has_amplify", &self.amplify.is_some())
            .finish()
    }
}

impl PartialEq for AudioVolume {
    fn eq(&self, other: &Self) -> bool {
        self.format == other.format && self.amplify.is_some() == other.amplify.is_some()
    }
}

impl AudioVolume {
    /// Creates an uninitialized `AudioVolume` for `format`.
    pub const fn new(format: VlcFourcc) -> Self {
        Self {
            format,
            amplify: None,
        }
    }

    /// Invokes the bound `"audio volume"` amplifier on `block` with multiplier `gain`.
    pub fn amplify(&mut self, block: &mut VlcFrame, gain: f32) -> VlcResult<()> {
        let Some(func) = self.amplify else {
            return Err(VlcError::Generic(
                "audio volume module has no amplify callback".to_string(),
            ));
        };
        func(self, block, gain);
        Ok(())
    }
}

/// Private filter state mirroring `filter_sys_t` in `modules/audio_filter/gain.c`.
#[derive(Debug, Clone, PartialEq)]
pub struct FilterSys {
    pub volume: AudioVolume,
    pub f_gain: f32,
    pub module: Option<String>,
}

/// Pure-Rust representation of an opened VLC `gain` audio filter (`filter_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct GainFilter {
    pub fmt_in: AudioFormat,
    pub fmt_out: AudioFormat,
    pub sys: Option<FilterSys>,
    pub logs: Vec<String>,
}

/// Amplifies little-endian 32-bit float (`fl32`) samples in place.
fn amplify_fl32(_volume: &mut AudioVolume, block: &mut VlcFrame, gain: f32) {
    for chunk in block.data.chunks_exact_mut(4) {
        let sample = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let scaled = (sample * gain).to_le_bytes();
        chunk.copy_from_slice(&scaled);
    }
}

/// Amplifies little-endian 64-bit float (`fl64`) samples in place.
fn amplify_fl64(_volume: &mut AudioVolume, block: &mut VlcFrame, gain: f32) {
    let gain_f64 = f64::from(gain);
    for chunk in block.data.chunks_exact_mut(8) {
        let sample = f64::from_le_bytes([
            chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
        ]);
        let scaled = (sample * gain_f64).to_le_bytes();
        chunk.copy_from_slice(&scaled);
    }
}

/// Amplifies little-endian signed 16-bit PCM (`s16l`) samples with saturation.
fn amplify_s16l(_volume: &mut AudioVolume, block: &mut VlcFrame, gain: f32) {
    let gain_f64 = f64::from(gain);
    for chunk in block.data.chunks_exact_mut(2) {
        let sample = i16::from_le_bytes([chunk[0], chunk[1]]);
        let scaled = (f64::from(sample) * gain_f64)
            .round()
            .clamp(f64::from(i16::MIN), f64::from(i16::MAX)) as i16;
        chunk.copy_from_slice(&scaled.to_le_bytes());
    }
}

/// Amplifies little-endian signed 32-bit PCM (`s32l`) samples with saturation.
fn amplify_s32l(_volume: &mut AudioVolume, block: &mut VlcFrame, gain: f32) {
    let gain_f64 = f64::from(gain);
    for chunk in block.data.chunks_exact_mut(4) {
        let sample = i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let scaled = (f64::from(sample) * gain_f64)
            .round()
            .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32;
        chunk.copy_from_slice(&scaled.to_le_bytes());
    }
}

/// Amplifies signed 8-bit PCM (`s8`) samples with saturation.
fn amplify_s8(_volume: &mut AudioVolume, block: &mut VlcFrame, gain: f32) {
    let gain_f64 = f64::from(gain);
    for byte in &mut block.data {
        let sample = *byte as i8;
        let scaled = (f64::from(sample) * gain_f64)
            .round()
            .clamp(f64::from(i8::MIN), f64::from(i8::MAX)) as i8;
        *byte = scaled as u8;
    }
}

/// Amplifies unsigned 8-bit PCM (`u8`) samples centered at 128 with saturation.
fn amplify_u8(_volume: &mut AudioVolume, block: &mut VlcFrame, gain: f32) {
    let gain_f64 = f64::from(gain);
    for byte in &mut block.data {
        let centered = f64::from(*byte) - 128.0;
        let scaled = (centered * gain_f64 + 128.0).round().clamp(0.0, 255.0) as u8;
        *byte = scaled;
    }
}

/// Resolves the built-in `"audio volume"` module for `volume.format`, mirroring
/// `module_need(&p_sys->volume, "audio volume", NULL, false)`.
pub fn default_volume_module_need(volume: &mut AudioVolume) -> Option<&'static str> {
    match volume.format {
        f if f == VLC_CODEC_FL32 => {
            volume.amplify = Some(amplify_fl32);
            Some("float_mixer")
        }
        f if f == VLC_CODEC_FL64 => {
            volume.amplify = Some(amplify_fl64);
            Some("float_mixer")
        }
        f if f == VLC_CODEC_S16L => {
            volume.amplify = Some(amplify_s16l);
            Some("integer_mixer")
        }
        f if f == VLC_CODEC_S32L => {
            volume.amplify = Some(amplify_s32l);
            Some("integer_mixer")
        }
        f if f == VLC_CODEC_S8 => {
            volume.amplify = Some(amplify_s8);
            Some("integer_mixer")
        }
        f if f == VLC_CODEC_U8 => {
            volume.amplify = Some(amplify_u8);
            Some("integer_mixer")
        }
        _ => None,
    }
}

/// Reads an inherited float variable from parent object variables, falling back to `default`.
pub fn var_inherit_float(
    parent_vars: Option<&HashMap<String, VlcValue>>,
    name: &str,
    default: f32,
) -> f32 {
    let Some(vars) = parent_vars else {
        return default;
    };
    match vars.get(name) {
        Some(VlcValue::Float(v)) => *v,
        Some(VlcValue::Int(v)) => *v as f32,
        _ => default,
    }
}

/// Initializes the gain filter (`Open` in `modules/audio_filter/gain.c`) using the
/// default `"audio volume"` module resolver.
pub fn open(
    fmt_in: AudioFormat,
    parent_vars: Option<&HashMap<String, VlcValue>>,
) -> VlcResult<GainFilter> {
    open_with_resolver(fmt_in, parent_vars, |vol| {
        default_volume_module_need(vol).map(str::to_string)
    })
}

/// Initializes the gain filter (`Open` in `modules/audio_filter/gain.c`) using a custom
/// `"audio volume"` module resolver callback.
pub fn open_with_resolver<F>(
    fmt_in: AudioFormat,
    parent_vars: Option<&HashMap<String, VlcValue>>,
    mut volume_module_need: F,
) -> VlcResult<GainFilter>
where
    F: FnMut(&mut AudioVolume) -> Option<String>,
{
    let mut volume = AudioVolume::new(fmt_in.i_format);
    let Some(module_name) = volume_module_need(&mut volume) else {
        return Err(VlcError::Generic("unsupported format".to_string()));
    };
    if volume.amplify.is_none() {
        return Err(VlcError::Generic("unsupported format".to_string()));
    }

    let f_gain = var_inherit_float(parent_vars, CFG_GAIN_VALUE, DEFAULT_GAIN_VALUE);
    let logs = vec![format!("gain multiplier sets to {:.2}x", f_gain)];

    let sys = FilterSys {
        volume,
        f_gain,
        module: Some(module_name),
    };

    Ok(GainFilter {
        fmt_in,
        fmt_out: fmt_in,
        sys: Some(sys),
        logs,
    })
}

impl GainFilter {
    /// Processes a sample buffer (`Process` in `modules/audio_filter/gain.c`).
    pub fn process(&mut self, mut block: VlcFrame) -> VlcResult<VlcFrame> {
        self.process_in_place(&mut block)?;
        Ok(block)
    }

    /// Processes a sample buffer in place, scaling samples by `f_gain`.
    pub fn process_in_place(&mut self, block: &mut VlcFrame) -> VlcResult<()> {
        let Some(sys) = self.sys.as_mut() else {
            return Err(VlcError::NoObj);
        };
        sys.volume.amplify(block, sys.f_gain)
    }

    /// Returns the active gain multiplier (`f_gain`), if the filter is open.
    pub fn gain(&self) -> Option<f32> {
        self.sys.as_ref().map(|sys| sys.f_gain)
    }

    /// Updates the gain multiplier (`f_gain`) at runtime.
    pub fn set_gain(&mut self, gain: f32) -> VlcResult<()> {
        let Some(sys) = self.sys.as_mut() else {
            return Err(VlcError::NoObj);
        };
        sys.f_gain = gain;
        self.logs
            .push(format!("gain multiplier sets to {:.2}x", sys.f_gain));
        Ok(())
    }

    /// Closes the filter and releases the `"audio volume"` module (`Close` in `gain.c`).
    pub fn close(mut self) {
        self.close_in_place();
    }

    /// Releases internal state while keeping the struct inspectable if needed.
    pub fn close_in_place(&mut self) {
        if let Some(mut sys) = self.sys.take() {
            sys.module = None;
            sys.volume.amplify = None;
        }
    }
}

impl Drop for GainFilter {
    fn drop(&mut self) {
        self.close_in_place();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame_from_f32(samples: &[f32]) -> VlcFrame {
        let mut data = Vec::with_capacity(samples.len() * 4);
        for &s in samples {
            data.extend_from_slice(&s.to_le_bytes());
        }
        let mut frame = VlcFrame::new(data);
        frame.pts = vlc_tick_from_ms(40);
        frame.dts = vlc_tick_from_ms(40);
        frame.length = vlc_tick_from_ms(20);
        frame.flags = 0x1;
        frame.nb_samples = samples.len() as u32;
        frame
    }

    fn f32_from_frame(frame: &VlcFrame) -> Vec<f32> {
        frame
            .data
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    }

    #[test]
    fn module_descriptor_and_default_gain() {
        let desc = module_descriptor();
        assert_eq!(desc.name, "gain");
        assert_eq!(desc.shortname, "Gain");
        assert_eq!(desc.capability, "audio filter");
        assert_eq!(desc.score, 0);
        assert_eq!(desc.gain_var_name, "gain-value");
        assert_eq!(desc.gain_default, 1.0);

        let fmt = AudioFormat::new(VLC_CODEC_FL32, 48_000, 2);
        let filter = open(fmt, None).expect("fl32 should open");
        assert_eq!(filter.fmt_out, fmt);
        assert_eq!(filter.gain(), Some(1.0));
        assert_eq!(filter.logs, vec!["gain multiplier sets to 1.00x"]);
    }

    #[test]
    fn open_rejects_unsupported_format() {
        let ac3 = VlcFourcc::from_bytes(*b"a52 ");
        let fmt = AudioFormat::new(ac3, 48_000, 6);
        let err = open(fmt, None).expect_err("compressed format must be rejected");
        assert_eq!(err, VlcError::Generic("unsupported format".to_string()));
    }

    #[test]
    fn process_amplifies_fl32_and_s16l_with_clipping() {
        let mut vars = HashMap::new();
        vars.insert(CFG_GAIN_VALUE.to_string(), VlcValue::Float(1.5));

        let fmt_fl32 = AudioFormat::new(VLC_CODEC_FL32, 44_100, 2);
        let mut flt = open(fmt_fl32, Some(&vars)).expect("open fl32");
        let input = frame_from_f32(&[0.5, -0.25, 0.0, 0.25]);
        let out = flt.process(input.clone()).expect("process fl32");
        assert_eq!(out.pts, input.pts);
        assert_eq!(out.dts, input.dts);
        assert_eq!(out.length, input.length);
        assert_eq!(out.flags, input.flags);
        assert_eq!(out.nb_samples, input.nb_samples);
        assert_eq!(f32_from_frame(&out), vec![0.75, -0.375, 0.0, 0.375]);

        vars.insert(CFG_GAIN_VALUE.to_string(), VlcValue::Float(2.0));
        let fmt_s16l = AudioFormat::new(VLC_CODEC_S16L, 48_000, 1);
        let mut flt_s16 = open(fmt_s16l, Some(&vars)).expect("open s16l");
        let mut s16_bytes = Vec::new();
        for s in [1000_i16, 20_000, -25_000] {
            s16_bytes.extend_from_slice(&s.to_le_bytes());
        }
        let s16_out = flt_s16
            .process(VlcFrame::new(s16_bytes))
            .expect("process s16l");
        let decoded: Vec<i16> = s16_out
            .data
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(decoded, vec![2000, i16::MAX, i16::MIN]);
    }

    #[test]
    fn custom_volume_module_and_close() {
        fn custom_amplify(_vol: &mut AudioVolume, block: &mut VlcFrame, gain: f32) {
            for b in &mut block.data {
                *b = ((*b as f32) * gain).round().clamp(0.0, 255.0) as u8;
            }
        }

        let custom_fmt = VlcFourcc::from_bytes(*b"cust");
        let fmt = AudioFormat::new(custom_fmt, 48_000, 1);
        let mut vars = HashMap::new();
        vars.insert(CFG_GAIN_VALUE.to_string(), VlcValue::Float(2.0));

        let mut flt = open_with_resolver(fmt, Some(&vars), |vol| {
            vol.amplify = Some(custom_amplify);
            Some("custom_volume".to_string())
        })
        .expect("custom resolver should succeed");

        let out = flt.process(VlcFrame::new(vec![10, 100, 200])).unwrap();
        assert_eq!(out.data, vec![20, 200, 255]);

        flt.close_in_place();
        assert_eq!(flt.gain(), None);
        assert_eq!(
            flt.process(VlcFrame::new(vec![1])).unwrap_err(),
            VlcError::NoObj
        );
    }
}
