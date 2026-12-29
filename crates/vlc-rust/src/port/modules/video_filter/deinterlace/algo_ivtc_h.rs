//! Pure-Rust port of `videolan/vlc` `modules/video_filter/deinterlace/algo_ivtc.h`.
//!
//! IVTC (inverse telecine) algorithm header definitions, state structures,
//! interface contracts, and documented timing/history primitives for the VLC
//! deinterlacer ("film mode" / "3:2 reverse pulldown").
//!
//! # Provenance & License
//! Ported from `modules/video_filter/deinterlace/algo_ivtc.h` in `videolan/vlc`
//! (Copyright (C) 2010-2011 VLC authors and VideoLAN, Author: Juha Jeronen).
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later).

use crate::prelude::*;

/// Number of unique interlace-score field pairs tracked across a two-frame
/// window in the three-frame PCN stencil (`TPBP`, `TPBC`, `TCBP`, `TCBC`,
/// `TCBN`, `TNBC`, `TNBN`).
pub const IVTC_NUM_FIELD_PAIRS: usize = 7;

/// Length of the sliding detection history buffer (`3` stencil positions).
pub const IVTC_DETECTION_HISTORY_SIZE: usize = 3;

/// Index of the most recent entry in a detection history array.
pub const IVTC_LATEST: usize = IVTC_DETECTION_HISTORY_SIZE - 1;

/// Quarter-frame PTS delta multipliers (`0/4`, `1/4`, `2/4`, `3/4`) for output
/// film frames at cadence positions `0..=3` (`a`, `b`, `c`, `d`), with `None`
/// at position `4` (`e`, dropped frame).
pub const IVTC_PTS_DELTA_QUARTERS: [Option<i64>; 5] =
    [Some(0), Some(1), Some(2), Some(3), None];

/// Algorithm-specific state for IVTC (`ivtc_sys_t`).
///
/// Tracks operating mode, cadence lock counter, detected telecine field
/// dominance, raw low-level detector outputs, per-algorithm cadence estimates
/// ("scores" and "vektor"), combined cadence history, and progressive-run state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IvtcSys {
    /// Operating mode: detecting, hard TC, or soft TC (`ivtc_mode`).
    pub i_mode: i32,
    /// Previous operating mode (used by soft telecine detection).
    pub i_old_mode: i32,

    /// Cadence counter in `0..=4`. Runs when locked on.
    pub i_cadence_pos: i32,
    /// Telecine field dominance (TFF or BFF), detected from the video.
    pub i_tfd: i32,

    /// Raw low-level interlace scores for the `IVTC_NUM_FIELD_PAIRS` field pairs.
    pub pi_scores: [i32; IVTC_NUM_FIELD_PAIRS],
    /// Number of 8x8 blocks with detected motion across history.
    pub pi_motion: [i32; IVTC_DETECTION_HISTORY_SIZE],
    /// Hard top-field repeat detection history.
    pub pi_top_rep: [i32; IVTC_DETECTION_HISTORY_SIZE],
    /// Hard bottom-field repeat detection history.
    pub pi_bot_rep: [i32; IVTC_DETECTION_HISTORY_SIZE],

    /// Interlace scores of outgoing frames, used for judging IVTC output and
    /// detecting cadence breaks.
    pub pi_final_scores: [i32; IVTC_DETECTION_HISTORY_SIZE],

    /// Detected cadence positions from the interlace-scores algorithm ("scores").
    pub pi_s_cadence_pos: [i32; IVTC_DETECTION_HISTORY_SIZE],
    /// Reliability flags corresponding to `pi_s_cadence_pos`.
    pub pb_s_reliable: [bool; IVTC_DETECTION_HISTORY_SIZE],

    /// Internal raw mask history for the hard-field-repeat algorithm ("vektor").
    pub pi_v_raw: [i32; IVTC_DETECTION_HISTORY_SIZE],
    /// Detected cadence positions from the "vektor" algorithm.
    pub pi_v_cadence_pos: [i32; IVTC_DETECTION_HISTORY_SIZE],
    /// Reliability flags corresponding to `pi_v_cadence_pos`.
    pub pb_v_reliable: [bool; IVTC_DETECTION_HISTORY_SIZE],

    /// Final cadence position history chosen from the detection algorithms.
    pub pi_cadence_pos_history: [i32; IVTC_DETECTION_HISTORY_SIZE],

    /// Whether the sequence of the last `IVTC_DETECTION_HISTORY_SIZE` detected
    /// positions in `pi_cadence_pos_history` forms a valid telecine cadence.
    pub b_sequence_valid: bool,

    /// True at each entry where detected position was `"dea"`. Three in a row
    /// corresponds to five consecutive progressive frames and triggers exit
    /// from hard IVTC.
    pub pb_all_progressives: [bool; IVTC_DETECTION_HISTORY_SIZE],
}

/// C-name compatibility alias for `IvtcSys`.
#[allow(non_camel_case_types)]
pub type ivtc_sys_t = IvtcSys;

impl IvtcSys {
    /// Creates a zero-initialized IVTC state matching a freshly cleared `ivtc_sys_t`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears all fields of the IVTC subsystem state (`IVTCClearState`).
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Slides all three-entry detection history arrays left by one frame and
    /// clears the newest slot (`IVTC_LATEST`), preparing for the next input frame.
    pub fn shift_detection_history(&mut self) {
        for i in 0..IVTC_LATEST {
            self.pi_motion[i] = self.pi_motion[i + 1];
            self.pi_top_rep[i] = self.pi_top_rep[i + 1];
            self.pi_bot_rep[i] = self.pi_bot_rep[i + 1];
            self.pi_final_scores[i] = self.pi_final_scores[i + 1];

            self.pi_s_cadence_pos[i] = self.pi_s_cadence_pos[i + 1];
            self.pb_s_reliable[i] = self.pb_s_reliable[i + 1];
            self.pi_v_raw[i] = self.pi_v_raw[i + 1];
            self.pi_v_cadence_pos[i] = self.pi_v_cadence_pos[i + 1];
            self.pb_v_reliable[i] = self.pb_v_reliable[i + 1];

            self.pi_cadence_pos_history[i] = self.pi_cadence_pos_history[i + 1];
            self.pb_all_progressives[i] = self.pb_all_progressives[i + 1];
        }

        self.pi_motion[IVTC_LATEST] = 0;
        self.pi_top_rep[IVTC_LATEST] = 0;
        self.pi_bot_rep[IVTC_LATEST] = 0;
        self.pi_final_scores[IVTC_LATEST] = 0;

        self.pi_s_cadence_pos[IVTC_LATEST] = 0;
        self.pb_s_reliable[IVTC_LATEST] = false;
        self.pi_v_raw[IVTC_LATEST] = 0;
        self.pi_v_cadence_pos[IVTC_LATEST] = 0;
        self.pb_v_reliable[IVTC_LATEST] = false;

        self.pi_cadence_pos_history[IVTC_LATEST] = 0;
        self.pb_all_progressives[IVTC_LATEST] = false;
    }

    /// Returns `true` when all `IVTC_DETECTION_HISTORY_SIZE` stencil positions
    /// were classified as `"dea"` (five progressive frames in a row).
    pub fn has_five_consecutive_progressives(&self) -> bool {
        self.pb_all_progressives.iter().all(|&is_prog| is_prog)
    }

    /// Computes the presentation timestamp adjustment for a locked cadence
    /// position `0..=4` given the input frame duration (`p_next->date - p_cur->date`).
    ///
    /// Returns `Some(delta)` for output film frames (`0/4`, `1/4`, `2/4`, `3/4`
    /// of `frame_duration`) and `None` for cadence position `4` (`"e"`, which
    /// is dropped) or out-of-range positions.
    pub fn pts_delta_for_cadence(cadence_pos: usize, frame_duration: VlcTick) -> Option<VlcTick> {
        let quarters = (*IVTC_PTS_DELTA_QUARTERS.get(cadence_pos)?)?;
        Some(frame_duration.saturating_mul(quarters) / 4)
    }
}

/// Clears the inverse telecine subsystem state (`IVTCClearState`).
pub fn ivtc_clear_state(sys: &mut IvtcSys) {
    sys.clear();
}

/// Outcome of `RenderIVTC` (`VLC_SUCCESS` vs `VLC_EGENERIC` for normal frame drop).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum IvtcRenderOutcome {
    /// A film frame was reconstructed into the destination picture (`VLC_SUCCESS`).
    Reconstructed,
    /// Frame dropped as part of normal IVTC 5->4 decimation (`VLC_EGENERIC`).
    Dropped,
}

impl IvtcRenderOutcome {
    /// Converts the outcome into a `VlcResult<()>`, mapping `Dropped` to
    /// `Err(VlcError::Generic(...))` matching upstream `VLC_EGENERIC`.
    pub fn into_vlc_result(self) -> VlcResult<()> {
        match self {
            Self::Reconstructed => Ok(()),
            Self::Dropped => Err(VlcError::Generic(
                "frame dropped as part of normal IVTC operation".to_owned(),
            )),
        }
    }
}

/// Contract declared in `algo_ivtc.h` for an IVTC deinterlace filter instance.
///
/// Mirrors `RenderIVTC(filter_t *, picture_t *, picture_t *)` and
/// `IVTCClearState(filter_t *)`.
pub trait IvtcFilter<P = VlcFrame> {
    /// Attempts to reconstruct an original progressive film frame into `dst`
    /// from the filter's internal history buffer (`RenderIVTC`).
    fn render_ivtc(&mut self, dst: &mut P, pic: &P) -> VlcResult<IvtcRenderOutcome>;

    /// Clears the inverse telecine subsystem state (`IVTCClearState`).
    fn ivtc_clear_state(&mut self);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_upstream_header() {
        assert_eq!(IVTC_NUM_FIELD_PAIRS, 7);
        assert_eq!(IVTC_DETECTION_HISTORY_SIZE, 3);
        assert_eq!(IVTC_LATEST, 2);
    }

    #[test]
    fn clear_state_resets_all_fields() {
        let mut sys = IvtcSys {
            i_mode: 2,
            i_old_mode: 1,
            i_cadence_pos: 3,
            i_tfd: 1,
            pi_scores: [10, 20, 30, 40, 50, 60, 70],
            pi_motion: [1, 2, 3],
            pi_top_rep: [4, 5, 6],
            pi_bot_rep: [7, 8, 9],
            pi_final_scores: [11, 12, 13],
            pi_s_cadence_pos: [0, 1, 2],
            pb_s_reliable: [true, false, true],
            pi_v_raw: [1, 2, 4],
            pi_v_cadence_pos: [3, 4, 0],
            pb_v_reliable: [false, true, true],
            pi_cadence_pos_history: [1, 2, 3],
            b_sequence_valid: true,
            pb_all_progressives: [true, true, true],
        };
        assert!(sys.has_five_consecutive_progressives());

        ivtc_clear_state(&mut sys);
        assert_eq!(sys, IvtcSys::new());
        assert!(!sys.b_sequence_valid);
        assert!(!sys.has_five_consecutive_progressives());
    }

    #[test]
    fn shift_detection_history_slides_window() {
        let mut sys = IvtcSys::new();
        sys.pi_motion = [10, 20, 30];
        sys.pb_s_reliable = [false, true, true];
        sys.pb_all_progressives = [true, false, true];

        sys.shift_detection_history();

        assert_eq!(sys.pi_motion, [20, 30, 0]);
        assert_eq!(sys.pb_s_reliable, [true, true, false]);
        assert_eq!(sys.pb_all_progressives, [false, true, false]);
    }

    #[test]
    fn pts_delta_matches_quarter_frame_schedule() {
        let ntsc_frame: VlcTick = vlc_tick_from_ms(100) / 3; // ~33.333 ms
        assert_eq!(IvtcSys::pts_delta_for_cadence(0, ntsc_frame), Some(0));
        assert_eq!(
            IvtcSys::pts_delta_for_cadence(1, ntsc_frame),
            Some(ntsc_frame / 4)
        );
        assert_eq!(
            IvtcSys::pts_delta_for_cadence(2, ntsc_frame),
            Some((ntsc_frame * 2) / 4)
        );
        assert_eq!(
            IvtcSys::pts_delta_for_cadence(3, ntsc_frame),
            Some((ntsc_frame * 3) / 4)
        );
        assert_eq!(IvtcSys::pts_delta_for_cadence(4, ntsc_frame), None);
        assert_eq!(IvtcSys::pts_delta_for_cadence(5, ntsc_frame), None);
    }

    #[test]
    fn render_outcome_maps_to_vlc_result() {
        assert!(IvtcRenderOutcome::Reconstructed.into_vlc_result().is_ok());
        assert!(matches!(
            IvtcRenderOutcome::Dropped.into_vlc_result(),
            Err(VlcError::Generic(_))
        ));
    }
}
