//! Pure-Rust port of `videolan/vlc` `src/input/decoder_prevframe.c`
//! (with matching declarations from `src/input/decoder_prevframe.h`).
//!
//! Upstream provenance:
//! - Source: `src/input/decoder_prevframe.c` (VLC 4.0)
//! - Copyright (C) 2025 VLC authors, VideoLAN and Videolabs SAS
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Provides the state machine and picture buffer helpers used by VLC's input
//! decoder to step backwards by one or more frames (`previous-frame` mode).

#[allow(unused_imports)]
use crate::prelude::*;

/// Sentinel indicating that no backward seek is requested (`DEC_PF_SEEK_STEPS_NONE`).
pub const DEC_PF_SEEK_STEPS_NONE: i32 = i32::MAX;

/// Initial backward seek step count in frames behind the displayed PTS (`DEC_PF_SEEK_STEPS_INITIAL`).
pub const DEC_PF_SEEK_STEPS_INITIAL: i32 = 1;

/// Maximum backward seek step count (`DEC_PF_SEEK_STEPS_MAX`).
pub const DEC_PF_SEEK_STEPS_MAX: i32 = 200;

/// Minimal pure-Rust picture representation used by `DecoderPrevframe` (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// Presentation timestamp (`picture_t::date`).
    pub date: VlcTick,
    /// Optional decoded frame payload associated with this picture.
    pub frame: Option<VlcFrame>,
    /// Next picture in the chain (`picture_t::p_next`), used to hold the resume picture.
    pub next: Option<Box<Picture>>,
}

impl Picture {
    /// Creates a new picture with the given presentation timestamp and no payload or next link.
    pub fn new(date: VlcTick) -> Self {
        Self {
            date,
            frame: None,
            next: None,
        }
    }

    /// Creates a new picture carrying a `VlcFrame` payload and the given presentation timestamp.
    pub fn with_frame(date: VlcTick, frame: VlcFrame) -> Self {
        Self {
            date,
            frame: Some(frame),
            next: None,
        }
    }
}

/// Previous-frame stepping state machine (`struct decoder_prevframe`).
///
/// In VLC, callers guard access to this struct with an external lock.
#[derive(Debug, Clone, PartialEq)]
pub struct DecoderPrevframe {
    /// Buffered candidate previous picture (`pf->pic`).
    pub pic: Option<Box<Picture>>,
    /// Number of pending previous-frame requests (`pf->req_count`).
    pub req_count: u32,
    /// Current backward seek step distance in frames (`pf->seek_steps`).
    pub seek_steps: i32,
    /// Whether decoder output is currently being flushed for a seek (`pf->flushing`).
    pub flushing: bool,
    /// Whether the current seek attempt failed to land before the target PTS (`pf->failed`).
    pub failed: bool,
}

impl Default for DecoderPrevframe {
    fn default() -> Self {
        Self::new()
    }
}

impl DecoderPrevframe {
    /// Creates and initializes a `DecoderPrevframe` state machine (`decoder_prevframe_Init`).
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
        self.pic = None;
        self.req_count = 0;
        self.failed = false;
        self.flushing = false;
        self.seek_steps = DEC_PF_SEEK_STEPS_INITIAL;
    }

    /// Flushes the buffered picture and seek flags, e.g. when a seek completes (`decoder_prevframe_Flush`).
    pub fn flush(&mut self) {
        self.pic = None;
        self.flushing = false;
        self.failed = false;
    }

    /// Resets previous-frame mode for transition back to normal playback (`decoder_prevframe_Reset`).
    pub fn reset(&mut self) {
        self.flush();
        self.seek_steps = DEC_PF_SEEK_STEPS_INITIAL;
        self.req_count = 0;
    }

    /// Requests a previous frame and returns the seek steps to issue (`decoder_prevframe_Request`).
    ///
    /// Returns `DEC_PF_SEEK_STEPS_NONE` if a request is already in flight.
    pub fn request(&mut self) -> i32 {
        let seek_steps = if self.req_count == 0 {
            self.flushing = true;
            self.seek_steps
        } else {
            DEC_PF_SEEK_STEPS_NONE
        };
        self.req_count = self.req_count.saturating_add(1);
        seek_steps
    }

    /// Returns `true` when at least one previous-frame request is active (`decoder_prevframe_IsActive`).
    pub fn is_active(&self) -> bool {
        self.req_count > 0
    }

    /// Feeds a decoded picture (or `None` on EOS/drain) into the previous-frame tracker
    /// (`decoder_prevframe_AddPic`).
    ///
    /// - `inout_pts`: last displayed PTS; updated to the returned previous picture's `date` when found.
    /// - `seek_steps`: set to a value other than `DEC_PF_SEEK_STEPS_NONE` when a seek is required.
    ///
    /// When the previous frame is identified, returns `Some(prev_pic)` with `prev_pic.next`
    /// holding the picture at/after `inout_pts` so normal playback can resume cleanly.
    pub fn add_pic(
        &mut self,
        pic: Option<Box<Picture>>,
        inout_pts: &mut VlcTick,
        seek_steps: &mut i32,
    ) -> Option<Box<Picture>> {
        let pts = *inout_pts;
        *seek_steps = DEC_PF_SEEK_STEPS_NONE;

        if self.flushing {
            drop(pic);
            return None;
        }

        if let Some(ref incoming) = pic {
            if pts <= incoming.date && self.pic.is_some() {
                // Reached the previous frame: `self.pic` is immediately before `incoming`.
                let resume_pic = pic;
                let mut prev_pic = self.pic.take()?;
                self.req_count = self.req_count.saturating_sub(1);

                *inout_pts = prev_pic.date;

                // Update seek request if more previous-frame steps are queued.
                if self.req_count > 0 {
                    *seek_steps = self.seek_steps;
                    self.flushing = true;
                }

                assert!(prev_pic.next.is_none());
                // Store the first pic to use if normal playback is resumed.
                prev_pic.next = resume_pic;

                return Some(prev_pic);
            }
        }

        let at_or_past_pts = match pic.as_ref() {
            None => true,
            Some(incoming) => incoming.date >= pts,
        };

        if at_or_past_pts {
            if self.pic.is_none() && !self.failed && self.req_count > 0 {
                // We need to seek again, and further back.
                self.seek_steps = self.seek_steps.saturating_add(DEC_PF_SEEK_STEPS_INITIAL * 2);
                self.failed = true;
                self.flushing = true;
                *seek_steps = self.seek_steps;
            }

            drop(pic);
            return None;
        }

        // Store the pic as the potential previous-frame (confirmed only from the next pic date).
        self.pic = pic;

        None
    }
}

/// Initializes a `DecoderPrevframe` instance (`decoder_prevframe_Init`).
pub fn decoder_prevframe_init(pf: &mut DecoderPrevframe) {
    pf.init();
}

/// Flushes buffered state when seeking (`decoder_prevframe_Flush`).
pub fn decoder_prevframe_flush(pf: &mut DecoderPrevframe) {
    pf.flush();
}

/// Resets previous-frame mode for normal playback (`decoder_prevframe_Reset`).
pub fn decoder_prevframe_reset(pf: &mut DecoderPrevframe) {
    pf.reset();
}

/// Requests a previous frame and writes the seek step count to `seek_steps`
/// (`decoder_prevframe_Request`).
pub fn decoder_prevframe_request(pf: &mut DecoderPrevframe, seek_steps: &mut i32) {
    *seek_steps = pf.request();
}

/// Returns whether previous-frame mode is currently active (`decoder_prevframe_IsActive`).
pub fn decoder_prevframe_is_active(pf: &DecoderPrevframe) -> bool {
    pf.is_active()
}

/// Adds a picture to the previous-frame tracker (`decoder_prevframe_AddPic`).
pub fn decoder_prevframe_add_pic(
    pf: &mut DecoderPrevframe,
    pic: Option<Box<Picture>>,
    inout_pts: &mut VlcTick,
    seek_steps: &mut i32,
) -> Option<Box<Picture>> {
    pf.add_pic(pic, inout_pts, seek_steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_flush_and_reset_restore_expected_state() {
        let mut pf = DecoderPrevframe::new();
        assert_eq!(DEC_PF_SEEK_STEPS_NONE, i32::MAX);
        assert_eq!(DEC_PF_SEEK_STEPS_INITIAL, 1);
        assert_eq!(DEC_PF_SEEK_STEPS_MAX, 200);
        assert!(!decoder_prevframe_is_active(&pf));
        assert_eq!(pf.seek_steps, DEC_PF_SEEK_STEPS_INITIAL);

        pf.pic = Some(Box::new(Picture::new(100)));
        pf.req_count = 2;
        pf.seek_steps = 5;
        pf.flushing = true;
        pf.failed = true;

        decoder_prevframe_flush(&mut pf);
        assert!(pf.pic.is_none());
        assert!(!pf.flushing);
        assert!(!pf.failed);
        assert_eq!(pf.req_count, 2);
        assert_eq!(pf.seek_steps, 5);

        decoder_prevframe_reset(&mut pf);
        assert_eq!(pf.seek_steps, DEC_PF_SEEK_STEPS_INITIAL);
        assert_eq!(pf.req_count, 0);
        assert!(!decoder_prevframe_is_active(&pf));
    }

    #[test]
    fn request_and_flushing_drop_incoming_pictures() {
        let mut pf = DecoderPrevframe::new();
        let mut seek_steps = 0;

        decoder_prevframe_request(&mut pf, &mut seek_steps);
        assert_eq!(seek_steps, DEC_PF_SEEK_STEPS_INITIAL);
        assert!(pf.flushing);
        assert!(decoder_prevframe_is_active(&pf));
        assert_eq!(pf.req_count, 1);

        decoder_prevframe_request(&mut pf, &mut seek_steps);
        assert_eq!(seek_steps, DEC_PF_SEEK_STEPS_NONE);
        assert_eq!(pf.req_count, 2);

        let mut pts = 500;
        let out = decoder_prevframe_add_pic(&mut pf, Some(Box::new(Picture::new(100))), &mut pts, &mut seek_steps);
        assert!(out.is_none());
        assert_eq!(seek_steps, DEC_PF_SEEK_STEPS_NONE);
        assert!(pf.pic.is_none());
        assert_eq!(pts, 500);
    }

    #[test]
    fn add_pic_selects_previous_frame_and_links_resume_picture() {
        let mut pf = DecoderPrevframe::new();
        let mut seek_steps = 0;

        decoder_prevframe_request(&mut pf, &mut seek_steps);
        decoder_prevframe_flush(&mut pf);

        let mut pts = 500;
        assert!(decoder_prevframe_add_pic(&mut pf, Some(Box::new(Picture::new(100))), &mut pts, &mut seek_steps).is_none());
        assert_eq!(seek_steps, DEC_PF_SEEK_STEPS_NONE);

        assert!(decoder_prevframe_add_pic(&mut pf, Some(Box::new(Picture::new(300))), &mut pts, &mut seek_steps).is_none());
        assert!(decoder_prevframe_add_pic(&mut pf, Some(Box::new(Picture::new(400))), &mut pts, &mut seek_steps).is_none());

        let result = decoder_prevframe_add_pic(&mut pf, Some(Box::new(Picture::new(500))), &mut pts, &mut seek_steps)
            .expect("expected previous frame 400");

        assert_eq!(result.date, 400);
        assert_eq!(pts, 400);
        assert_eq!(seek_steps, DEC_PF_SEEK_STEPS_NONE);
        assert!(!decoder_prevframe_is_active(&pf));
        assert!(!pf.flushing);
        assert!(pf.pic.is_none());
        assert_eq!(result.next.as_ref().map(|p| p.date), Some(500));
    }

    #[test]
    fn add_pic_with_queued_requests_triggers_follow_up_seek() {
        let mut pf = DecoderPrevframe::new();
        let mut seek_steps = 0;

        decoder_prevframe_request(&mut pf, &mut seek_steps);
        decoder_prevframe_request(&mut pf, &mut seek_steps);
        decoder_prevframe_flush(&mut pf);

        let mut pts = 200;
        assert!(decoder_prevframe_add_pic(&mut pf, Some(Box::new(Picture::new(100))), &mut pts, &mut seek_steps).is_none());

        let result = decoder_prevframe_add_pic(&mut pf, Some(Box::new(Picture::new(200))), &mut pts, &mut seek_steps)
            .expect("expected previous frame 100");

        assert_eq!(result.date, 100);
        assert_eq!(pts, 100);
        assert_eq!(pf.req_count, 1);
        assert!(pf.flushing);
        assert_eq!(seek_steps, pf.seek_steps);
    }

    #[test]
    fn overshoot_without_buffered_pic_expands_seek_steps() {
        let mut pf = DecoderPrevframe::new();
        let mut seek_steps = 0;

        decoder_prevframe_request(&mut pf, &mut seek_steps);
        decoder_prevframe_flush(&mut pf);

        let mut pts = 500;
        let out = decoder_prevframe_add_pic(&mut pf, Some(Box::new(Picture::new(500))), &mut pts, &mut seek_steps);
        assert!(out.is_none());
        assert!(pf.failed);
        assert!(pf.flushing);
        assert_eq!(pf.seek_steps, DEC_PF_SEEK_STEPS_INITIAL + DEC_PF_SEEK_STEPS_INITIAL * 2);
        assert_eq!(seek_steps, 3);

        // Subsequent flush clears failed/flushing but preserves widened seek_steps.
        decoder_prevframe_flush(&mut pf);
        assert!(!pf.failed);
        assert!(!pf.flushing);
        assert_eq!(pf.seek_steps, 3);
    }
}
