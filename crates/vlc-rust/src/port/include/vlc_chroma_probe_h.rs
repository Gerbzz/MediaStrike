//! Pure-Rust port of `videolan/vlc` `include/vlc_chroma_probe.h` (chroma conversion probing).
//!
//! Upstream provenance: `include/vlc_chroma_probe.h` (videolan/vlc, ~259 LOC).
//! Copyright (C) 2025 VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream VLC provenance.

use std::fmt;

use crate::prelude::*;

/// Maximum number of intermediate conversion steps in a chroma chain
/// (`VLC_CHROMA_CONV_MAX_INDIRECT_STEPS`).
pub const VLC_CHROMA_CONV_MAX_INDIRECT_STEPS: usize = 1;

/// Maximum number of chromas in a conversion chain: `in + out + max_indirect_steps`
/// (`VLC_CHROMA_CONV_CHAIN_COUNT_MAX`).
pub const VLC_CHROMA_CONV_CHAIN_COUNT_MAX: usize = 2 + VLC_CHROMA_CONV_MAX_INDIRECT_STEPS;

/// Only accept YUV output chromas (the input chroma can be RGB)
/// (`VLC_CHROMA_CONV_FLAG_ONLY_YUV`).
pub const VLC_CHROMA_CONV_FLAG_ONLY_YUV: u32 = 0x1;

/// Only accept RGB output chromas (the input chroma can be YUV)
/// (`VLC_CHROMA_CONV_FLAG_ONLY_RGB`).
pub const VLC_CHROMA_CONV_FLAG_ONLY_RGB: u32 = 0x2;

/// Sort results by cost instead of quality
/// (`VLC_CHROMA_CONV_FLAG_SORT_COST`).
pub const VLC_CHROMA_CONV_FLAG_SORT_COST: u32 = 0x4;

/// Recommended cost factor for GPU<->GPU chroma conversions.
pub const VLC_CHROMA_CONV_COST_FACTOR_GPU: f32 = 0.25;

/// Recommended cost factor for SIMD chroma conversions.
pub const VLC_CHROMA_CONV_COST_FACTOR_SIMD: f32 = 0.75;

/// Recommended cost factor for CPU chroma conversions.
pub const VLC_CHROMA_CONV_COST_FACTOR_CPU: f32 = 1.0;

/// VLC module capability name used by `set_callback_chroma_conv_probe`.
pub const VLC_CHROMA_PROBE_CAPABILITY: &str = "chroma probe";

/// VLC module capability priority used by `set_callback_chroma_conv_probe`.
pub const VLC_CHROMA_PROBE_PRIORITY: i32 = 100;

/// Chroma conversion result structure (`struct vlc_chroma_conv_result`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcChromaConvResult {
    /// Array of chromas used to achieve the conversion.
    ///
    /// `chain[0]` is always equal to the `in` argument of probing.
    /// If `out` is valid (non-zero), `chain[chain_count - 1]` equals `out`.
    pub chain: [VlcFourcc; VLC_CHROMA_CONV_CHAIN_COUNT_MAX],
    /// Number of valid chromas in `chain`.
    pub chain_count: usize,
    /// Cost of the full conversion; lower is better.
    pub cost: u32,
    /// Quality of the conversion (0..=100); higher is better.
    ///
    /// A quality of 100 means there is no quality loss.
    pub quality: u32,
}

#[allow(non_camel_case_types)]
pub type vlc_chroma_conv_result = VlcChromaConvResult;

impl Default for VlcChromaConvResult {
    fn default() -> Self {
        Self {
            chain: [VlcFourcc::default(); VLC_CHROMA_CONV_CHAIN_COUNT_MAX],
            chain_count: 0,
            cost: 0,
            quality: 0,
        }
    }
}

impl VlcChromaConvResult {
    /// Construct a validated conversion result from a chroma slice.
    pub fn new(chain: &[VlcFourcc], cost: u32, quality: u32) -> VlcResult<Self> {
        if chain.is_empty() || chain.len() > VLC_CHROMA_CONV_CHAIN_COUNT_MAX {
            return Err(VlcError::InvalidArg(format!(
                "chroma chain length {} outside valid range 1..={}",
                chain.len(),
                VLC_CHROMA_CONV_CHAIN_COUNT_MAX
            )));
        }
        if chain.iter().any(|c| c.0 == 0) {
            return Err(VlcError::InvalidArg(
                "chroma chain cannot contain invalid zero fourcc".to_owned(),
            ));
        }
        let mut arr = [VlcFourcc::default(); VLC_CHROMA_CONV_CHAIN_COUNT_MAX];
        arr[..chain.len()].copy_from_slice(chain);
        Ok(Self {
            chain: arr,
            chain_count: chain.len(),
            cost,
            quality,
        })
    }

    /// Returns the active portion of the conversion chain.
    pub fn chain_slice(&self) -> &[VlcFourcc] {
        let len = self.chain_count.min(VLC_CHROMA_CONV_CHAIN_COUNT_MAX);
        &self.chain[..len]
    }

    /// Returns the input chroma (`chain[0]`), if present.
    pub fn input(&self) -> Option<VlcFourcc> {
        self.chain_slice().first().copied()
    }

    /// Returns the output chroma (`chain[chain_count - 1]`), if present.
    pub fn output(&self) -> Option<VlcFourcc> {
        self.chain_slice().last().copied()
    }

    /// Number of indirect intermediate conversion steps (`chain_count.saturating_sub(2)`).
    pub fn indirect_steps(&self) -> usize {
        self.chain_count.saturating_sub(2)
    }
}

impl fmt::Display for VlcChromaConvResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let slice = self.chain_slice();
        if slice.is_empty() {
            return write!(f, "<empty> (cost: {}, quality: {})", self.cost, self.quality);
        }
        for (idx, fourcc) in slice.iter().enumerate() {
            if idx > 0 {
                write!(f, " -> ")?;
            }
            write!(f, "{fourcc}")?;
        }
        write!(f, " (cost: {}, quality: {})", self.cost, self.quality)
    }
}

/// Format a conversion result into a human-readable string (`vlc_chroma_conv_result_ToString`).
pub fn vlc_chroma_conv_result_to_string(res: &VlcChromaConvResult) -> VlcResult<String> {
    if res.chain_count == 0 || res.chain_count > VLC_CHROMA_CONV_CHAIN_COUNT_MAX {
        return Err(VlcError::InvalidArg(format!(
            "invalid chroma result chain_count {}",
            res.chain_count
        )));
    }
    Ok(res.to_string())
}

/// Chroma conversion entry structure (`struct vlc_chroma_conv_entry`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcChromaConvEntry {
    /// Cost factor: e.g. 0.25 for GPU<->GPU conversions, 0.75 for SIMD, 1.0 for CPU.
    pub cost_factor: f32,
    /// Input chroma.
    pub input: VlcFourcc,
    /// Output chroma.
    pub output: VlcFourcc,
}

#[allow(non_camel_case_types)]
pub type vlc_chroma_conv_entry = VlcChromaConvEntry;

/// Vector of chroma conversion entries (`vlc_chroma_conv_vec`).
pub type VlcChromaConvVec = Vec<VlcChromaConvEntry>;

#[allow(non_camel_case_types)]
pub type vlc_chroma_conv_vec = VlcChromaConvVec;

/// Module probe function signature (`vlc_chroma_conv_probe`).
pub type VlcChromaConvProbeFn = fn(&mut VlcChromaConvVec);

#[allow(non_camel_case_types)]
pub type vlc_chroma_conv_probe_fn = VlcChromaConvProbeFn;

/// Add a chroma conversion entry, and optionally its reverse (`vlc_chroma_conv_add`).
pub fn vlc_chroma_conv_add(
    vec: &mut VlcChromaConvVec,
    cost_factor: f32,
    input: VlcFourcc,
    output: VlcFourcc,
    twoway: bool,
) {
    vec.push(VlcChromaConvEntry {
        cost_factor,
        input,
        output,
    });
    if twoway {
        vec.push(VlcChromaConvEntry {
            cost_factor,
            input: output,
            output: input,
        });
    }
}

/// Add a list of output chromas for a single input chroma
/// (`vlc_chroma_conv_add_in_outarray`).
pub fn vlc_chroma_conv_add_in_outarray(
    vec: &mut VlcChromaConvVec,
    cost_factor: f32,
    input: VlcFourcc,
    out_array: &[VlcFourcc],
) {
    vec.reserve(out_array.len());
    for &output in out_array {
        vec.push(VlcChromaConvEntry {
            cost_factor,
            input,
            output,
        });
    }
}

/// Add a list of input chromas for a single output chroma
/// (`vlc_chroma_conv_add_out_inarray`).
pub fn vlc_chroma_conv_add_out_inarray(
    vec: &mut VlcChromaConvVec,
    cost_factor: f32,
    output: VlcFourcc,
    in_array: &[VlcFourcc],
) {
    vec.reserve(in_array.len());
    for &input in in_array {
        vec.push(VlcChromaConvEntry {
            cost_factor,
            input,
            output,
        });
    }
}

/// Convenience macro matching `vlc_chroma_conv_add_in_outlist(vec, cost_factor, in, ...)`.
#[allow(unused_macros)]
macro_rules! vlc_chroma_conv_add_in_outlist {
    ($vec:expr, $cost_factor:expr, $in_chroma:expr, $($out_chroma:expr),+ $(,)?) => {{
        let out_array = [$($out_chroma),+];
        vlc_chroma_conv_add_in_outarray($vec, $cost_factor, $in_chroma, &out_array);
    }};
}

/// Convenience macro matching `vlc_chroma_conv_add_out_inlist(vec, cost_factor, out, ...)`.
#[allow(unused_macros)]
macro_rules! vlc_chroma_conv_add_out_inlist {
    ($vec:expr, $cost_factor:expr, $out_chroma:expr, $($in_chroma:expr),+ $(,)?) => {{
        let in_array = [$($in_chroma),+];
        vlc_chroma_conv_add_out_inarray($vec, $cost_factor, $out_chroma, &in_array);
    }};
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum ChromaFamily {
    Yuv,
    Rgb,
    Other,
}

const fn fourcc(b: &[u8; 4]) -> VlcFourcc {
    VlcFourcc::from_bytes(*b)
}

fn classify_chroma_family(chroma: VlcFourcc) -> ChromaFamily {
    const YUV_LIST: &[VlcFourcc] = &[
        fourcc(b"I420"),
        fourcc(b"IYUV"),
        fourcc(b"YV12"),
        fourcc(b"NV12"),
        fourcc(b"NV21"),
        fourcc(b"I422"),
        fourcc(b"I444"),
        fourcc(b"I410"),
        fourcc(b"I411"),
        fourcc(b"I440"),
        fourcc(b"YUY2"),
        fourcc(b"YUYV"),
        fourcc(b"UYVY"),
        fourcc(b"YVYU"),
        fourcc(b"VYUY"),
        fourcc(b"P010"),
        fourcc(b"P016"),
        fourcc(b"I0AL"),
        fourcc(b"I0AB"),
        fourcc(b"I2AL"),
        fourcc(b"I4AL"),
        fourcc(b"J420"),
        fourcc(b"J422"),
        fourcc(b"J444"),
        fourcc(b"YUVA"),
        fourcc(b"I40A"),
        fourcc(b"I42A"),
        fourcc(b"GREY"),
    ];
    const RGB_LIST: &[VlcFourcc] = &[
        fourcc(b"RGB2"),
        fourcc(b"RGB3"),
        fourcc(b"RV15"),
        fourcc(b"RV16"),
        fourcc(b"RV24"),
        fourcc(b"RV32"),
        fourcc(b"RGBA"),
        fourcc(b"BGRA"),
        fourcc(b"ARGB"),
        fourcc(b"ABGR"),
        fourcc(b"RGBP"),
        fourcc(b"RGB8"),
        fourcc(b"GBR "),
        fourcc(b"GBRA"),
    ];

    if YUV_LIST.contains(&chroma) {
        ChromaFamily::Yuv
    } else if RGB_LIST.contains(&chroma) {
        ChromaFamily::Rgb
    } else {
        ChromaFamily::Other
    }
}

fn is_cpu_chroma(chroma: VlcFourcc) -> bool {
    matches!(classify_chroma_family(chroma), ChromaFamily::Yuv | ChromaFamily::Rgb)
}

fn matches_output_flags(output: VlcFourcc, flags: u32) -> bool {
    let only_yuv = (flags & VLC_CHROMA_CONV_FLAG_ONLY_YUV) != 0;
    let only_rgb = (flags & VLC_CHROMA_CONV_FLAG_ONLY_RGB) != 0;
    if only_yuv && !only_rgb {
        classify_chroma_family(output) == ChromaFamily::Yuv
    } else if only_rgb && !only_yuv {
        classify_chroma_family(output) == ChromaFamily::Rgb
    } else {
        true
    }
}

fn compute_step_cost(cost_factor: f32, width: u32, height: u32) -> u32 {
    let factor = if cost_factor.is_finite() && cost_factor > 0.0 {
        cost_factor as f64
    } else {
        1.0
    };
    let scale = if width > 0 && height > 0 {
        ((width as f64) * (height as f64) / 1000.0).max(1.0)
    } else {
        100.0
    };
    (factor * scale).round().clamp(1.0, u32::MAX as f64) as u32
}

fn compute_chain_quality(chain: &[VlcFourcc]) -> u32 {
    if chain.len() <= 1 {
        return 100;
    }
    let mut quality: i32 = 100;
    for pair in chain.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if a == b {
            continue;
        }
        let fam_a = classify_chroma_family(a);
        let fam_b = classify_chroma_family(b);
        if fam_a == fam_b && fam_a != ChromaFamily::Other {
            quality -= 5;
        } else {
            quality -= 15;
        }
    }
    if chain.len() > 2 {
        quality -= ((chain.len() - 2) as i32) * 5;
    }
    quality.clamp(1, 100) as u32
}

/// Probe possible chroma conversions across a set of registered conversion entries
/// (`vlc_chroma_conv_Probe` core algorithm).
///
/// - `input`: input chroma to convert from (must be valid / non-zero).
/// - `output`: target chroma to convert to, or `VlcFourcc(0)` to find all reachable outputs.
/// - `width`, `height`: optional video dimensions for finer cost calculation (0 if unknown).
/// - `max_indirect_steps`: must be `<= VLC_CHROMA_CONV_MAX_INDIRECT_STEPS`; lowered to 0
///   automatically when both `input` and `output` are CPU chromas.
/// - `flags`: bitwise combination of `VLC_CHROMA_CONV_FLAG_*`.
pub fn vlc_chroma_conv_probe(
    entries: &[VlcChromaConvEntry],
    input: VlcFourcc,
    output: VlcFourcc,
    width: u32,
    height: u32,
    max_indirect_steps: u32,
    flags: u32,
) -> VlcResult<Vec<VlcChromaConvResult>> {
    if input.0 == 0 {
        return Err(VlcError::InvalidArg(
            "input chroma must be a valid non-zero fourcc".to_owned(),
        ));
    }
    if max_indirect_steps as usize > VLC_CHROMA_CONV_MAX_INDIRECT_STEPS {
        return Err(VlcError::InvalidArg(format!(
            "max_indirect_steps ({max_indirect_steps}) exceeds maximum ({VLC_CHROMA_CONV_MAX_INDIRECT_STEPS})"
        )));
    }
    let only_yuv = (flags & VLC_CHROMA_CONV_FLAG_ONLY_YUV) != 0;
    let only_rgb = (flags & VLC_CHROMA_CONV_FLAG_ONLY_RGB) != 0;
    if only_yuv && only_rgb {
        return Err(VlcError::InvalidArg(
            "VLC_CHROMA_CONV_FLAG_ONLY_YUV and VLC_CHROMA_CONV_FLAG_ONLY_RGB are mutually exclusive"
                .to_owned(),
        ));
    }

    let effective_indirect_steps = if output.0 != 0 && is_cpu_chroma(input) && is_cpu_chroma(output)
    {
        0
    } else {
        max_indirect_steps as usize
    };

    let mut results = Vec::new();

    // Direct conversions (0 indirect steps): input -> dst.
    for entry in entries {
        if entry.input != input || entry.output.0 == 0 {
            continue;
        }
        if output.0 != 0 && entry.output != output {
            continue;
        }
        if !matches_output_flags(entry.output, flags) {
            continue;
        }
        let chain = [input, entry.output];
        let cost = compute_step_cost(entry.cost_factor, width, height);
        let quality = compute_chain_quality(&chain);
        results.push(VlcChromaConvResult::new(&chain, cost, quality)?);
    }

    // Indirect conversions (1..=effective_indirect_steps): input -> mid -> dst.
    if effective_indirect_steps >= 1 {
        for first in entries {
            if first.input != input || first.output.0 == 0 || first.output == input {
                continue;
            }
            if output.0 != 0 && first.output == output {
                continue;
            }
            let first_cost = compute_step_cost(first.cost_factor, width, height);

            for second in entries {
                if second.input != first.output || second.output.0 == 0 {
                    continue;
                }
                if second.output == input || second.output == first.output {
                    continue;
                }
                if output.0 != 0 && second.output != output {
                    continue;
                }
                if !matches_output_flags(second.output, flags) {
                    continue;
                }
                let chain = [input, first.output, second.output];
                let second_cost = compute_step_cost(second.cost_factor, width, height);
                let total_cost = first_cost.saturating_add(second_cost);
                let quality = compute_chain_quality(&chain);
                results.push(VlcChromaConvResult::new(&chain, total_cost, quality)?);
            }
        }
    }

    let sort_by_cost = (flags & VLC_CHROMA_CONV_FLAG_SORT_COST) != 0;
    results.sort_by(|a, b| {
        if sort_by_cost {
            a.cost
                .cmp(&b.cost)
                .then_with(|| b.quality.cmp(&a.quality))
                .then_with(|| a.chain_count.cmp(&b.chain_count))
        } else {
            b.quality
                .cmp(&a.quality)
                .then_with(|| a.cost.cmp(&b.cost))
                .then_with(|| a.chain_count.cmp(&b.chain_count))
        }
    });

    Ok(results)
}

/// Run one or more probe callbacks to populate entries, then execute `vlc_chroma_conv_probe`.
pub fn vlc_chroma_conv_probe_with_callbacks(
    callbacks: &[VlcChromaConvProbeFn],
    input: VlcFourcc,
    output: VlcFourcc,
    width: u32,
    height: u32,
    max_indirect_steps: u32,
    flags: u32,
) -> VlcResult<Vec<VlcChromaConvResult>> {
    let mut entries = VlcChromaConvVec::new();
    for cb in callbacks {
        cb(&mut entries);
    }
    vlc_chroma_conv_probe(
        &entries,
        input,
        output,
        width,
        height,
        max_indirect_steps,
        flags,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
    const NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
    const RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
    const BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
    const VAOP: VlcFourcc = VlcFourcc::from_bytes(*b"VAOP");

    #[test]
    fn constants_and_entry_helpers() {
        assert_eq!(VLC_CHROMA_CONV_MAX_INDIRECT_STEPS, 1);
        assert_eq!(VLC_CHROMA_CONV_CHAIN_COUNT_MAX, 3);

        let mut vec = VlcChromaConvVec::new();
        vlc_chroma_conv_add(&mut vec, VLC_CHROMA_CONV_COST_FACTOR_SIMD, I420, NV12, true);
        assert_eq!(vec.len(), 2);
        assert_eq!(vec[0].input, I420);
        assert_eq!(vec[0].output, NV12);
        assert_eq!(vec[1].input, NV12);
        assert_eq!(vec[1].output, I420);

        vlc_chroma_conv_add_in_outlist!(&mut vec, VLC_CHROMA_CONV_COST_FACTOR_CPU, I420, RGBA, BGRA);
        vlc_chroma_conv_add_out_inlist!(&mut vec, VLC_CHROMA_CONV_COST_FACTOR_GPU, VAOP, NV12, RGBA);
        assert_eq!(vec.len(), 6);
        assert_eq!(vec[2].input, I420);
        assert_eq!(vec[3].output, BGRA);
        assert_eq!(vec[4].input, NV12);
        assert_eq!(vec[4].output, VAOP);
        assert_eq!(vec[5].input, RGBA);
        assert_eq!(vec[5].output, VAOP);
    }

    #[test]
    fn probe_sorting_and_flags() {
        let mut vec = VlcChromaConvVec::new();
        vlc_chroma_conv_add(&mut vec, VLC_CHROMA_CONV_COST_FACTOR_CPU, I420, NV12, false);
        vlc_chroma_conv_add(&mut vec, VLC_CHROMA_CONV_COST_FACTOR_GPU, I420, RGBA, false);

        // Quality-sorted default: I420 -> NV12 (YUV->YUV) outranks I420 -> RGBA (YUV->RGB).
        let by_quality =
            vlc_chroma_conv_probe(&vec, I420, VlcFourcc(0), 1920, 1080, 1, 0).unwrap();
        assert_eq!(by_quality.len(), 2);
        assert_eq!(by_quality[0].output(), Some(NV12));
        assert!(by_quality[0].quality > by_quality[1].quality);

        // Cost-sorted: GPU-factor entry (I420 -> RGBA) has lower cost.
        let by_cost = vlc_chroma_conv_probe(
            &vec,
            I420,
            VlcFourcc(0),
            1920,
            1080,
            1,
            VLC_CHROMA_CONV_FLAG_SORT_COST,
        )
        .unwrap();
        assert_eq!(by_cost[0].output(), Some(RGBA));
        assert!(by_cost[0].cost < by_cost[1].cost);

        // ONLY_RGB filter restricts results to RGB outputs.
        let only_rgb = vlc_chroma_conv_probe(
            &vec,
            I420,
            VlcFourcc(0),
            0,
            0,
            0,
            VLC_CHROMA_CONV_FLAG_ONLY_RGB,
        )
        .unwrap();
        assert_eq!(only_rgb.len(), 1);
        assert_eq!(only_rgb[0].output(), Some(RGBA));
    }

    #[test]
    fn probe_indirect_chain_and_cpu_bypass() {
        fn populate(vec: &mut VlcChromaConvVec) {
            vlc_chroma_conv_add(vec, VLC_CHROMA_CONV_COST_FACTOR_GPU, VAOP, NV12, false);
            vlc_chroma_conv_add(vec, VLC_CHROMA_CONV_COST_FACTOR_SIMD, NV12, RGBA, false);
            vlc_chroma_conv_add(vec, VLC_CHROMA_CONV_COST_FACTOR_CPU, I420, NV12, false);
        }

        // GPU/other input -> CPU output uses 1 indirect step: VAOP -> NV12 -> RGBA.
        let indirect = vlc_chroma_conv_probe_with_callbacks(
            &[populate],
            VAOP,
            RGBA,
            1280,
            720,
            1,
            0,
        )
        .unwrap();
        assert_eq!(indirect.len(), 1);
        assert_eq!(indirect[0].chain_slice(), &[VAOP, NV12, RGBA]);
        assert_eq!(indirect[0].indirect_steps(), 1);

        let formatted = vlc_chroma_conv_result_to_string(&indirect[0]).unwrap();
        assert!(formatted.contains("VAOP -> NV12 -> RGBA"));

        // Both input (I420) and output (RGBA) are CPU chromas -> indirect steps lowered to 0.
        let cpu_only = vlc_chroma_conv_probe_with_callbacks(
            &[populate],
            I420,
            RGBA,
            1280,
            720,
            1,
            0,
        )
        .unwrap();
        assert!(cpu_only.is_empty());
    }

    #[test]
    fn probe_validation_errors() {
        let entries = VlcChromaConvVec::new();
        assert!(matches!(
            vlc_chroma_conv_probe(&entries, VlcFourcc(0), I420, 0, 0, 0, 0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_chroma_conv_probe(&entries, I420, NV12, 0, 0, 2, 0),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_chroma_conv_probe(
                &entries,
                I420,
                VlcFourcc(0),
                0,
                0,
                0,
                VLC_CHROMA_CONV_FLAG_ONLY_YUV | VLC_CHROMA_CONV_FLAG_ONLY_RGB
            ),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
