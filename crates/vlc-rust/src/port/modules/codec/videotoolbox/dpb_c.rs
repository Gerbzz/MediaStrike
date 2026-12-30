//! Pure-Rust port of `videolan/vlc` `modules/codec/videotoolbox/dpb.c`
//! (and accompanying declarations from `modules/codec/videotoolbox/dpb.h`):
//! VideoToolbox decoder picture output pacing (Decoded Picture Buffer).
//!
//! # Provenance
//! Ported from upstream `videolan/vlc` (`modules/codec/videotoolbox/dpb.c`,
//! Copyright © 2015–2023 VideoLabs, VideoLAN and VLC authors), licensed under
//! LGPL-2.1-or-later / GPL-2.0-or-later.

use std::fmt;

use crate::prelude::*;

/// Maximum number of pictures tracked by the DPB (`DPB_MAX_PICS` in `dpb.h`).
pub const DPB_MAX_PICS: u8 = 16;

/// Picture node produced by the DPB (`picture_t` subset needed by `dpb.c`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Picture {
    /// Presentation timestamp (`picture_t::date`).
    pub date: VlcTick,
    /// Optional underlying frame payload.
    pub frame: Option<VlcFrame>,
    /// Caller-assigned picture identifier or opaque tag.
    pub id: u64,
    /// Next picture in an output chain (`picture_t::p_next`).
    pub p_next: Option<Box<Picture>>,
}

impl Picture {
    /// Creates a new `Picture` with `date = VLC_TICK_INVALID` and no chained next picture.
    pub fn new(id: u64) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            frame: None,
            id,
            p_next: None,
        }
    }

    /// Creates a new `Picture` with an explicit presentation timestamp.
    pub fn with_date(id: u64, date: VlcTick) -> Self {
        Self {
            date,
            frame: None,
            id,
            p_next: None,
        }
    }

    /// Flattens a `p_next`-linked chain of `Picture`s into a `Vec<Picture>`,
    /// clearing each element's `p_next` link.
    pub fn into_vec(mut head: Option<Box<Picture>>) -> Vec<Picture> {
        let mut out = Vec::new();
        while let Some(mut pic) = head {
            head = pic.p_next.take();
            out.push(*pic);
        }
        out
    }
}

/// Rational timestamp accumulator without long-term rounding drift (`date_t` in `vlc_tick.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DateT {
    pub date: VlcTick,
    pub i_divider_num: u32,
    pub i_divider_den: u32,
    pub i_remainder: u32,
}

impl DateT {
    /// Creates and initializes a `DateT` (`date_Init`).
    pub fn new(num: u32, den: u32) -> Self {
        let mut d = Self::default();
        d.init(num, den);
        d
    }

    /// Initializes a `DateT` (`date_Init`).
    pub fn init(&mut self, num: u32, den: u32) {
        self.date = VLC_TICK_INVALID;
        self.i_divider_num = num;
        self.i_divider_den = den;
        self.i_remainder = 0;
    }

    /// Changes the rate of a `DateT` while rescaling the remainder (`date_Change`).
    pub fn change(&mut self, num: u32, den: u32) {
        assert!(self.i_divider_num != 0, "date_Change: i_divider_num must be non-zero");
        let scaled = (self.i_remainder as u64) * (num as u64) / (self.i_divider_num as u64);
        self.i_remainder = scaled as u32;
        self.i_divider_num = num;
        self.i_divider_den = den;
    }

    /// Sets the exact timestamp and resets the remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.i_remainder = 0;
    }

    /// Gets the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Moves the timestamp forward by `count` ticks/samples using Bresenham error accumulation (`date_Increment`).
    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        assert!(self.i_divider_num != 0, "date_Increment: i_divider_num must be non-zero");

        let dividend = (count as i128) * (CLOCK_FREQ as i128) * (self.i_divider_den as i128);
        let num = self.i_divider_num as i128;
        let quot = (dividend / num) as VlcTick;
        let rem = (dividend % num) as u64;

        self.date += quot;
        let mut new_rem = (self.i_remainder as u64) + rem;
        let div_u64 = self.i_divider_num as u64;

        if new_rem >= div_u64 {
            assert!(new_rem < 2 * div_u64);
            self.date += 1;
            new_rem -= div_u64;
        }
        self.i_remainder = new_rem as u32;
        self.date
    }

    /// Moves the timestamp backward by `count` ticks/samples (`date_Decrement`).
    pub fn decrement(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        assert!(self.i_divider_num != 0, "date_Decrement: i_divider_num must be non-zero");

        let dividend = (count as i128) * (CLOCK_FREQ as i128) * (self.i_divider_den as i128);
        let num = self.i_divider_num as i128;
        let quot = (dividend / num) as VlcTick;
        let rem_adjust = (dividend % num) as u32;

        self.date -= quot;
        if self.i_remainder < rem_adjust {
            assert!(self.i_remainder < self.i_divider_num);
            self.date -= 1;
            self.i_remainder += self.i_divider_num;
        }
        self.i_remainder -= rem_adjust;
        self.date
    }
}

/// Mastering display color volume metadata (`frame_info_t::mastering`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FrameMastering {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

/// Content light level metadata (`frame_info_t::lighting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FrameLighting {
    pub max_cll: u16,
    pub max_fall: u16,
}

/// Decoded picture metadata and buffering entry (`frame_info_t` in `dpb.h`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct FrameInfo {
    pub p_picture: Option<Box<Picture>>,
    pub i_poc: i32,
    pub i_foc: i32,
    pub pts: VlcTick,
    pub dts: VlcTick,
    pub field_rate_num: u32,
    pub field_rate_den: u32,
    pub b_flush: bool,
    pub b_eos: bool,
    pub b_keyframe: bool,
    pub b_leading: bool,
    pub b_field: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub b_output_needed: bool,
    pub b_no_output_of_prior_pics: bool,
    pub b_no_rasl_output: bool,
    pub i_num_ts: u8,
    pub i_max_pics_buffering: u8,
    pub i_max_num_reorder: u8,
    pub i_max_latency_pics: u8,
    pub i_latency: u8,
    pub i_length: u32,
    pub mastering: FrameMastering,
    pub lighting: FrameLighting,
    pub p_next: Option<Box<FrameInfo>>,
}

/// Picture release callback type (`void (*pf_release)(picture_t *)`).
pub type PictureReleaseFn = Box<dyn FnMut(Picture)>;

/// Decoded Picture Buffer (`struct dpb_s` in `dpb.h`).
pub struct Dpb {
    pub p_entries: Option<Box<FrameInfo>>,
    /// Number of virtual buffers used (depends on `i_fields_per_buffer`).
    pub i_size: u8,
    pub i_stored_fields: u8,
    pub i_need_output_size: u8,
    pub i_max_pics: u8,
    /// Stores 2 fields or 1 field/frame per buffer.
    pub i_fields_per_buffer: u8,
    pub b_strict_reorder: bool,
    pub b_invalid_pic_reorder_max: bool,
    pub b_poc_based_reorder: bool,
    pub pf_release: Option<PictureReleaseFn>,
}

impl Default for Dpb {
    fn default() -> Self {
        Self {
            p_entries: None,
            i_size: 0,
            i_stored_fields: 0,
            i_need_output_size: 0,
            i_max_pics: DPB_MAX_PICS,
            i_fields_per_buffer: 1,
            b_strict_reorder: false,
            b_invalid_pic_reorder_max: false,
            b_poc_based_reorder: true,
            pf_release: None,
        }
    }
}

impl fmt::Debug for Dpb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dpb")
            .field("p_entries", &self.p_entries)
            .field("i_size", &self.i_size)
            .field("i_stored_fields", &self.i_stored_fields)
            .field("i_need_output_size", &self.i_need_output_size)
            .field("i_max_pics", &self.i_max_pics)
            .field("i_fields_per_buffer", &self.i_fields_per_buffer)
            .field("b_strict_reorder", &self.b_strict_reorder)
            .field("b_invalid_pic_reorder_max", &self.b_invalid_pic_reorder_max)
            .field("b_poc_based_reorder", &self.b_poc_based_reorder)
            .field("pf_release", &self.pf_release.as_ref().map(|_| "<callback>"))
            .finish()
    }
}

impl Dpb {
    /// Creates an empty `Dpb` with default settings (`i_max_pics = DPB_MAX_PICS`,
    /// `i_fields_per_buffer = 1`, `b_poc_based_reorder = true`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Installs or replaces the picture release callback (`pf_release`).
    pub fn set_release_callback(&mut self, cb: impl FnMut(Picture) + 'static) {
        self.pf_release = Some(Box::new(cb));
    }

    fn release_picture(&mut self, pic: Picture) {
        if let Some(ref mut release) = self.pf_release {
            release(pic);
        }
    }

    fn finalize_removed_slot(&mut self, mut info: Box<FrameInfo>) {
        let field_count = if info.b_field { 1 } else { 2 };
        assert!(self.i_stored_fields >= field_count);
        self.i_stored_fields -= field_count;
        if self.i_fields_per_buffer == 2 {
            self.i_size = (self.i_stored_fields + 1) / 2;
        } else {
            assert!(self.i_size > 0);
            self.i_size -= 1;
        }

        if info.b_output_needed {
            assert!(self.i_need_output_size > 0);
            self.i_need_output_size -= 1;
        }
        if let Some(pic) = info.p_picture.take() {
            self.release_picture(*pic);
        }
    }

    fn output_frame_inner(
        i_need_output_size: &mut u8,
        i_stored_fields: u8,
        ptsdate: &mut DateT,
        info: &mut FrameInfo,
    ) -> Option<Box<Picture>> {
        // Asynchronous fallback time init
        if ptsdate.get() == VLC_TICK_INVALID {
            let fallback = if info.pts != VLC_TICK_INVALID {
                info.pts
            } else {
                info.dts
            };
            ptsdate.set(fallback);
        }

        // Compute time from output if missing
        if info.pts == VLC_TICK_INVALID {
            info.pts = ptsdate.get();
        } else {
            ptsdate.set(info.pts);
        }

        // Update frame rate (used on interpolation)
        if info.field_rate_num != ptsdate.i_divider_num
            || info.field_rate_den != ptsdate.i_divider_den
        {
            // No date_Change due to possible invalid num
            ptsdate.init(info.field_rate_num, info.field_rate_den);
            ptsdate.set(info.pts);
        }

        // Set next picture time, in case it is missing
        if info.i_length != 0 {
            ptsdate.set(info.pts.saturating_add(VlcTick::from(info.i_length)));
        } else {
            ptsdate.increment(u32::from(info.i_num_ts));
        }

        // Extract attached field to output
        let mut output = info.p_picture.take();
        if let Some(ref mut pic) = output {
            if pic.date == VLC_TICK_INVALID {
                pic.date = info.pts;
            }
        }

        if info.b_output_needed {
            assert!(*i_need_output_size > 0);
            *i_need_output_size -= 1;
            info.b_output_needed = false;
        }
        assert!(*i_need_output_size <= i_stored_fields);

        output
    }

    fn output_head_frame(&mut self, ptsdate: &mut DateT) -> Option<Box<Picture>> {
        let head = self.p_entries.as_deref_mut()?;
        Self::output_frame_inner(
            &mut self.i_need_output_size,
            self.i_stored_fields,
            ptsdate,
            head,
        )
    }

    /// Inserts a `FrameInfo` entry into the DPB sorted by FOC (if `b_poc_based_reorder`)
    /// or PTS (`InsertIntoDPB`).
    pub fn insert(&mut self, mut info: Box<FrameInfo>) {
        let mut cursor = &mut self.p_entries;
        loop {
            let should_insert = match cursor.as_ref() {
                None => true,
                Some(entry) if self.b_poc_based_reorder => entry.i_foc > info.i_foc,
                Some(entry) => entry.pts >= info.pts,
            };

            if should_insert {
                let field_count = if info.b_field { 1 } else { 2 };
                let output_needed = info.b_output_needed;
                info.p_next = cursor.take();
                *cursor = Some(info);

                self.i_stored_fields += field_count;
                if self.i_fields_per_buffer == 2 {
                    self.i_size = (self.i_stored_fields + 1) / 2;
                } else {
                    self.i_size += 1;
                }
                if output_needed {
                    self.i_need_output_size += 1;
                }
                assert!(self.i_need_output_size <= self.i_stored_fields);
                break;
            }

            cursor = &mut cursor.as_mut().expect("checked Some above").p_next;
        }
    }

    /// Removes a slot from an external/detached `Option<Box<FrameInfo>>` cursor, updating
    /// DPB field/buffer counts and releasing any attached picture (`RemoveDPBSlot`).
    pub fn remove_slot(&mut self, slot: &mut Option<Box<FrameInfo>>) {
        assert!(self.i_stored_fields >= self.i_need_output_size);
        let Some(mut info) = slot.take() else {
            return;
        };
        *slot = info.p_next.take();
        self.finalize_removed_slot(info);
    }

    /// Removes the head entry of the DPB (`ReduceDPBSize` / `RemoveDPBSlot(dpb, &dpb->p_entries)`).
    pub fn remove_head(&mut self) {
        assert!(self.i_stored_fields >= self.i_need_output_size);
        let Some(mut info) = self.p_entries.take() else {
            return;
        };
        self.p_entries = info.p_next.take();
        self.finalize_removed_slot(info);
    }

    /// Removes the entry at `index` (0-based) from `p_entries`. Returns `true` if removed.
    pub fn remove_at(&mut self, index: usize) -> bool {
        let mut entries = self.p_entries.take();
        let mut removed = None;
        {
            let mut cursor = &mut entries;
            let mut i = 0;
            while cursor.is_some() {
                if i == index {
                    if let Some(mut node) = cursor.take() {
                        *cursor = node.p_next.take();
                        removed = Some(node);
                    }
                    break;
                }
                cursor = &mut cursor.as_mut().expect("checked Some above").p_next;
                i += 1;
            }
        }
        self.p_entries = entries;
        if let Some(node) = removed {
            assert!(self.i_stored_fields >= self.i_need_output_size);
            self.finalize_removed_slot(node);
            true
        } else {
            false
        }
    }

    /// Interpolates/updates timestamps using `ptsdate`, detaches the `Picture` from `info`,
    /// and clears `b_output_needed` (`DPBOutputFrame`).
    pub fn output_frame(
        &mut self,
        ptsdate: &mut DateT,
        info: &mut FrameInfo,
    ) -> Option<Box<Picture>> {
        Self::output_frame_inner(
            &mut self.i_need_output_size,
            self.i_stored_fields,
            ptsdate,
            info,
        )
    }

    /// Bumps pictures out of the DPB according to flush, buffering, reorder, and latency limits (`BumpDPB`).
    fn bump(&mut self, ptsdate: &mut DateT, info: &FrameInfo) -> Option<Box<Picture>> {
        let mut output: Option<Box<Picture>> = None;
        let mut tail = &mut output;

        while self.i_stored_fields > 0 {
            let mut should_output = false;

            if info.b_flush && self.i_stored_fields > 0 {
                should_output = true;
            } else if self.i_size >= info.i_max_pics_buffering {
                should_output = true;
            } else if info.i_max_num_reorder > 0
                && self.i_need_output_size > info.i_max_num_reorder
            {
                should_output = true;
            } else if info.i_max_latency_pics > 0 && self.i_need_output_size > 0 {
                let mut cur = self.p_entries.as_deref();
                while let Some(p) = cur {
                    if p.b_output_needed && p.i_latency >= info.i_max_latency_pics {
                        should_output = true;
                        break;
                    }
                    cur = p.p_next.as_deref();
                }
            }

            if !should_output {
                break;
            }

            if let Some(pic) = self.output_head_frame(ptsdate) {
                tail = &mut tail.insert(pic).p_next;
            }

            self.remove_head();
        }

        output
    }

    /// Outputs and removes all buffered entries from the DPB (`EmptyDPB`).
    pub fn empty(&mut self, ptsdate: &mut DateT) -> Option<Box<Picture>> {
        let mut output: Option<Box<Picture>> = None;
        let mut tail = &mut output;

        while self.i_size > 0 {
            if let Some(pic) = self.output_head_frame(ptsdate) {
                tail = &mut tail.insert(pic).p_next;
            }
            self.remove_head();
        }

        output
    }

    /// Performs H.264/HEVC DPB output and removal for an incoming `FrameInfo` (`DPBOutputAndRemoval`).
    pub fn output_and_removal(
        &mut self,
        ptsdate: &mut DateT,
        info: &FrameInfo,
    ) -> Option<Box<Picture>> {
        // C 5.2.3 Additional Bumping
        if info.b_output_needed {
            let mut cur = self.p_entries.as_deref_mut();
            while let Some(p) = cur {
                if p.b_output_needed && p.i_foc > info.i_foc {
                    p.i_latency += 1;
                }
                cur = p.p_next.as_deref_mut();
            }
        }

        // IRAP picture with NoRaslOutputFlag
        if info.b_no_rasl_output && info.b_keyframe {
            let mut discarded = if info.b_no_output_of_prior_pics {
                // Discard everything
                self.empty(ptsdate)
            } else {
                // Clean-up only non-ref && non-needed
                let mut entries = self.p_entries.take();
                {
                    let mut cursor = &mut entries;
                    loop {
                        let should_remove = match cursor.as_ref() {
                            None => break,
                            Some(node) => !node.b_output_needed,
                        };
                        if should_remove {
                            self.remove_slot(cursor);
                        } else {
                            cursor = &mut cursor.as_mut().expect("checked Some above").p_next;
                        }
                    }
                }
                self.p_entries = entries;
                None
            };

            while let Some(mut pic) = discarded {
                discarded = pic.p_next.take();
                self.release_picture(*pic);
            }

            // Output remaining C.5.2.2 2. al.2
            self.empty(ptsdate)
        } else {
            // Regular bump process
            self.bump(ptsdate, info)
        }
    }
}

/// Inserts `info` into `dpb` (`InsertIntoDPB`).
pub fn insert_into_dpb(dpb: &mut Dpb, info: Box<FrameInfo>) {
    dpb.insert(info);
}

/// Removes a slot from `slot`, updating `dpb` accounting (`RemoveDPBSlot`).
pub fn remove_dpb_slot(dpb: &mut Dpb, slot: &mut Option<Box<FrameInfo>>) {
    dpb.remove_slot(slot);
}

/// Empties all pictures from `dpb` (`EmptyDPB`).
pub fn empty_dpb(dpb: &mut Dpb, ptsdate: &mut DateT) -> Option<Box<Picture>> {
    dpb.empty(ptsdate)
}

/// Outputs a single `FrameInfo`'s picture while updating `ptsdate` (`DPBOutputFrame`).
pub fn dpb_output_frame(
    dpb: &mut Dpb,
    ptsdate: &mut DateT,
    info: &mut FrameInfo,
) -> Option<Box<Picture>> {
    dpb.output_frame(ptsdate, info)
}

/// Runs DPB output and removal for an incoming `FrameInfo` (`DPBOutputAndRemoval`).
pub fn dpb_output_and_removal(
    dpb: &mut Dpb,
    ptsdate: &mut DateT,
    info: &FrameInfo,
) -> Option<Box<Picture>> {
    dpb.output_and_removal(ptsdate, info)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn make_frame(id: u64, foc: i32, pts: VlcTick) -> Box<FrameInfo> {
        Box::new(FrameInfo {
            p_picture: Some(Box::new(Picture::new(id))),
            i_poc: foc,
            i_foc: foc,
            pts,
            dts: pts,
            field_rate_num: 25,
            field_rate_den: 1,
            b_output_needed: true,
            i_num_ts: 1,
            i_max_pics_buffering: 4,
            i_max_num_reorder: 2,
            ..FrameInfo::default()
        })
    }

    #[test]
    fn test_insert_poc_and_pts_ordering() {
        let mut dpb = Dpb::new();
        dpb.b_poc_based_reorder = true;

        insert_into_dpb(&mut dpb, make_frame(1, 4, 400));
        insert_into_dpb(&mut dpb, make_frame(2, 0, 100));
        insert_into_dpb(&mut dpb, make_frame(3, 2, 200));
        // Equal FOC inserts after existing equal FOC (`entry.i_foc > info.i_foc` is false)
        insert_into_dpb(&mut dpb, make_frame(4, 2, 250));

        assert_eq!(dpb.i_size, 4);
        assert_eq!(dpb.i_stored_fields, 8);
        assert_eq!(dpb.i_need_output_size, 4);

        let mut ptsdate = DateT::new(25, 1);
        let pics = Picture::into_vec(empty_dpb(&mut dpb, &mut ptsdate));
        let ids: Vec<u64> = pics.iter().map(|p| p.id).collect();
        assert_eq!(ids, vec![2, 3, 4, 1]);
        assert_eq!(dpb.i_size, 0);
        assert_eq!(dpb.i_stored_fields, 0);
        assert_eq!(dpb.i_need_output_size, 0);

        // PTS-based reorder uses `>=`, so equal PTS inserts before existing equal PTS
        let mut pts_dpb = Dpb::new();
        pts_dpb.b_poc_based_reorder = false;
        insert_into_dpb(&mut pts_dpb, make_frame(10, 0, 200));
        insert_into_dpb(&mut pts_dpb, make_frame(11, 0, 200));
        insert_into_dpb(&mut pts_dpb, make_frame(12, 0, 100));

        let mut ptsdate2 = DateT::new(25, 1);
        let pics2 = Picture::into_vec(empty_dpb(&mut pts_dpb, &mut ptsdate2));
        let ids2: Vec<u64> = pics2.iter().map(|p| p.id).collect();
        assert_eq!(ids2, vec![12, 11, 10]);
    }

    #[test]
    fn test_dpb_output_frame_timestamp_interpolation() {
        let mut dpb = Dpb::new();
        let mut ptsdate = DateT::new(25, 1);

        // First frame has invalid PTS, valid DTS -> initializes ptsdate from DTS
        let mut f1 = make_frame(1, 0, VLC_TICK_INVALID);
        f1.dts = 100_000;
        f1.i_num_ts = 2; // 2 fields at 25/1 -> +80_000 us

        insert_into_dpb(&mut dpb, f1);
        let mut f1 = dpb.p_entries.take().expect("expected inserted frame 1");
        let p1 = dpb_output_frame(&mut dpb, &mut ptsdate, &mut f1).expect("expected picture 1");
        assert_eq!(p1.date, 100_000);
        assert_eq!(f1.pts, 100_000);
        assert!(!f1.b_output_needed);
        assert_eq!(ptsdate.get(), 180_000);
        dpb.p_entries = Some(f1);
        dpb.remove_head();

        // Second frame has invalid PTS and invalid DTS -> gets interpolated 180_000,
        // and uses explicit i_length instead of date_Increment
        let mut f2 = make_frame(2, 2, VLC_TICK_INVALID);
        f2.dts = VLC_TICK_INVALID;
        f2.i_length = 40_000;

        insert_into_dpb(&mut dpb, f2);
        let mut f2 = dpb.p_entries.take().expect("expected inserted frame 2");
        let p2 = dpb_output_frame(&mut dpb, &mut ptsdate, &mut f2).expect("expected picture 2");
        assert_eq!(p2.date, 180_000);
        assert_eq!(ptsdate.get(), 220_000);
        dpb.p_entries = Some(f2);
        dpb.remove_head();
        assert_eq!(dpb.i_size, 0);
        assert_eq!(dpb.i_need_output_size, 0);
    }

    #[test]
    fn test_bump_dpb_reorder_latency_and_flush() {
        let mut dpb = Dpb::new();
        let mut ptsdate = DateT::new(50, 1);

        // Insert FOC 4, 6 with latency limit 2
        let mut f4 = make_frame(1, 4, 40_000);
        f4.i_max_pics_buffering = 8;
        f4.i_max_num_reorder = 4;
        f4.i_max_latency_pics = 2;
        insert_into_dpb(&mut dpb, f4);

        let mut f6 = make_frame(2, 6, 60_000);
        f6.i_max_pics_buffering = 8;
        f6.i_max_num_reorder = 4;
        f6.i_max_latency_pics = 2;
        insert_into_dpb(&mut dpb, f6);

        // Incoming FOC 2 increments latency on FOC 4 and 6 to 1 (below threshold 2)
        let mut f2 = make_frame(3, 2, 20_000);
        f2.i_max_pics_buffering = 8;
        f2.i_max_num_reorder = 4;
        f2.i_max_latency_pics = 2;
        assert!(dpb_output_and_removal(&mut dpb, &mut ptsdate, &f2).is_none());
        insert_into_dpb(&mut dpb, f2);

        // Incoming FOC 0 increments latency on FOC 2 (->1), 4 (->2), 6 (->2): triggers bump!
        let mut f0 = make_frame(4, 0, 10_000);
        f0.i_max_pics_buffering = 8;
        f0.i_max_num_reorder = 4;
        f0.i_max_latency_pics = 2;
        let bumped = Picture::into_vec(dpb_output_and_removal(&mut dpb, &mut ptsdate, &f0));
        // Head is FOC 2 (id=3), then FOC 4 (id=1), then FOC 6 (id=2) leaves latency >= 2 cleared
        assert_eq!(
            bumped.iter().map(|p| p.id).collect::<Vec<_>>(),
            vec![3, 1, 2]
        );
        assert_eq!(dpb.i_size, 0);

        // Insert f0 and flush everything
        insert_into_dpb(&mut dpb, f0);
        let flush_info = FrameInfo {
            b_flush: true,
            ..FrameInfo::default()
        };
        let flushed = Picture::into_vec(dpb_output_and_removal(&mut dpb, &mut ptsdate, &flush_info));
        assert_eq!(flushed.iter().map(|p| p.id).collect::<Vec<_>>(), vec![4]);
        assert_eq!(dpb.i_size, 0);
    }

    #[test]
    fn test_irap_no_rasl_output_discard_and_cleanup() {
        let released = Rc::new(RefCell::new(Vec::<u64>::new()));
        let released_clone = Rc::clone(&released);

        let mut dpb = Dpb::new();
        dpb.set_release_callback(move |pic| {
            released_clone.borrow_mut().push(pic.id);
        });
        let mut ptsdate = DateT::new(25, 1);

        // Case 1: b_no_output_of_prior_pics = true -> discards all prior pictures via pf_release
        insert_into_dpb(&mut dpb, make_frame(10, 0, 100));
        insert_into_dpb(&mut dpb, make_frame(11, 2, 200));

        let irap_discard = FrameInfo {
            b_keyframe: true,
            b_no_rasl_output: true,
            b_no_output_of_prior_pics: true,
            ..FrameInfo::default()
        };
        let out1 = dpb_output_and_removal(&mut dpb, &mut ptsdate, &irap_discard);
        assert!(out1.is_none());
        assert_eq!(dpb.i_size, 0);
        assert_eq!(*released.borrow(), vec![10, 11]);

        released.borrow_mut().clear();

        // Case 2: b_no_output_of_prior_pics = false -> drops non-needed slots, outputs needed ones
        let mut non_needed = make_frame(20, 0, 300);
        non_needed.b_output_needed = false;
        insert_into_dpb(&mut dpb, non_needed);
        insert_into_dpb(&mut dpb, make_frame(21, 2, 400));

        let irap_keep = FrameInfo {
            b_keyframe: true,
            b_no_rasl_output: true,
            b_no_output_of_prior_pics: false,
            ..FrameInfo::default()
        };
        let out2 = Picture::into_vec(dpb_output_and_removal(&mut dpb, &mut ptsdate, &irap_keep));
        assert_eq!(*released.borrow(), vec![20]);
        assert_eq!(out2.iter().map(|p| p.id).collect::<Vec<_>>(), vec![21]);
        assert_eq!(dpb.i_size, 0);
    }

    #[test]
    fn test_field_per_buffer_accounting_and_remove_at() {
        let released = Rc::new(RefCell::new(Vec::<u64>::new()));
        let released_clone = Rc::clone(&released);

        let mut dpb = Dpb::new();
        dpb.i_fields_per_buffer = 2;
        dpb.set_release_callback(move |pic| {
            released_clone.borrow_mut().push(pic.id);
        });

        let mut field1 = make_frame(1, 0, 100);
        field1.b_field = true;
        insert_into_dpb(&mut dpb, field1);
        assert_eq!(dpb.i_stored_fields, 1);
        assert_eq!(dpb.i_size, 1);

        let mut field2 = make_frame(2, 1, 120);
        field2.b_field = true;
        insert_into_dpb(&mut dpb, field2);
        assert_eq!(dpb.i_stored_fields, 2);
        assert_eq!(dpb.i_size, 1);

        let frame3 = make_frame(3, 2, 140);
        insert_into_dpb(&mut dpb, frame3);
        assert_eq!(dpb.i_stored_fields, 4);
        assert_eq!(dpb.i_size, 2);

        // Remove middle slot (field2)
        assert!(dpb.remove_at(1));
        assert!(!dpb.remove_at(5));
        assert_eq!(*released.borrow(), vec![2]);
        assert_eq!(dpb.i_stored_fields, 3);
        assert_eq!(dpb.i_size, 2);
        assert_eq!(dpb.i_need_output_size, 2);
    }
}
