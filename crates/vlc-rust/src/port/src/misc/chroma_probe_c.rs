//! Pure-Rust port of `videolan/vlc` `src/misc/chroma_probe.c` (and its
//! companion interface in `include/vlc_chroma_probe.h`).
//!
//! Upstream provenance:
//! - Source: `src/misc/chroma_probe.c` (Copyright (C) 2025 VLC authors and VideoLAN)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements breadth-first search (BFS) chroma conversion chain probing,
//! pixel bandwidth cost estimation, color-depth/subsampling quality scoring,
//! result sorting, deduplication, and string formatting.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Maximum number of indirect conversion steps (`VLC_CHROMA_CONV_MAX_INDIRECT_STEPS`).
pub const VLC_CHROMA_CONV_MAX_INDIRECT_STEPS: usize = 1;

/// Maximum number of chromas in a conversion chain (`VLC_CHROMA_CONV_CHAIN_COUNT_MAX`).
pub const VLC_CHROMA_CONV_CHAIN_COUNT_MAX: usize = 2 + VLC_CHROMA_CONV_MAX_INDIRECT_STEPS;

/// Only accept YUV output chromas (`VLC_CHROMA_CONV_FLAG_ONLY_YUV`).
pub const VLC_CHROMA_CONV_FLAG_ONLY_YUV: u32 = 0x1;

/// Only accept RGB output chromas (`VLC_CHROMA_CONV_FLAG_ONLY_RGB`).
pub const VLC_CHROMA_CONV_FLAG_ONLY_RGB: u32 = 0x2;

/// Sort results by cost instead of quality (`VLC_CHROMA_CONV_FLAG_SORT_COST`).
pub const VLC_CHROMA_CONV_FLAG_SORT_COST: u32 = 0x4;

/// Default fallback video width when `0` is passed to [`vlc_chroma_conv_probe`].
const DEFAULT_PROBE_WIDTH: u32 = 3840;

/// Default fallback video height when `0` is passed to [`vlc_chroma_conv_probe`].
const DEFAULT_PROBE_HEIGHT: u32 = 2160;

/// Chroma subtype (`enum vlc_chroma_subtype`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcChromaSubtype {
    #[default]
    Other,
    Yuv444,
    Yuv440,
    Yuv422,
    Yuv420,
    Yuv411,
    Yuv410,
    Yuv211,
    Rgb,
    Grey,
}

/// Plane scaling factors (`vlc_chroma_description_t::p[i]`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcChromaPlane {
    pub w: VlcRational,
    pub h: VlcRational,
}

impl VlcChromaPlane {
    pub const fn new(w: VlcRational, h: VlcRational) -> Self {
        Self { w, h }
    }
}

/// Chroma format description (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcChromaDescription {
    pub fcc: VlcFourcc,
    pub subtype: VlcChromaSubtype,
    pub plane_count: u32,
    pub p: [VlcChromaPlane; 4],
    pub pixel_size: u32,
    pub pixel_bits: u32,
    pub color_bits: f32,
}

impl Default for VlcChromaDescription {
    fn default() -> Self {
        Self {
            fcc: VlcFourcc(0),
            subtype: VlcChromaSubtype::Other,
            plane_count: 0,
            p: [VlcChromaPlane::default(); 4],
            pixel_size: 0,
            pixel_bits: 0,
            color_bits: 0.0,
        }
    }
}

impl VlcChromaDescription {
    /// Returns `true` if the chroma description represents a YUV subtype
    /// (`vlc_chroma_description_IsYUV`).
    pub const fn is_yuv(&self) -> bool {
        matches!(
            self.subtype,
            VlcChromaSubtype::Yuv444
                | VlcChromaSubtype::Yuv440
                | VlcChromaSubtype::Yuv422
                | VlcChromaSubtype::Yuv420
                | VlcChromaSubtype::Yuv410
                | VlcChromaSubtype::Yuv411
                | VlcChromaSubtype::Yuv211
        )
    }

    /// Computes average usable bits per pixel for CPU chromas (`vlc_fourcc_GetChromaBPP`).
    /// Returns `0` for opaque or compressed chromas (`plane_count == 0`).
    pub fn bpp(&self) -> u32 {
        if self.plane_count == 0 {
            return 0;
        }
        let planes = (self.plane_count as usize).min(self.p.len());
        let mut bpp: u64 = 0;
        for plane in &self.p[..planes] {
            let den = (plane.h.den as u64) * (plane.w.den as u64);
            if den == 0 {
                continue;
            }
            bpp += 2 * (self.pixel_bits as u64) * (plane.h.num as u64) * (plane.w.num as u64) / den;
        }
        (bpp / 2) as u32
    }
}

/// Trait providing `vlc_fourcc_GetChromaDescription` lookups.
pub trait ChromaDescLookup {
    fn get_chroma_description(&self, fcc: VlcFourcc) -> Option<VlcChromaDescription>;
}

impl<F> ChromaDescLookup for F
where
    F: Fn(VlcFourcc) -> Option<VlcChromaDescription>,
{
    fn get_chroma_description(&self, fcc: VlcFourcc) -> Option<VlcChromaDescription> {
        self(fcc)
    }
}

impl ChromaDescLookup for HashMap<VlcFourcc, VlcChromaDescription> {
    fn get_chroma_description(&self, fcc: VlcFourcc) -> Option<VlcChromaDescription> {
        self.get(&fcc).copied()
    }
}

/// Returns `true` if `fcc` is described as a YUV chroma (`vlc_fourcc_IsYUV`).
pub fn vlc_fourcc_is_yuv<D: ChromaDescLookup + ?Sized>(fcc: VlcFourcc, desc_lookup: &D) -> bool {
    desc_lookup
        .get_chroma_description(fcc)
        .is_some_and(|d| d.is_yuv())
}

/// Returns the average usable bits per pixel for `fcc` (`vlc_fourcc_GetChromaBPP`).
pub fn vlc_fourcc_get_chroma_bpp<D: ChromaDescLookup + ?Sized>(
    fcc: VlcFourcc,
    desc_lookup: &D,
) -> u32 {
    desc_lookup
        .get_chroma_description(fcc)
        .map_or(0, |d| d.bpp())
}

/// Single directed chroma conversion edge (`struct vlc_chroma_conv_entry`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcChromaConvEntry {
    /// Cost factor (`0.25` for GPU<->GPU, `0.75` for SIMD, `1.0` for CPU).
    pub cost_factor: f32,
    /// Input chroma.
    pub in_chroma: VlcFourcc,
    /// Output chroma.
    pub out_chroma: VlcFourcc,
}

impl VlcChromaConvEntry {
    pub const fn new(cost_factor: f32, in_chroma: VlcFourcc, out_chroma: VlcFourcc) -> Self {
        Self {
            cost_factor,
            in_chroma,
            out_chroma,
        }
    }
}

/// Helper to add a chroma conversion edge (`vlc_chroma_conv_add`).
pub fn vlc_chroma_conv_add(
    vec: &mut Vec<VlcChromaConvEntry>,
    cost_factor: f32,
    in_chroma: VlcFourcc,
    out_chroma: VlcFourcc,
    twoway: bool,
) {
    vec.push(VlcChromaConvEntry::new(cost_factor, in_chroma, out_chroma));
    if twoway {
        vec.push(VlcChromaConvEntry::new(cost_factor, out_chroma, in_chroma));
    }
}

/// Helper to add a list of output chroma conversions from one input (`vlc_chroma_conv_add_in_outarray`).
pub fn vlc_chroma_conv_add_in_outarray(
    vec: &mut Vec<VlcChromaConvEntry>,
    cost_factor: f32,
    in_chroma: VlcFourcc,
    out_array: &[VlcFourcc],
) {
    for &out_chroma in out_array {
        vec.push(VlcChromaConvEntry::new(cost_factor, in_chroma, out_chroma));
    }
}

/// Helper to add a list of input chroma conversions to one output (`vlc_chroma_conv_add_out_inarray`).
pub fn vlc_chroma_conv_add_out_inarray(
    vec: &mut Vec<VlcChromaConvEntry>,
    cost_factor: f32,
    out_chroma: VlcFourcc,
    in_array: &[VlcFourcc],
) {
    for &in_chroma in in_array {
        vec.push(VlcChromaConvEntry::new(cost_factor, in_chroma, out_chroma));
    }
}

/// Signature of a `"chroma probe"` module callback (`vlc_chroma_conv_probe`).
pub type VlcChromaConvProbeFn = fn(&mut Vec<VlcChromaConvEntry>);

/// Registry of `"chroma probe"` module callbacks mirroring `modules_Probe()`.
#[derive(Default)]
pub struct ChromaProbeRegistry {
    probes: Vec<VlcChromaConvProbeFn>,
}

impl ChromaProbeRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, probe: VlcChromaConvProbeFn) {
        self.probes.push(probe);
    }

    /// Runs all registered chroma probe callbacks (`modules_Probe`).
    pub fn modules_probe(&self) -> VlcResult<Vec<VlcChromaConvEntry>> {
        if self.probes.is_empty() {
            return Err(VlcError::NotFound("no chroma probe modules registered".into()));
        }
        let mut table = Vec::new();
        for probe_fn in &self.probes {
            probe_fn(&mut table);
        }
        Ok(table)
    }

    /// Probes conversion chains using the registered modules (`vlc_chroma_conv_Probe`).
    pub fn probe<D: ChromaDescLookup + ?Sized>(
        &self,
        from: VlcFourcc,
        to: VlcFourcc,
        width: u32,
        height: u32,
        max_indirect_steps: u32,
        flags: u32,
        desc_lookup: &D,
    ) -> VlcResult<Vec<VlcChromaConvResult>> {
        let table = self.modules_probe()?;
        if table.is_empty() {
            return Ok(Vec::new());
        }
        vlc_chroma_conv_probe(
            from,
            to,
            width,
            height,
            max_indirect_steps,
            flags,
            &table,
            desc_lookup,
        )
    }
}

/// Chroma conversion result (`struct vlc_chroma_conv_result`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcChromaConvResult {
    /// Array of chromas used to achieve the conversion.
    pub chain: [VlcFourcc; VLC_CHROMA_CONV_CHAIN_COUNT_MAX],
    /// Number of valid chromas in `chain`.
    pub chain_count: usize,
    /// Cost of the full conversion (lower is better).
    pub cost: u32,
    /// Quality of the conversion in `[0, 100]` (higher is better).
    pub quality: u32,
}

impl Default for VlcChromaConvResult {
    fn default() -> Self {
        Self {
            chain: [VlcFourcc(0); VLC_CHROMA_CONV_CHAIN_COUNT_MAX],
            chain_count: 0,
            cost: 0,
            quality: 0,
        }
    }
}

impl VlcChromaConvResult {
    /// Compares chain and quality while ignoring cost (`vlc_chroma_conv_result_Equals`).
    fn equals_ignoring_cost(&self, other: &Self) -> bool {
        if self.chain_count != other.chain_count || self.quality != other.quality {
            return false;
        }
        let count = self.chain_count.min(VLC_CHROMA_CONV_CHAIN_COUNT_MAX);
        self.chain[..count] == other.chain[..count]
    }

    /// Formats the result as `"[c=<cost>|q=<quality>] <fcc0> -> <fcc1> ..."`
    /// (`vlc_chroma_conv_result_ToString`).
    pub fn to_vlc_string(&self) -> String {
        vlc_chroma_conv_result_to_string(self)
    }
}

impl fmt::Display for VlcChromaConvResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[c={}|q={}] ", self.cost, self.quality)?;
        let count = self.chain_count.min(VLC_CHROMA_CONV_CHAIN_COUNT_MAX);
        for (i, &fcc) in self.chain[..count].iter().enumerate() {
            write!(f, "{}", fourcc_to_4s(fcc))?;
            if i + 1 != count {
                f.write_str(" -> ")?;
            }
        }
        Ok(())
    }
}

/// Formats a `VlcFourcc` matching C's `%4.4s` on `(const char *)&fcc`.
fn fourcc_to_4s(fcc: VlcFourcc) -> String {
    let bytes = fcc.to_bytes();
    let len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..len]).into_owned()
}

/// Returns a formatted string representing `res` (`vlc_chroma_conv_result_ToString`).
pub fn vlc_chroma_conv_result_to_string(res: &VlcChromaConvResult) -> String {
    res.to_string()
}

/// Breadth First Search (BFS) node (`struct bfs_node`).
#[derive(Copy, Clone)]
struct BfsNode {
    chain: [VlcFourcc; VLC_CHROMA_CONV_CHAIN_COUNT_MAX],
    depth: usize,
    cost_factor: f32,
}

impl BfsNode {
    fn is_result(&self, to: VlcFourcc) -> bool {
        let current_chroma = self.chain[self.depth];
        to.0 == 0 || current_chroma == to
    }
}

/// Runs BFS over `chroma_table` up to `max_depth` (`bfs_Run`).
fn bfs_run<D: ChromaDescLookup + ?Sized>(
    chroma_from: VlcFourcc,
    chroma_to: VlcFourcc,
    max_depth: usize,
    chroma_table: &[VlcChromaConvEntry],
    flags: u32,
    desc_lookup: &D,
) -> Vec<BfsNode> {
    let mut start = BfsNode {
        chain: [VlcFourcc(0); VLC_CHROMA_CONV_CHAIN_COUNT_MAX],
        depth: 0,
        cost_factor: 1.0,
    };
    start.chain[0] = chroma_from;

    let mut queue = Vec::new();
    queue.push(start);

    let mut queue_idx = 0;
    while queue_idx < queue.len() {
        let current = queue[queue_idx];
        queue_idx += 1;

        let current_chroma = current.chain[current.depth];

        if chroma_to.0 != 0 && current_chroma == chroma_to {
            continue; // Found a path to 'chroma_to'
        }

        if current.depth >= max_depth || current.depth + 1 >= VLC_CHROMA_CONV_CHAIN_COUNT_MAX {
            continue;
        }

        // Enqueue neighbors
        for entry in chroma_table {
            if entry.in_chroma != current_chroma {
                continue;
            }
            let next_chroma = entry.out_chroma;

            // Apply filters from flags
            if (flags & VLC_CHROMA_CONV_FLAG_ONLY_YUV) != 0 {
                if !vlc_fourcc_is_yuv(next_chroma, desc_lookup) {
                    continue;
                }
            } else if (flags & VLC_CHROMA_CONV_FLAG_ONLY_RGB) != 0 {
                match desc_lookup.get_chroma_description(next_chroma) {
                    Some(desc) if desc.subtype == VlcChromaSubtype::Rgb => {}
                    _ => continue,
                }
            }

            // If next_chroma is already in the chain at any previous step,
            // we've encountered a cycle or a duplicate.
            if current.chain[..current.depth].contains(&next_chroma) {
                continue;
            }

            let mut next = current;
            next.depth = current.depth + 1;
            next.cost_factor = current.cost_factor * entry.cost_factor;
            next.chain[next.depth] = next_chroma;
            queue.push(next);
        }
    }

    queue
}

/// Computes total image bit size for a chroma description (`GetChromaBits`).
fn get_chroma_bits(desc: &VlcChromaDescription, width: u32, height: u32) -> u64 {
    if desc.plane_count == 0 {
        let pixels = (width as u64) * (height as u64);
        let color_bits = desc.color_bits as f64;
        let bits = match desc.subtype {
            VlcChromaSubtype::Other => 0.0,
            VlcChromaSubtype::Yuv444 => (pixels as f64) * 3.0 * color_bits,
            VlcChromaSubtype::Yuv440 | VlcChromaSubtype::Yuv422 => {
                (pixels as f64) * 2.0 * color_bits
            }
            VlcChromaSubtype::Yuv420 | VlcChromaSubtype::Yuv411 => {
                (pixels as f64) * 1.5 * color_bits
            }
            VlcChromaSubtype::Yuv410 => (pixels as f64) * 1.125 * color_bits,
            VlcChromaSubtype::Yuv211 | VlcChromaSubtype::Grey => (pixels as f64) * color_bits,
            VlcChromaSubtype::Rgb => (pixels as f64) * 4.0 * color_bits,
        };
        return if bits.is_finite() && bits >= 0.0 {
            bits as u64
        } else {
            0
        };
    }

    let planes = (desc.plane_count as usize).min(desc.p.len());
    let mut total_bits: u64 = 0;
    for plane in &desc.p[..planes] {
        let rw = plane.w;
        let rh = plane.h;
        if rw.den == 0 || rh.den == 0 {
            continue;
        }
        let plane_width = (width as u64) * (rw.num as u64) / (rw.den as u64);
        let plane_height = (height as u64) * (rh.num as u64) / (rh.den as u64);
        let plane_pixels = plane_width * plane_height;
        let plane_bits = plane_pixels * (desc.pixel_bits as u64);
        total_bits += plane_bits;
    }

    total_bits
}

/// Relative quality weight of a chroma subtype (`GetColorRatio`).
const fn get_color_ratio(subtype: VlcChromaSubtype) -> f32 {
    match subtype {
        VlcChromaSubtype::Yuv444 | VlcChromaSubtype::Rgb => 1.0,
        VlcChromaSubtype::Yuv422 => 0.67,
        VlcChromaSubtype::Yuv440 => 0.5, // should be like YUV422, but it is less common
        VlcChromaSubtype::Yuv420 => 0.5,
        VlcChromaSubtype::Yuv411 => 0.33,
        VlcChromaSubtype::Yuv410 => 0.25,
        VlcChromaSubtype::Yuv211 | VlcChromaSubtype::Other => 0.2,
        VlcChromaSubtype::Grey => 0.1,
    }
}

/// Computes step quality factor in `(0.0, 1.0]` (`CompareDescs`).
fn compare_descs(in_desc: &VlcChromaDescription, out_desc: &VlcChromaDescription) -> f32 {
    // Compare color bits
    let bits_ratio = if in_desc.color_bits == 0.0 || out_desc.color_bits == 0.0 {
        1.0
    } else {
        (out_desc.color_bits / in_desc.color_bits).min(1.0)
    };

    // Compare color ratios, favor same or near subtype
    if in_desc.subtype == out_desc.subtype {
        return bits_ratio;
    }

    let mut color_ratio =
        (get_color_ratio(out_desc.subtype) / get_color_ratio(in_desc.subtype)).min(1.0);

    // Malus for CPU YUV <-> Other. Favor staying in the same color model.
    let in_is_yuv = in_desc.is_yuv();
    let out_is_yuv = out_desc.is_yuv();
    if (in_desc.plane_count != 0 && out_desc.plane_count != 0)
        && (in_is_yuv || out_is_yuv)
        && (in_is_yuv != out_is_yuv)
    {
        color_ratio = ((color_ratio as f64) * 0.9) as f32;
    }

    color_ratio * bits_ratio
}

/// Builds a [`VlcChromaConvResult`] from a [`BfsNode`] (`vlc_chroma_conv_result_FromNode`).
fn result_from_node<D: ChromaDescLookup + ?Sized>(
    node: &BfsNode,
    width: u32,
    height: u32,
    desc_lookup: &D,
) -> VlcChromaConvResult {
    let chain_count = node.depth + 1;
    let mut chain = [VlcFourcc(0); VLC_CHROMA_CONV_CHAIN_COUNT_MAX];
    let mut total_cost: u64 = 0;
    let mut total_quality: f32 = 1.0;

    for i in 0..chain_count {
        chain[i] = node.chain[i];

        if i > 0 {
            let from_desc = desc_lookup.get_chroma_description(chain[i - 1]);
            let to_desc = desc_lookup.get_chroma_description(chain[i]);

            let (Some(from_desc), Some(to_desc)) = (from_desc, to_desc) else {
                // Unlikely, fallback for a big cost
                let fallback =
                    ((width as u64) * (height as u64) * 4 * 8) as f64 * (node.cost_factor as f64);
                total_cost += fallback as u64;
                continue;
            };

            let mut from_bits = get_chroma_bits(&from_desc, width, height);
            let mut to_bits = get_chroma_bits(&to_desc, width, height);

            // Unlikely case
            if from_bits == 0 {
                from_bits = to_bits; // OTHER -> ANY
            } else if to_bits == 0 {
                to_bits = from_bits; // ANY -> OTHER
            }

            let step_cost = ((from_bits + to_bits) as f64) * (node.cost_factor as f64);
            total_cost += step_cost as u64;

            let quality = compare_descs(&from_desc, &to_desc);
            debug_assert!(quality > 0.0 && quality <= 1.0);
            total_quality *= quality;
        }
    }

    let cost = (total_cost / (width as u64) / (height as u64)) as u32;
    let quality = (100.0_f32 * total_quality) as u32;

    VlcChromaConvResult {
        chain,
        chain_count,
        cost,
        quality,
    }
}

/// Result comparator matching `SortResults()`.
fn compare_results(
    a: &VlcChromaConvResult,
    b: &VlcChromaConvResult,
    sort_by_quality: bool,
) -> std::cmp::Ordering {
    // Lower cost is better; higher quality is better.
    let cost_ord = a.cost.cmp(&b.cost);
    let quality_ord = b.quality.cmp(&a.quality);

    if sort_by_quality {
        quality_ord.then(cost_ord)
    } else {
        cost_ord.then(quality_ord)
    }
}

/// Probes possible chroma conversion chains from `from` to `to` (`vlc_chroma_conv_Probe`).
///
/// Results are sorted by quality descending unless [`VLC_CHROMA_CONV_FLAG_SORT_COST`]
/// is set in `flags`, and duplicate chains with equal quality are merged keeping the
/// lowest cost.
///
/// Returns `Err(VlcError::InvalidArg)` if `from` is `0` or
/// `max_indirect_steps > VLC_CHROMA_CONV_MAX_INDIRECT_STEPS as u32`.
pub fn vlc_chroma_conv_probe<D: ChromaDescLookup + ?Sized>(
    from: VlcFourcc,
    to: VlcFourcc,
    mut width: u32,
    mut height: u32,
    mut max_indirect_steps: u32,
    flags: u32,
    chroma_table: &[VlcChromaConvEntry],
    desc_lookup: &D,
) -> VlcResult<Vec<VlcChromaConvResult>> {
    if from.0 == 0 {
        return Err(VlcError::InvalidArg(
            "input chroma 'from' must not be 0".into(),
        ));
    }
    if max_indirect_steps as usize > VLC_CHROMA_CONV_MAX_INDIRECT_STEPS {
        return Err(VlcError::InvalidArg(format!(
            "max_indirect_steps ({max_indirect_steps}) exceeds VLC_CHROMA_CONV_MAX_INDIRECT_STEPS ({VLC_CHROMA_CONV_MAX_INDIRECT_STEPS})"
        )));
    }

    if width == 0 || height == 0 {
        width = DEFAULT_PROBE_WIDTH;
        height = DEFAULT_PROBE_HEIGHT;
    }

    if max_indirect_steps > 0 {
        // Allow indirect steps only when converting from/to a GPU chroma
        let from_cpu = vlc_fourcc_get_chroma_bpp(from, desc_lookup) != 0;
        let to_cpu = if to.0 == 0 {
            true
        } else {
            vlc_fourcc_get_chroma_bpp(to, desc_lookup) != 0
        };
        if from_cpu && to_cpu {
            max_indirect_steps -= 1;
        }
    }

    if chroma_table.is_empty() {
        return Ok(Vec::new());
    }

    // Run tree search
    let bfs_queue = bfs_run(
        from,
        to,
        (max_indirect_steps as usize) + 1,
        chroma_table,
        flags,
        desc_lookup,
    );

    // Fill results from tree search, skipping the start node at index 0
    let mut results: Vec<VlcChromaConvResult> = bfs_queue
        .iter()
        .skip(1)
        .filter(|node| node.is_result(to))
        .map(|node| result_from_node(node, width, height, desc_lookup))
        .collect();

    if results.is_empty() {
        return Ok(results);
    }

    // Sort
    let sort_by_quality = (flags & VLC_CHROMA_CONV_FLAG_SORT_COST) == 0;
    results.sort_by(|a, b| compare_results(a, b, sort_by_quality));

    // Remove duplicate entries (keeping the lowest cost), matching upstream logic.
    let mut i = 0;
    while i + 1 < results.len() {
        let mut j = i + 1;
        while j < results.len() {
            if results[i].equals_ignoring_cost(&results[j]) {
                if results[j].cost < results[i].cost {
                    results[i].cost = results[j].cost;
                }
                results.remove(j);
            } else {
                j += 1;
            }
        }
        i += 1;
    }

    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;

    const I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
    const YUY2: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
    const RV32: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
    const NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
    const GPU_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"VAOP");

    fn sample_descs() -> HashMap<VlcFourcc, VlcChromaDescription> {
        let mut map = HashMap::new();
        map.insert(
            I420,
            VlcChromaDescription {
                fcc: I420,
                subtype: VlcChromaSubtype::Yuv420,
                plane_count: 3,
                p: [
                    VlcChromaPlane::new(VlcRational::new(1, 1), VlcRational::new(1, 1)),
                    VlcChromaPlane::new(VlcRational::new(1, 2), VlcRational::new(1, 2)),
                    VlcChromaPlane::new(VlcRational::new(1, 2), VlcRational::new(1, 2)),
                    VlcChromaPlane::default(),
                ],
                pixel_size: 1,
                pixel_bits: 8,
                color_bits: 8.0,
            },
        );
        map.insert(
            NV12,
            VlcChromaDescription {
                fcc: NV12,
                subtype: VlcChromaSubtype::Yuv420,
                plane_count: 2,
                p: [
                    VlcChromaPlane::new(VlcRational::new(1, 1), VlcRational::new(1, 1)),
                    VlcChromaPlane::new(VlcRational::new(1, 2), VlcRational::new(1, 2)),
                    VlcChromaPlane::default(),
                    VlcChromaPlane::default(),
                ],
                pixel_size: 1,
                pixel_bits: 8,
                color_bits: 8.0,
            },
        );
        map.insert(
            YUY2,
            VlcChromaDescription {
                fcc: YUY2,
                subtype: VlcChromaSubtype::Yuv422,
                plane_count: 1,
                p: [
                    VlcChromaPlane::new(VlcRational::new(1, 1), VlcRational::new(1, 1)),
                    VlcChromaPlane::default(),
                    VlcChromaPlane::default(),
                    VlcChromaPlane::default(),
                ],
                pixel_size: 2,
                pixel_bits: 16,
                color_bits: 8.0,
            },
        );
        map.insert(
            RV32,
            VlcChromaDescription {
                fcc: RV32,
                subtype: VlcChromaSubtype::Rgb,
                plane_count: 1,
                p: [
                    VlcChromaPlane::new(VlcRational::new(1, 1), VlcRational::new(1, 1)),
                    VlcChromaPlane::default(),
                    VlcChromaPlane::default(),
                    VlcChromaPlane::default(),
                ],
                pixel_size: 4,
                pixel_bits: 32,
                color_bits: 8.0,
            },
        );
        map.insert(
            GPU_NV12,
            VlcChromaDescription {
                fcc: GPU_NV12,
                subtype: VlcChromaSubtype::Yuv420,
                plane_count: 0,
                p: [VlcChromaPlane::default(); 4],
                pixel_size: 0,
                pixel_bits: 0,
                color_bits: 8.0,
            },
        );
        map
    }

    #[test]
    fn test_probe_sorting_dedup_and_formatting() {
        let descs = sample_descs();
        let mut table = Vec::new();
        // Duplicate I420 -> NV12 entries with different cost factors (1.0 vs 0.75 SIMD)
        vlc_chroma_conv_add(&mut table, 1.0, I420, NV12, false);
        vlc_chroma_conv_add(&mut table, 0.75, I420, NV12, false);
        // YUV -> RGB conversion (lower quality due to YUV<->RGB malus)
        vlc_chroma_conv_add(&mut table, 1.0, I420, RV32, false);

        // Sort by quality (default)
        let by_quality = vlc_chroma_conv_probe(
            I420,
            VlcFourcc(0),
            1920,
            1080,
            1,
            0,
            &table,
            &descs,
        )
        .unwrap();
        assert_eq!(by_quality.len(), 2);
        assert_eq!(by_quality[0].chain[..2], [I420, NV12]);
        assert_eq!(by_quality[0].quality, 100);
        // Deduplication kept the lower SIMD cost factor (0.75) rather than 1.0
        assert!(by_quality[0].cost < 20);
        assert_eq!(by_quality[1].chain[..2], [I420, RV32]);
        assert_eq!(by_quality[1].quality, 90);
        assert_eq!(
            vlc_chroma_conv_result_to_string(&by_quality[0]),
            format!(
                "[c={}|q={}] I420 -> NV12",
                by_quality[0].cost, by_quality[0].quality
            )
        );
    }

    #[test]
    fn test_probe_indirect_gpu_and_cpu_clamp() {
        let descs = sample_descs();
        let mut table = Vec::new();
        vlc_chroma_conv_add(&mut table, 0.25, GPU_NV12, I420, true);
        vlc_chroma_conv_add(&mut table, 1.0, I420, YUY2, false);
        vlc_chroma_conv_add(&mut table, 1.0, YUY2, RV32, false);

        // CPU -> CPU clamps max_indirect_steps from 1 down to 0 (no 2-hop I420 -> YUY2 -> RV32)
        let cpu_only =
            vlc_chroma_conv_probe(I420, RV32, 0, 0, 1, 0, &table, &descs).unwrap();
        assert!(cpu_only.is_empty());

        // GPU -> CPU preserves indirect step: VAOP -> I420 -> YUY2
        let gpu_to_cpu =
            vlc_chroma_conv_probe(GPU_NV12, YUY2, 1280, 720, 1, 0, &table, &descs).unwrap();
        assert_eq!(gpu_to_cpu.len(), 1);
        assert_eq!(gpu_to_cpu[0].chain_count, 3);
        assert_eq!(gpu_to_cpu[0].chain, [GPU_NV12, I420, YUY2]);
    }

    #[test]
    fn test_probe_flag_filters_and_validation() {
        let descs = sample_descs();
        let mut table = Vec::new();
        vlc_chroma_conv_add_in_outarray(&mut table, 1.0, I420, &[YUY2, RV32]);

        let only_yuv = vlc_chroma_conv_probe(
            I420,
            VlcFourcc(0),
            640,
            480,
            0,
            VLC_CHROMA_CONV_FLAG_ONLY_YUV,
            &table,
            &descs,
        )
        .unwrap();
        assert_eq!(only_yuv.len(), 1);
        assert_eq!(only_yuv[0].chain[1], YUY2);

        let only_rgb = vlc_chroma_conv_probe(
            I420,
            VlcFourcc(0),
            640,
            480,
            0,
            VLC_CHROMA_CONV_FLAG_ONLY_RGB,
            &table,
            &descs,
        )
        .unwrap();
        assert_eq!(only_rgb.len(), 1);
        assert_eq!(only_rgb[0].chain[1], RV32);

        // Invalid arguments
        assert!(matches!(
            vlc_chroma_conv_probe(VlcFourcc(0), RV32, 640, 480, 0, 0, &table, &descs),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            vlc_chroma_conv_probe(I420, RV32, 640, 480, 2, 0, &table, &descs),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_registry_and_sort_by_cost() {
        fn probe_mod(vec: &mut Vec<VlcChromaConvEntry>) {
            vlc_chroma_conv_add_out_inarray(vec, 1.0, RV32, &[I420]);
            vlc_chroma_conv_add(vec, 0.25, I420, YUY2, false);
        }

        let descs = sample_descs();
        let mut reg = ChromaProbeRegistry::new();
        assert!(matches!(reg.modules_probe(), Err(VlcError::NotFound(_))));
        reg.register(probe_mod);

        let by_cost = reg
            .probe(
                I420,
                VlcFourcc(0),
                1920,
                1080,
                0,
                VLC_CHROMA_CONV_FLAG_SORT_COST,
                &descs,
            )
            .unwrap();
        assert_eq!(by_cost.len(), 2);
        assert!(by_cost[0].cost <= by_cost[1].cost);
    }
}
