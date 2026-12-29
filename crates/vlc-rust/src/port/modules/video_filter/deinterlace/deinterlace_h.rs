//! Pure-Rust port of `videolan/vlc` `modules/video_filter/deinterlace/deinterlace.h`.
//!
//! Upstream provenance:
//! - File: `modules/video_filter/deinterlace/deinterlace.h`
//! - Copyright (C) 2000-2011 VLC authors and VideoLAN
//! - Authors: Sam Hocevar, Christophe Massiot, Laurent Aimar, Juha Jeronen, and others
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;
use std::str::FromStr;

use crate::prelude::*;

/// Available deinterlace mode identifiers (`mode_list` in `deinterlace.h`).
pub const MODE_LIST: [&str; 10] = [
    "discard",
    "blend",
    "mean",
    "bob",
    "linear",
    "x",
    "yadif",
    "yadif2x",
    "phosphor",
    "ivtc",
];

/// User-facing labels for the available deinterlace modes (`mode_list_text` in `deinterlace.h`).
pub const MODE_LIST_TEXT: [&str; 10] = [
    "Discard",
    "Blend",
    "Mean",
    "Bob",
    "Linear",
    "X",
    "Yadif",
    "Yadif (2x)",
    "Phosphor",
    "Film NTSC (IVTC)",
];

/// Strongly typed deinterlace mode corresponding to `MODE_LIST` and `MODE_LIST_TEXT`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DeinterlaceMode {
    #[default]
    Discard = 0,
    Blend = 1,
    Mean = 2,
    Bob = 3,
    Linear = 4,
    X = 5,
    Yadif = 6,
    Yadif2x = 7,
    Phosphor = 8,
    Ivtc = 9,
}

impl DeinterlaceMode {
    /// All supported deinterlace modes in upstream `mode_list` order.
    pub const ALL: [Self; 10] = [
        Self::Discard,
        Self::Blend,
        Self::Mean,
        Self::Bob,
        Self::Linear,
        Self::X,
        Self::Yadif,
        Self::Yadif2x,
        Self::Phosphor,
        Self::Ivtc,
    ];

    /// Returns the canonical VLC mode name from `MODE_LIST`.
    pub const fn as_str(self) -> &'static str {
        MODE_LIST[self as usize]
    }

    /// Returns the user-facing label from `MODE_LIST_TEXT`.
    pub const fn label(self) -> &'static str {
        MODE_LIST_TEXT[self as usize]
    }

    /// Parses a mode identifier from `MODE_LIST`.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "discard" => Some(Self::Discard),
            "blend" => Some(Self::Blend),
            "mean" => Some(Self::Mean),
            "bob" => Some(Self::Bob),
            "linear" => Some(Self::Linear),
            "x" => Some(Self::X),
            "yadif" => Some(Self::Yadif),
            "yadif2x" => Some(Self::Yadif2x),
            "phosphor" => Some(Self::Phosphor),
            "ivtc" => Some(Self::Ivtc),
            _ => None,
        }
    }
}

impl fmt::Display for DeinterlaceMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for DeinterlaceMode {
    type Err = VlcError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::from_name(s).ok_or_else(|| VlcError::InvalidArg(format!("unknown deinterlace mode: {s}")))
    }
}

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

/// Plane scaling ratios in `vlc_chroma_description_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcChromaPlaneDesc {
    pub w: VlcRational,
    pub h: VlcRational,
}

/// Chroma related information (`vlc_chroma_description_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcChromaDescription {
    pub fcc: VlcFourcc,
    pub subtype: VlcChromaSubtype,
    pub plane_count: u32,
    pub p: [VlcChromaPlaneDesc; 4],
    pub pixel_size: u32,
    pub pixel_bits: u32,
    pub color_bits: f32,
}

impl Default for VlcChromaDescription {
    fn default() -> Self {
        Self {
            fcc: VlcFourcc::default(),
            subtype: VlcChromaSubtype::Other,
            plane_count: 0,
            p: [VlcChromaPlaneDesc::default(); 4],
            pixel_size: 0,
            pixel_bits: 0,
            color_bits: 0.0,
        }
    }
}

/// Number of entries in the metadata history buffer (`METADATA_SIZE`).
pub const METADATA_SIZE: usize = 3;
/// Number of entries in the frame history buffer (`HISTORY_SIZE`).
pub const HISTORY_SIZE: usize = 3;
/// Maximum number of output pictures produced per input frame (`DEINTERLACE_DST_SIZE`).
pub const DEINTERLACE_DST_SIZE: usize = 3;

/// Metadata history entry used for framerate doublers (`metadata_history_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MetadataHistory {
    pub pi_date: VlcTick,
    pub pi_nb_fields: i32,
    pub pb_top_field_first: bool,
}

impl Default for MetadataHistory {
    fn default() -> Self {
        Self {
            pi_date: VLC_TICK_INVALID,
            pi_nb_fields: 0,
            pb_top_field_first: false,
        }
    }
}

/// Algorithm behavior flags (`deinterlace_algo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DeinterlaceAlgo {
    /// Shall we double the framerate?
    pub b_double_rate: bool,
    /// Use the input frame history buffer?
    pub b_use_frame_history: bool,
    /// Custom PTS adjustment (for inverse telecine).
    pub b_custom_pts: bool,
    /// Shall we divide the height by 2?
    pub b_half_height: bool,
}

/// Safe Rust signature for the scanline merge routine (`pf_merge`).
pub type MergeFn = fn(&mut [u8], &[u8], &[u8], usize);

/// Safe Rust signature for ordered field rendering (`pf_render_ordered`).
///
/// Arguments: `(dst, pic, order, i_field)`.
pub type RenderOrderedFn = fn(&mut VlcFrame, &VlcFrame, i32, i32) -> VlcResult<()>;

/// Safe Rust signature for single-picture rendering (`pf_render_single_pic`).
///
/// Arguments: `(dst, pic)`.
pub type RenderSinglePicFn = fn(&mut VlcFrame, &VlcFrame) -> VlcResult<()>;

/// Safe Rust representation of the render callback union in `struct deinterlace_ctx`.
#[derive(Copy, Clone, Default)]
pub enum DeinterlaceRenderer {
    #[default]
    None,
    Ordered(RenderOrderedFn),
    SinglePic(RenderSinglePicFn),
}

impl fmt::Debug for DeinterlaceRenderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("DeinterlaceRenderer::None"),
            Self::Ordered(_) => f.write_str("DeinterlaceRenderer::Ordered(<fn>)"),
            Self::SinglePic(_) => f.write_str("DeinterlaceRenderer::SinglePic(<fn>)"),
        }
    }
}

/// Deinterlacer processing context (`struct deinterlace_ctx`).
#[derive(Clone)]
pub struct DeinterlaceCtx {
    pub settings: DeinterlaceAlgo,
    pub meta: [MetadataHistory; METADATA_SIZE],
    pub i_frame_offset: i32,
    pub pp_history: [Option<VlcFrame>; HISTORY_SIZE],
    pub renderer: DeinterlaceRenderer,
}

impl Default for DeinterlaceCtx {
    fn default() -> Self {
        Self {
            settings: DeinterlaceAlgo::default(),
            meta: [MetadataHistory::default(); METADATA_SIZE],
            i_frame_offset: 0,
            pp_history: [None, None, None],
            renderer: DeinterlaceRenderer::None,
        }
    }
}

impl fmt::Debug for DeinterlaceCtx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeinterlaceCtx")
            .field("settings", &self.settings)
            .field("meta", &self.meta)
            .field("i_frame_offset", &self.i_frame_offset)
            .field("pp_history", &self.pp_history)
            .field("renderer", &self.renderer)
            .finish()
    }
}

/// Valid Phosphor 4:2:0 chroma handling modes (`phosphor_chroma_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum PhosphorChroma {
    #[default]
    Latest = 1,
    AltLine = 2,
    Blend = 3,
    Upconvert = 4,
}

/// Phosphor 4:2:0 chroma handling mode values (`phosphor_chroma_list`).
pub const PHOSPHOR_CHROMA_LIST: [i32; 4] = [
    PhosphorChroma::Latest as i32,
    PhosphorChroma::AltLine as i32,
    PhosphorChroma::Blend as i32,
    PhosphorChroma::Upconvert as i32,
];

/// User labels for Phosphor 4:2:0 chroma handling modes (`phosphor_chroma_list_text`).
pub const PHOSPHOR_CHROMA_LIST_TEXT: [&str; 4] = ["Latest", "AltLine", "Blend", "Upconvert"];

/// Phosphor dimmer strengths (`phosphor_dimmer_list`).
pub const PHOSPHOR_DIMMER_LIST: [i32; 4] = [1, 2, 3, 4];

/// User labels for Phosphor dimmer strengths (`phosphor_dimmer_list_text`).
pub const PHOSPHOR_DIMMER_LIST_TEXT: [&str; 4] = ["Off", "Low", "Medium", "High"];

/// Algorithm-specific state for Phosphor (`phosphor_sys_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PhosphorSys {
    pub i_chroma_for_420: PhosphorChroma,
    pub i_dimmer_strength: i32,
}

impl Default for PhosphorSys {
    fn default() -> Self {
        Self {
            i_chroma_for_420: PhosphorChroma::Latest,
            i_dimmer_strength: 1,
        }
    }
}

pub const IVTC_NUM_FIELD_PAIRS: usize = 7;
pub const IVTC_DETECTION_HISTORY_SIZE: usize = 3;
pub const IVTC_LATEST: usize = IVTC_DETECTION_HISTORY_SIZE - 1;

/// Algorithm-specific state for IVTC (`ivtc_sys_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct IvtcSys {
    pub i_mode: i32,
    pub i_old_mode: i32,
    pub i_cadence_pos: i32,
    pub i_tfd: i32,
    pub pi_scores: [i32; IVTC_NUM_FIELD_PAIRS],
    pub pi_motion: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_top_rep: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_bot_rep: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_final_scores: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_s_cadence_pos: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub pb_s_reliable: [bool; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_v_raw: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_v_cadence_pos: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub pb_v_reliable: [bool; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_cadence_pos_history: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub b_sequence_valid: bool,
    pub pb_all_progressives: [bool; IVTC_DETECTION_HISTORY_SIZE],
}

/// Safe Rust representation of the algorithm-specific union in `filter_sys_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum AlgoState {
    #[default]
    None,
    Phosphor(PhosphorSys),
    Ivtc(IvtcSys),
}

/// Top-level deinterlace subsystem state (`filter_sys_t` in `deinterlace.h`).
#[derive(Clone, Default)]
pub struct FilterSys {
    pub chroma: Option<VlcChromaDescription>,
    /// Merge routine (C, SIMD, or pure-Rust implementation).
    pub pf_merge: Option<MergeFn>,
    pub context: DeinterlaceCtx,
    /// Algorithm-specific substructures (`phosphor` / `ivtc`).
    pub algo: AlgoState,
}

#[allow(non_camel_case_types)]
pub type filter_sys_t = FilterSys;

impl FilterSys {
    /// Creates a new default deinterlace subsystem state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a subsystem state initialized for the Phosphor algorithm.
    pub fn with_phosphor(phosphor: PhosphorSys) -> Self {
        Self {
            algo: AlgoState::Phosphor(phosphor),
            ..Self::default()
        }
    }

    /// Creates a subsystem state initialized for the IVTC algorithm.
    pub fn with_ivtc(ivtc: IvtcSys) -> Self {
        Self {
            algo: AlgoState::Ivtc(ivtc),
            ..Self::default()
        }
    }

    /// Returns a shared reference to the Phosphor state if active.
    pub fn phosphor(&self) -> Option<&PhosphorSys> {
        match &self.algo {
            AlgoState::Phosphor(p) => Some(p),
            _ => None,
        }
    }

    /// Returns a mutable reference to the Phosphor state if active.
    pub fn phosphor_mut(&mut self) -> Option<&mut PhosphorSys> {
        match &mut self.algo {
            AlgoState::Phosphor(p) => Some(p),
            _ => None,
        }
    }

    /// Returns a shared reference to the IVTC state if active.
    pub fn ivtc(&self) -> Option<&IvtcSys> {
        match &self.algo {
            AlgoState::Ivtc(ivtc) => Some(ivtc),
            _ => None,
        }
    }

    /// Returns a mutable reference to the IVTC state if active.
    pub fn ivtc_mut(&mut self) -> Option<&mut IvtcSys> {
        match &mut self.algo {
            AlgoState::Ivtc(ivtc) => Some(ivtc),
            _ => None,
        }
    }
}

impl fmt::Debug for FilterSys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FilterSys")
            .field("chroma", &self.chroma)
            .field("pf_merge", &self.pf_merge.as_ref().map(|_| "<fn>"))
            .field("context", &self.context)
            .field("algo", &self.algo)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_lists_match_upstream_order_and_labels() {
        assert_eq!(MODE_LIST.len(), 10);
        assert_eq!(MODE_LIST_TEXT.len(), MODE_LIST.len());
        for (idx, mode) in DeinterlaceMode::ALL.iter().enumerate() {
            assert_eq!(mode.as_str(), MODE_LIST[idx]);
            assert_eq!(mode.label(), MODE_LIST_TEXT[idx]);
            assert_eq!(DeinterlaceMode::from_name(MODE_LIST[idx]), Some(*mode));
        }
        assert_eq!("yadif2x".parse::<DeinterlaceMode>(), Ok(DeinterlaceMode::Yadif2x));
        assert!("unknown".parse::<DeinterlaceMode>().is_err());
    }

    #[test]
    fn filter_sys_defaults_and_algo_variants() {
        let mut sys = FilterSys::new();
        assert!(sys.chroma.is_none());
        assert!(sys.pf_merge.is_none());
        assert_eq!(sys.context.meta.len(), METADATA_SIZE);
        assert_eq!(sys.context.pp_history.len(), HISTORY_SIZE);
        assert_eq!(sys.context.i_frame_offset, 0);
        assert!(sys.phosphor().is_none());
        assert!(sys.ivtc().is_none());

        sys.algo = AlgoState::Phosphor(PhosphorSys {
            i_chroma_for_420: PhosphorChroma::Upconvert,
            i_dimmer_strength: 3,
        });
        assert_eq!(
            sys.phosphor().map(|p| (p.i_chroma_for_420, p.i_dimmer_strength)),
            Some((PhosphorChroma::Upconvert, 3))
        );
        assert!(sys.ivtc().is_none());

        let mut ivtc_sys = FilterSys::with_ivtc(IvtcSys::default());
        ivtc_sys.ivtc_mut().expect("ivtc variant active").i_cadence_pos = 2;
        assert_eq!(ivtc_sys.ivtc().map(|s| s.i_cadence_pos), Some(2));
        assert_eq!(IVTC_LATEST, 2);
    }

    #[test]
    fn merge_and_render_callbacks_work_safely() {
        fn avg_merge(dst: &mut [u8], s1: &[u8], s2: &[u8], len: usize) {
            for i in 0..len {
                dst[i] = ((s1[i] as u16 + s2[i] as u16) / 2) as u8;
            }
        }

        fn dummy_single(dst: &mut VlcFrame, src: &VlcFrame) -> VlcResult<()> {
            dst.data.clone_from(&src.data);
            dst.pts = src.pts;
            Ok(())
        }

        let mut sys = filter_sys_t {
            pf_merge: Some(avg_merge),
            context: DeinterlaceCtx {
                renderer: DeinterlaceRenderer::SinglePic(dummy_single),
                ..DeinterlaceCtx::default()
            },
            ..FilterSys::default()
        };

        let mut out = [0u8; 4];
        (sys.pf_merge.unwrap())(&mut out, &[10, 20, 30, 40], &[20, 40, 60, 80], 4);
        assert_eq!(out, [15, 30, 45, 60]);

        let src = VlcFrame::new(vec![1, 2, 3, 4]);
        let mut dst = VlcFrame::new(Vec::new());
        if let DeinterlaceRenderer::SinglePic(render) = sys.context.renderer {
            render(&mut dst, &src).expect("render succeeds");
        } else {
            panic!("expected SinglePic renderer");
        }
        assert_eq!(dst.data, vec![1, 2, 3, 4]);
        sys.context.pp_history[0] = Some(src);
        assert!(sys.context.pp_history[0].is_some());
    }
}
