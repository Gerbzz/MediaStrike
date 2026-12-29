//! Pure-Rust port of `videolan/vlc` `src/input/decoder_prevframe.h` (and its
//! accompanying state-machine contract from `src/input/decoder_prevframe.c`).
//!
//! Upstream provenance:
//! - File: `src/input/decoder_prevframe.h`
//! - Copyright (C) 2025 VLC authors, VideoLAN and Videolabs SAS
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later when linked with GPL components.
//!
//! Provides the previous-frame stepping state machine (`decoder_prevframe`) used
//! by the input decoder to seek backwards, buffer candidate frames up to the
//! currently displayed PTS, and emit the preceding frame chained with the resume
//! picture for returning to normal playback.

use crate::prelude::*;

/// Sentinel indicating no seek request is needed (`DEC_PF_SEEK_STEPS_NONE`).
pub const DEC_PF_SEEK_STEPS_NONE: i32 = i32::MAX;

/// Initial backward seek distance in frame-steps (`DEC_PF_SEEK_STEPS_INITIAL`).
pub const DEC_PF_SEEK_STEPS_INITIAL: i32 = 1;

/// Maximum backward seek distance in frame-steps (`DEC_PF_SEEK_STEPS_MAX`).
pub const DEC_PF_SEEK_STEPS_MAX: i32 = 200;

/// Minimal pure-Rust picture node mirroring the `picture_t` fields required by
/// `decoder_prevframe` (`date` timestamp, optional frame payload, and `p_next`
/// intrusive link for chaining the resume picture).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// Display timestamp of this picture (`pic->date`).
    pub date: VlcTick,
    /// Optional decoded frame buffer metadata/payload.
    pub frame: Option<VlcFrame>,
    /// Next picture in the chain (`pic->p_next`), used to pass the resume picture
    /// alongside the returned previous frame.
    pub p_next: Option<Box<Picture>>,
}

/// C-style alias matching upstream `picture_t`.
pub type picture_t = Picture;

impl Default for Picture {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            frame: None,
            p_next: None,
        }
    }
}

impl Picture {
    /// Creates a new `Picture` with the given presentation timestamp.
    pub fn new(date: VlcTick) -> Self {
        Self {
            date,
            frame: None,
            p_next: None,
        }
    }

    /// Creates a boxed `Picture` with the given presentation timestamp.
    pub fn boxed(date: VlcTick) -> Box<Self> {
        Box::new(Self::new(date))
    }

    /// Creates a new `Picture` backed by a `VlcFrame` at `date`.
    pub fn with_frame(date: VlcTick, frame: VlcFrame) -> Self {
        Self {
            date,
            frame: Some(frame),
            p_next: None,
        }
    }
}

/// Previous-frame stepping state machine (`struct decoder_prevframe`).
///
/// Guarded by the caller's external lock in upstream VLC.
#[derive(Debug, Clone, PartialEq)]
pub struct decoder_prevframe {
    /// Latest candidate picture strictly before the displayed PTS.
    pub pic: Option<Box<Picture>>,
    /// Number of pending previous-frame step requests.
    pub req_count: u32,
    /// Current backward seek distance in frame steps.
    pub seek_steps: i32,
    /// True while waiting for the decoder/demuxer flush to complete after a seek.
    pub flushing: bool,
    /// True if the previous seek attempt landed at or past the target PTS without
    /// finding a prior frame, triggering a larger seek backoff.
    pub failed: bool,
}

/// Idiomatic PascalCase alias for [`decoder_prevframe`].
pub type DecoderPrevFrame = decoder_prevframe;

impl Default for decoder_prevframe {
    fn default() -> Self {
        Self::new()
    }
}

impl decoder_prevframe {
    /// Creates a newly initialized `decoder_prevframe` (inactive, `seek_steps = 1`).
    pub fn new() -> Self {
        Self {
            pic: None,
            req_count: 0,
            seek_steps: DEC_PF_SEEK_STEPS_INITIAL,
            flushing: false,
            failed: false,
        }
    }

    /// Initializes previous-frame mode without enabling it (`decoder_prevframe_Init`).
    pub fn init(&mut self) {
        decoder_prevframe_Init(self);
    }

    /// Flushes the cached candidate picture and clears transient seek flags
    /// (`decoder_prevframe_Flush`).
    pub fn flush(&mut self) {
        decoder_prevframe_Flush(self);
    }

    /// Resets previous-frame mode for transition back to normal playback
    /// (`decoder_prevframe_Reset`).
    pub fn reset(&mut self) {
        decoder_prevframe_Reset(self);
    }

    /// Queues a previous-frame request and returns the seek steps to execute
    /// (`DEC_PF_SEEK_STEPS_NONE` if a request is already in flight).
    pub fn request(&mut self) -> i32 {
        let mut seek_steps = DEC_PF_SEEK_STEPS_NONE;
        decoder_prevframe_Request(self, &mut seek_steps);
        seek_steps
    }

    /// Returns `true` while at least one previous-frame request is active
    /// (`decoder_prevframe_IsActive`).
    pub fn is_active(&self) -> bool {
        decoder_prevframe_IsActive(self)
    }

    /// Feeds a decoded picture (or `None` on drain/EOS) into the previous-frame
    /// buffer, returning `(Some(prev_pic), seek_steps)` when a previous frame is
    /// resolved and updating `inout_pts`.
    pub fn add_pic(
        &mut self,
        pic: Option<Box<Picture>>,
        inout_pts: &mut VlcTick,
    ) -> (Option<Box<Picture>>, i32) {
        let mut seek_steps = DEC_PF_SEEK_STEPS_NONE;
        let out = decoder_prevframe_AddPic(self, pic, inout_pts, &mut seek_steps);
        (out, seek_steps)
    }
}

/// Initializes previous-frame mode without enabling it (`decoder_prevframe_Init`).
pub fn decoder_prevframe_Init(pf: &mut decoder_prevframe) {
    pf.pic = None;
    pf.req_count = 0;
    pf.failed = false;
    pf.flushing = false;
    pf.seek_steps = DEC_PF_SEEK_STEPS_INITIAL;
}

/// Flushes the buffered picture when seeking (`decoder_prevframe_Flush`).
pub fn decoder_prevframe_Flush(pf: &mut decoder_prevframe) {
    pf.pic = None;
    pf.flushing = false;
    pf.failed = false;
}

/// Resets previous-frame mode when transitioning to normal playback
/// (`decoder_prevframe_Reset`).
pub fn decoder_prevframe_Reset(pf: &mut decoder_prevframe) {
    decoder_prevframe_Flush(pf);
    pf.seek_steps = DEC_PF_SEEK_STEPS_INITIAL;
    pf.req_count = 0;
}

/// Requests a previous frame (`decoder_prevframe_Request`).
///
/// If this is the first active request (`req_count == 0`), sets `*seek_steps`
/// to `pf.seek_steps` and marks `pf.flushing = true`. Otherwise sets
/// `*seek_steps` to `DEC_PF_SEEK_STEPS_NONE`.
pub fn decoder_prevframe_Request(pf: &mut decoder_prevframe, seek_steps: &mut i32) {
    if pf.req_count == 0 {
        *seek_steps = pf.seek_steps;
        pf.flushing = true;
    } else {
        *seek_steps = DEC_PF_SEEK_STEPS_NONE;
    }
    pf.req_count = pf.req_count.saturating_add(1);
}

/// Returns `true` if previous-frame mode has pending requests
/// (`decoder_prevframe_IsActive`).
#[inline]
pub fn decoder_prevframe_IsActive(pf: &decoder_prevframe) -> bool {
    pf.req_count > 0
}

/// Adds a decoded picture to the previous-frame tracker (`decoder_prevframe_AddPic`).
///
/// - `inout_pts`: pointer to the last displayed PTS; updated to the returned
///   previous frame's `date` when a previous frame is found.
/// - `seek_steps`: output seek request; a seek is requested whenever this
///   differs from `DEC_PF_SEEK_STEPS_NONE`.
///
/// When the previous frame is resolved, it is returned with its `p_next` field
/// populated with the picture that triggered the match so normal playback can
/// resume seamlessly.
pub fn decoder_prevframe_AddPic(
    pf: &mut decoder_prevframe,
    pic: Option<Box<Picture>>,
    inout_pts: &mut VlcTick,
    seek_steps: &mut i32,
) -> Option<Box<Picture>> {
    let pts = *inout_pts;
    *seek_steps = DEC_PF_SEEK_STEPS_NONE;

    if pf.flushing {
        drop(pic);
        return None;
    }

    if let Some(resume_pic) = pic {
        if pts <= resume_pic.date {
            if let Some(mut prev_pic) = pf.pic.take() {
                // Reached the previous frame.
                pf.req_count = pf.req_count.saturating_sub(1);
                *inout_pts = prev_pic.date;

                // Update seek request if more previous-frame steps remain queued.
                if pf.req_count > 0 {
                    *seek_steps = pf.seek_steps;
                    pf.flushing = true;
                }

                assert!(
                    prev_pic.p_next.is_none(),
                    "cached previous frame must not already have a next picture"
                );
                // Store the first pic to use if normal playback is resumed.
                prev_pic.p_next = Some(resume_pic);

                return Some(prev_pic);
            }

            if !pf.failed && pf.req_count > 0 {
                // Seek landed at or past the displayed PTS without a prior frame:
                // increase seek distance and try again.
                pf.seek_steps = pf.seek_steps.saturating_add(DEC_PF_SEEK_STEPS_INITIAL * 2);
                pf.failed = true;
                pf.flushing = true;
                *seek_steps = pf.seek_steps;
            }

            drop(resume_pic);
            return None;
        }

        // Store `resume_pic` as the latest candidate previous frame
        // (we only confirm it once a subsequent picture reaches `pts`).
        pf.pic = Some(resume_pic);
        return None;
    }

    if pf.pic.is_none() && !pf.failed && pf.req_count > 0 {
        // Need to seek again, and further.
        pf.seek_steps = pf.seek_steps.saturating_add(DEC_PF_SEEK_STEPS_INITIAL * 2);
        pf.failed = true;
        pf.flushing = true;
        *seek_steps = pf.seek_steps;
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_initial_state() {
        assert_eq!(DEC_PF_SEEK_STEPS_NONE, i32::MAX);
        assert_eq!(DEC_PF_SEEK_STEPS_INITIAL, 1);
        assert_eq!(DEC_PF_SEEK_STEPS_MAX, 200);

        let mut pf = decoder_prevframe::default();
        assert!(pf.pic.is_none());
        assert_eq!(pf.req_count, 0);
        assert_eq!(pf.seek_steps, DEC_PF_SEEK_STEPS_INITIAL);
        assert!(!pf.flushing);
        assert!(!pf.failed);
        assert!(!decoder_prevframe_IsActive(&pf));

        pf.req_count = 3;
        pf.flushing = true;
        pf.failed = true;
        pf.seek_steps = 11;
        decoder_prevframe_Init(&mut pf);
        assert_eq!(pf, decoder_prevframe::new());
    }

    #[test]
    fn single_previous_frame_resolution_and_resume_chain() {
        let mut pf = decoder_prevframe::new();
        let mut seek_steps = 0;

        decoder_prevframe_Request(&mut pf, &mut seek_steps);
        assert_eq!(seek_steps, DEC_PF_SEEK_STEPS_INITIAL);
        assert!(pf.flushing);
        assert!(decoder_prevframe_IsActive(&pf));

        // Pictures arriving while flushing are discarded.
        let mut pts = vlc_tick_from_ms(300);
        assert!(
            decoder_prevframe_AddPic(
                &mut pf,
                Some(Picture::boxed(vlc_tick_from_ms(50))),
                &mut pts,
                &mut seek_steps,
            )
            .is_none()
        );
        assert_eq!(seek_steps, DEC_PF_SEEK_STEPS_NONE);

        decoder_prevframe_Flush(&mut pf);
        assert!(!pf.flushing);

        // Feed candidate frames prior to 300 ms, then the frame at 300 ms.
        assert!(
            decoder_prevframe_AddPic(
                &mut pf,
                Some(Picture::boxed(vlc_tick_from_ms(100))),
                &mut pts,
                &mut seek_steps,
            )
            .is_none()
        );
        assert!(
            decoder_prevframe_AddPic(
                &mut pf,
                Some(Picture::boxed(vlc_tick_from_ms(200))),
                &mut pts,
                &mut seek_steps,
            )
            .is_none()
        );

        let prev = decoder_prevframe_AddPic(
            &mut pf,
            Some(Picture::boxed(vlc_tick_from_ms(300))),
            &mut pts,
            &mut seek_steps,
        )
        .expect("should resolve previous frame at 200 ms");

        assert_eq!(prev.date, vlc_tick_from_ms(200));
        assert_eq!(pts, vlc_tick_from_ms(200));
        assert_eq!(
            prev.p_next.as_ref().map(|p| p.date),
            Some(vlc_tick_from_ms(300))
        );
        assert_eq!(seek_steps, DEC_PF_SEEK_STEPS_NONE);
        assert!(!decoder_prevframe_IsActive(&pf));
        assert!(!pf.flushing);
    }

    #[test]
    fn queued_requests_backoff_and_reset() {
        let mut pf = DecoderPrevFrame::new();

        // First request triggers seek; second queues without a duplicate seek.
        assert_eq!(pf.request(), DEC_PF_SEEK_STEPS_INITIAL);
        assert_eq!(pf.request(), DEC_PF_SEEK_STEPS_NONE);
        assert_eq!(pf.req_count, 2);

        pf.flush();
        let mut pts = vlc_tick_from_ms(200);
        let (out1, seek1) = pf.add_pic(Some(Picture::boxed(vlc_tick_from_ms(100))), &mut pts);
        assert!(out1.is_none());
        assert_eq!(seek1, DEC_PF_SEEK_STEPS_NONE);

        let (out2, seek2) = pf.add_pic(Some(Picture::boxed(vlc_tick_from_ms(200))), &mut pts);
        assert_eq!(out2.expect("first step resolved").date, vlc_tick_from_ms(100));
        assert_eq!(pts, vlc_tick_from_ms(100));
        assert_eq!(pf.req_count, 1);
        assert_eq!(seek2, DEC_PF_SEEK_STEPS_INITIAL);
        assert!(pf.flushing);

        // Simulate flush completion followed by a miss (no prior frame before pts).
        pf.flush();
        let (out3, seek3) = pf.add_pic(Some(Picture::boxed(vlc_tick_from_ms(100))), &mut pts);
        assert!(out3.is_none());
        assert_eq!(seek3, DEC_PF_SEEK_STEPS_INITIAL + DEC_PF_SEEK_STEPS_INITIAL * 2);
        assert!(pf.failed);
        assert!(pf.flushing);

        // Reset clears all active state and restores initial seek steps.
        pf.reset();
        assert!(!pf.is_active());
        assert!(!pf.flushing);
        assert!(!pf.failed);
        assert_eq!(pf.seek_steps, DEC_PF_SEEK_STEPS_INITIAL);
        assert!(pf.pic.is_none());
    }
}
