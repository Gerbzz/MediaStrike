//! Decoder picture output pacing (DPB) definitions and state machine.
//!
//! Pure-Rust port of `videolan/vlc` `modules/codec/videotoolbox/dpb.h`
//! (and its paired DPB pacing contract).
//!
//! Upstream copyright & license:
//! Copyright © 2015-2023 VideoLabs, VideoLAN and VLC authors.
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

/// Maximum number of picture buffers tracked by the VideoToolbox DPB (`DPB_MAX_PICS`).
pub const DPB_MAX_PICS: u8 = 16;

/// Mastering display color volume metadata (`frame_info_t::mastering`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameMastering {
    /// Display primaries as `[rx, ry, gx, gy, bx, by]`.
    pub primaries: [u16; 6],
    /// White point chromaticity coordinates `[wx, wy]`.
    pub white_point: [u16; 2],
    /// Maximum display mastering luminance.
    pub max_luminance: u32,
    /// Minimum display mastering luminance.
    pub min_luminance: u32,
}

/// Content light level metadata (`frame_info_t::lighting`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameLighting {
    /// Maximum Content Light Level (`MaxCLL`).
    pub max_cll: u16,
    /// Maximum Frame-Average Light Level (`MaxFALL`).
    pub max_fall: u16,
}

/// Output picture handle tracked in the DPB (mirrors `picture_t` fields used by DPB).
#[derive(Debug, Clone, PartialEq)]
pub struct DpbPicture {
    /// Display timestamp assigned to the picture (`picture_t::date`).
    pub date: VlcTick,
    /// Underlying frame payload/timestamps.
    pub frame: VlcFrame,
}

impl Default for DpbPicture {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            frame: VlcFrame::new(Vec::new()),
        }
    }
}

impl DpbPicture {
    /// Creates a new `DpbPicture` with an invalid display date and empty frame payload.
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            frame: VlcFrame::new(data),
        }
    }

    /// Wraps an existing `VlcFrame` with a display timestamp.
    pub fn with_date(frame: VlcFrame, date: VlcTick) -> Self {
        Self { date, frame }
    }
}

/// Rational clock interpolator for PTS pacing (mirrors VLC `date_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DpbDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for DpbDate {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: 0,
            divider_den: 1,
            remainder: 0,
        }
    }
}

impl DpbDate {
    /// Creates an initialized `DpbDate` with the given rate (`num / den` ticks per second).
    pub fn new(divider_num: u32, divider_den: u32) -> Self {
        let mut d = Self::default();
        d.init(divider_num, divider_den);
        d
    }

    /// Initializes the divider ratio and resets the fractional remainder (`date_Init`).
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.divider_num = divider_num;
        self.divider_den = divider_den;
        self.remainder = 0;
    }

    /// Sets the current timestamp and clears the fractional remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Returns the configured field rate as a `VlcRational`.
    pub const fn field_rate(&self) -> VlcRational {
        VlcRational::new(self.divider_num, self.divider_den)
    }

    /// Advances the timestamp by `nb_samples` units using Bresenham remainder tracking (`date_Increment`).
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.divider_num == 0 || self.date == VLC_TICK_INVALID {
            return self.date;
        }
        let num = u128::from(self.divider_num);
        let dividend = u128::from(nb_samples)
            .saturating_mul(CLOCK_FREQ as u128)
            .saturating_mul(u128::from(self.divider_den));
        let quot = (dividend / num) as i64;
        let rem = (dividend % num) as u32;

        self.date = self.date.saturating_add(quot);
        let sum_rem = u64::from(self.remainder) + u64::from(rem);
        if sum_rem >= u64::from(self.divider_num) {
            self.date = self.date.saturating_add(1);
            self.remainder = (sum_rem - u64::from(self.divider_num)) as u32;
        } else {
            self.remainder = sum_rem as u32;
        }

        self.date
    }
}

/// Per-picture metadata stored in the decoded picture buffer (`frame_info_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct FrameInfo {
    pub picture: Option<DpbPicture>,
    pub poc: i32,
    pub foc: i32,
    pub pts: VlcTick,
    pub dts: VlcTick,
    pub field_rate_num: u32,
    pub field_rate_den: u32,
    pub flush: bool,
    pub eos: bool,
    pub keyframe: bool,
    pub leading: bool,
    pub field: bool,
    pub progressive: bool,
    pub top_field_first: bool,
    pub output_needed: bool,
    pub no_output_of_prior_pics: bool,
    pub no_rasl_output: bool,
    pub num_ts: u8,
    pub max_pics_buffering: u8,
    pub max_num_reorder: u8,
    pub max_latency_pics: u8,
    pub latency: u8,
    pub length: u32,
    pub mastering: FrameMastering,
    pub lighting: FrameLighting,
}

impl Default for FrameInfo {
    fn default() -> Self {
        Self {
            picture: None,
            poc: 0,
            foc: 0,
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
            field_rate_num: 0,
            field_rate_den: 1,
            flush: false,
            eos: false,
            keyframe: false,
            leading: false,
            field: false,
            progressive: true,
            top_field_first: false,
            output_needed: false,
            no_output_of_prior_pics: false,
            no_rasl_output: false,
            num_ts: 2,
            max_pics_buffering: DPB_MAX_PICS,
            max_num_reorder: 0,
            max_latency_pics: 0,
            latency: 0,
            length: 0,
            mastering: FrameMastering::default(),
            lighting: FrameLighting::default(),
        }
    }
}

/// Callback invoked when a picture still attached to a removed DPB slot is released (`pf_release`).
pub type PictureReleaseFn = Box<dyn FnMut(DpbPicture)>;

/// Decoded Picture Buffer state machine for output reordering and pacing (`struct dpb_s`).
pub struct Dpb {
    pub entries: VecDeque<FrameInfo>,
    /// Number of virtual buffers used (depends on `fields_per_buffer`).
    pub size: u8,
    pub stored_fields: u8,
    pub need_output_size: u8,
    pub max_pics: u8,
    /// Stores 2 fields or 1 field/frame per buffer.
    pub fields_per_buffer: u8,
    pub strict_reorder: bool,
    pub invalid_pic_reorder_max: bool,
    pub poc_based_reorder: bool,
    pub release_fn: Option<PictureReleaseFn>,
}

impl fmt::Debug for Dpb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dpb")
            .field("entries_len", &self.entries.len())
            .field("size", &self.size)
            .field("stored_fields", &self.stored_fields)
            .field("need_output_size", &self.need_output_size)
            .field("max_pics", &self.max_pics)
            .field("fields_per_buffer", &self.fields_per_buffer)
            .field("strict_reorder", &self.strict_reorder)
            .field("invalid_pic_reorder_max", &self.invalid_pic_reorder_max)
            .field("poc_based_reorder", &self.poc_based_reorder)
            .field("has_release_fn", &self.release_fn.is_some())
            .finish()
    }
}

impl Default for Dpb {
    fn default() -> Self {
        Self {
            entries: VecDeque::with_capacity(usize::from(DPB_MAX_PICS)),
            size: 0,
            stored_fields: 0,
            need_output_size: 0,
            max_pics: DPB_MAX_PICS,
            fields_per_buffer: 2,
            strict_reorder: false,
            invalid_pic_reorder_max: false,
            poc_based_reorder: true,
            release_fn: None,
        }
    }
}

impl Dpb {
    /// Creates a new `Dpb` configured with buffer limits and reordering mode.
    pub fn new(max_pics: u8, fields_per_buffer: u8, poc_based_reorder: bool) -> Self {
        Self {
            entries: VecDeque::with_capacity(usize::from(max_pics.max(1))),
            max_pics,
            fields_per_buffer,
            poc_based_reorder,
            ..Self::default()
        }
    }

    /// Attaches a picture release callback (`pf_release`).
    pub fn with_release_fn(mut self, release_fn: PictureReleaseFn) -> Self {
        self.release_fn = Some(release_fn);
        self
    }

    /// Validates `Dpb` configuration and internal invariants.
    pub fn validate(&self) -> VlcResult<()> {
        if self.fields_per_buffer != 1 && self.fields_per_buffer != 2 {
            return Err(VlcError::InvalidArg(format!(
                "fields_per_buffer must be 1 or 2, got {}",
                self.fields_per_buffer
            )));
        }
        if self.need_output_size > self.stored_fields {
            return Err(VlcError::Generic(format!(
                "need_output_size ({}) exceeds stored_fields ({})",
                self.need_output_size, self.stored_fields
            )));
        }
        Ok(())
    }

    fn release_picture(&mut self, pic: DpbPicture) {
        if let Some(ref mut cb) = self.release_fn {
            cb(pic);
        }
    }

    fn recompute_size_on_insert(&mut self) {
        if self.fields_per_buffer == 2 {
            self.size = self.stored_fields.div_ceil(2);
        } else {
            self.size = self.size.saturating_add(1);
        }
    }

    fn recompute_size_on_remove(&mut self) {
        if self.fields_per_buffer == 2 {
            self.size = self.stored_fields.div_ceil(2);
        } else {
            self.size = self.size.saturating_sub(1);
        }
    }

    /// Inserts `info` into the DPB in FOC (`poc_based_reorder`) or PTS order (`InsertIntoDPB`).
    pub fn insert(&mut self, info: FrameInfo) {
        let insert_idx = self
            .entries
            .iter()
            .position(|existing| {
                if self.poc_based_reorder {
                    existing.foc > info.foc
                } else {
                    existing.pts >= info.pts
                }
            })
            .unwrap_or(self.entries.len());

        let field_count: u8 = if info.field { 1 } else { 2 };
        self.stored_fields = self.stored_fields.saturating_add(field_count);
        self.recompute_size_on_insert();
        if info.output_needed {
            self.need_output_size = self.need_output_size.saturating_add(1);
        }
        self.entries.insert(insert_idx, info);
    }

    /// Removes the slot at `index`, updating counters and releasing any attached picture (`RemoveDPBSlot`).
    pub fn remove_slot(&mut self, index: usize) -> bool {
        let Some(info) = self.entries.remove(index) else {
            return false;
        };

        let field_count: u8 = if info.field { 1 } else { 2 };
        self.stored_fields = self.stored_fields.saturating_sub(field_count);
        self.recompute_size_on_remove();

        if info.output_needed {
            self.need_output_size = self.need_output_size.saturating_sub(1);
        }
        if let Some(pic) = info.picture {
            self.release_picture(pic);
        }
        true
    }

    fn reduce_size(&mut self) {
        self.remove_slot(0);
    }

    /// Outputs and detaches the picture from the slot at `index`, updating `pts_date` (`DPBOutputFrame`).
    pub fn output_frame(&mut self, pts_date: &mut DpbDate, index: usize) -> Option<DpbPicture> {
        let info = self.entries.get_mut(index)?;

        // Asynchronous fallback time init
        if pts_date.get() == VLC_TICK_INVALID {
            let init_tick = if info.pts != VLC_TICK_INVALID {
                info.pts
            } else {
                info.dts
            };
            pts_date.set(init_tick);
        }

        // Compute time from output if missing
        if info.pts == VLC_TICK_INVALID {
            info.pts = pts_date.get();
        } else {
            pts_date.set(info.pts);
        }

        // Update frame rate (used on interpolation)
        if info.field_rate_num != pts_date.divider_num || info.field_rate_den != pts_date.divider_den {
            pts_date.init(info.field_rate_num, info.field_rate_den);
            pts_date.set(info.pts);
        }

        // Set next picture time, in case it is missing
        if info.length != 0 {
            pts_date.set(info.pts.saturating_add(i64::from(info.length)));
        } else {
            pts_date.increment(u32::from(info.num_ts));
        }

        // Extract attached picture to output
        let mut output = info.picture.take();
        if let Some(ref mut pic) = output {
            if pic.date == VLC_TICK_INVALID {
                pic.date = info.pts;
            }
        }

        if info.output_needed {
            self.need_output_size = self.need_output_size.saturating_sub(1);
            info.output_needed = false;
        }

        output
    }

    /// Drains all entries currently in the DPB in output order (`EmptyDPB`).
    pub fn empty(&mut self, pts_date: &mut DpbDate) -> Vec<DpbPicture> {
        let mut output = Vec::new();
        while self.size > 0 && !self.entries.is_empty() {
            if let Some(pic) = self.output_frame(pts_date, 0) {
                output.push(pic);
            }
            self.reduce_size();
        }
        output
    }

    fn bump(&mut self, pts_date: &mut DpbDate, info: &FrameInfo) -> Vec<DpbPicture> {
        let mut output = Vec::new();
        while self.stored_fields > 0 && !self.entries.is_empty() {
            let mut should_output = false;

            if info.flush && self.stored_fields > 0 {
                should_output = true;
            } else if self.size >= info.max_pics_buffering {
                should_output = true;
            } else if info.max_num_reorder > 0 && self.need_output_size > info.max_num_reorder {
                should_output = true;
            } else if info.max_latency_pics > 0 && self.need_output_size > 0 {
                for entry in &self.entries {
                    if entry.output_needed && entry.latency >= info.max_latency_pics {
                        should_output = true;
                        break;
                    }
                }
            }

            if !should_output {
                break;
            }

            if let Some(pic) = self.output_frame(pts_date, 0) {
                output.push(pic);
            }
            self.reduce_size();
        }
        output
    }

    /// Runs C.5.2.3 latency tracking and DPB output/removal for an incoming frame (`DPBOutputAndRemoval`).
    pub fn output_and_removal(
        &mut self,
        pts_date: &mut DpbDate,
        info: &FrameInfo,
    ) -> Vec<DpbPicture> {
        // C 5.2.3 Additional Bumping
        if info.output_needed {
            for entry in &mut self.entries {
                if entry.output_needed && entry.foc > info.foc {
                    entry.latency = entry.latency.saturating_add(1);
                }
            }
        }

        // IRAP picture with NoRaslOutputFlag
        if info.no_rasl_output && info.keyframe {
            if info.no_output_of_prior_pics {
                // Discard everything and release output pictures
                let discarded = self.empty(pts_date);
                for pic in discarded {
                    self.release_picture(pic);
                }
            } else {
                // Clean-up only non-needed entries
                let mut idx = 0;
                while idx < self.entries.len() {
                    if !self.entries[idx].output_needed {
                        self.remove_slot(idx);
                    } else {
                        idx += 1;
                    }
                }
            }

            // Output remaining C.5.2.2 2. al.2
            self.empty(pts_date)
        } else {
            // Regular bump process
            self.bump(pts_date, info)
        }
    }
}

/// Inserts `info` into `dpb` (`InsertIntoDPB`).
pub fn insert_into_dpb(dpb: &mut Dpb, info: FrameInfo) {
    dpb.insert(info);
}

/// Removes the slot at `index` from `dpb` (`RemoveDPBSlot`).
pub fn remove_dpb_slot(dpb: &mut Dpb, index: usize) -> bool {
    dpb.remove_slot(index)
}

/// Drains and returns all pictures from `dpb` (`EmptyDPB`).
pub fn empty_dpb(dpb: &mut Dpb, pts_date: &mut DpbDate) -> Vec<DpbPicture> {
    dpb.empty(pts_date)
}

/// Outputs the picture at `index` from `dpb`, updating `pts_date` (`DPBOutputFrame`).
pub fn dpb_output_frame(dpb: &mut Dpb, pts_date: &mut DpbDate, index: usize) -> Option<DpbPicture> {
    dpb.output_frame(pts_date, index)
}

/// Performs DPB output and removal before inserting `info` (`DPBOutputAndRemoval`).
pub fn dpb_output_and_removal(
    dpb: &mut Dpb,
    pts_date: &mut DpbDate,
    info: &FrameInfo,
) -> Vec<DpbPicture> {
    dpb.output_and_removal(pts_date, info)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn make_frame(foc: i32, pts: VlcTick, dts: VlcTick, tag: u8) -> FrameInfo {
        FrameInfo {
            picture: Some(DpbPicture::new(vec![tag])),
            poc: foc,
            foc,
            pts,
            dts,
            field_rate_num: 60_000,
            field_rate_den: 1001,
            output_needed: true,
            num_ts: 2,
            max_pics_buffering: 4,
            max_num_reorder: 2,
            ..FrameInfo::default()
        }
    }

    #[test]
    fn test_constants_and_date_bresenham() {
        assert_eq!(DPB_MAX_PICS, 16);
        let dpb = Dpb::default();
        assert_eq!(dpb.max_pics, DPB_MAX_PICS);
        assert_eq!(dpb.fields_per_buffer, 2);
        assert!(dpb.validate().is_ok());

        // 2 fields at 60000/1001 Hz = 1 frame at 29.97 fps (~33366.666... us)
        let mut date = DpbDate::new(60_000, 1001);
        date.set(VLC_TICK_0);
        let t1 = date.increment(2);
        let t2 = date.increment(2);
        let t3 = date.increment(2);
        assert_eq!(t1 - VLC_TICK_0, 33_366);
        assert_eq!(t2 - t1, 33_367);
        assert_eq!(t3 - t2, 33_367);
        assert_eq!(t3 - VLC_TICK_0, 100_100);
        assert_eq!(date.field_rate(), VlcRational::new(60_000, 1001));
    }

    #[test]
    fn test_insert_ordering_poc_and_pts() {
        let mut dpb = Dpb::new(DPB_MAX_PICS, 2, true);
        insert_into_dpb(&mut dpb, make_frame(4, vlc_tick_from_ms(40), VLC_TICK_0, 4));
        insert_into_dpb(&mut dpb, make_frame(1, vlc_tick_from_ms(10), VLC_TICK_0, 1));
        insert_into_dpb(&mut dpb, make_frame(3, vlc_tick_from_ms(30), VLC_TICK_0, 3));
        insert_into_dpb(&mut dpb, make_frame(2, vlc_tick_from_ms(20), VLC_TICK_0, 2));

        let focs: Vec<i32> = dpb.entries.iter().map(|e| e.foc).collect();
        assert_eq!(focs, vec![1, 2, 3, 4]);
        assert_eq!(dpb.stored_fields, 8);
        assert_eq!(dpb.size, 4);
        assert_eq!(dpb.need_output_size, 4);

        let mut pts_dpb = Dpb::new(DPB_MAX_PICS, 1, false);
        let mut f_a = make_frame(10, vlc_tick_from_ms(200), VLC_TICK_0, 10);
        f_a.field = true;
        let mut f_b = make_frame(20, vlc_tick_from_ms(100), VLC_TICK_0, 20);
        f_b.field = true;
        insert_into_dpb(&mut pts_dpb, f_a);
        insert_into_dpb(&mut pts_dpb, f_b);

        let ptss: Vec<VlcTick> = pts_dpb.entries.iter().map(|e| e.pts).collect();
        assert_eq!(ptss, vec![vlc_tick_from_ms(100), vlc_tick_from_ms(200)]);
        assert_eq!(pts_dpb.stored_fields, 2);
        assert_eq!(pts_dpb.size, 2);
    }

    #[test]
    fn test_remove_slot_and_release_callback() {
        let released: Rc<RefCell<Vec<u8>>> = Rc::new(RefCell::new(Vec::new()));
        let released_clone = Rc::clone(&released);

        let mut dpb = Dpb::new(DPB_MAX_PICS, 2, true)
            .with_release_fn(Box::new(move |pic| {
                if let Some(&b) = pic.frame.data.first() {
                    released_clone.borrow_mut().push(b);
                }
            }));

        insert_into_dpb(&mut dpb, make_frame(1, vlc_tick_from_ms(10), VLC_TICK_0, 11));
        insert_into_dpb(&mut dpb, make_frame(2, vlc_tick_from_ms(20), VLC_TICK_0, 22));

        assert!(remove_dpb_slot(&mut dpb, 0));
        assert!(!remove_dpb_slot(&mut dpb, 5));
        assert_eq!(*released.borrow(), vec![11]);
        assert_eq!(dpb.stored_fields, 2);
        assert_eq!(dpb.size, 1);
        assert_eq!(dpb.need_output_size, 1);
    }

    #[test]
    fn test_output_frame_pts_interpolation_and_empty() {
        let mut dpb = Dpb::new(DPB_MAX_PICS, 2, true);
        let mut f1 = make_frame(1, VLC_TICK_INVALID, vlc_tick_from_ms(100), 1);
        f1.field_rate_num = 50;
        f1.field_rate_den = 1;
        f1.num_ts = 2; // 2/50s = 40ms
        let mut f2 = make_frame(2, VLC_TICK_INVALID, vlc_tick_from_ms(120), 2);
        f2.field_rate_num = 50;
        f2.field_rate_den = 1;
        f2.num_ts = 2;

        insert_into_dpb(&mut dpb, f1);
        insert_into_dpb(&mut dpb, f2);

        let mut pts_date = DpbDate::default();
        let pics = empty_dpb(&mut dpb, &mut pts_date);
        assert_eq!(pics.len(), 2);
        assert_eq!(pics[0].date, vlc_tick_from_ms(100));
        assert_eq!(pics[1].date, vlc_tick_from_ms(140));
        assert_eq!(dpb.size, 0);
        assert_eq!(dpb.stored_fields, 0);
        assert_eq!(dpb.need_output_size, 0);
    }

    #[test]
    fn test_output_and_removal_bump_and_irap_rasl() {
        // Regular reorder bump + C.5.2.3 latency increment
        let mut dpb = Dpb::new(DPB_MAX_PICS, 2, true);
        insert_into_dpb(&mut dpb, make_frame(3, vlc_tick_from_ms(30), VLC_TICK_0, 3));
        insert_into_dpb(&mut dpb, make_frame(1, vlc_tick_from_ms(10), VLC_TICK_0, 1));
        insert_into_dpb(&mut dpb, make_frame(2, vlc_tick_from_ms(20), VLC_TICK_0, 2));

        let mut incoming = make_frame(0, vlc_tick_from_ms(0), VLC_TICK_0, 0);
        incoming.max_pics_buffering = 6;
        incoming.max_num_reorder = 2;

        let mut pts_date = DpbDate::default();
        let bumped = dpb_output_and_removal(&mut dpb, &mut pts_date, &incoming);
        assert_eq!(bumped.len(), 1);
        assert_eq!(bumped[0].frame.data, vec![1]);
        // Remaining entries (foc 2, 3) had foc > 0 so their latency incremented
        assert_eq!(dpb.entries[0].latency, 1);
        assert_eq!(dpb.entries[1].latency, 1);

        // IRAP with no_rasl_output & no_output_of_prior_pics discards and releases remaining slots
        let released: Rc<RefCell<Vec<u8>>> = Rc::new(RefCell::new(Vec::new()));
        let released_clone = Rc::clone(&released);
        dpb.release_fn = Some(Box::new(move |pic| {
            if let Some(&b) = pic.frame.data.first() {
                released_clone.borrow_mut().push(b);
            }
        }));

        let irap = FrameInfo {
            keyframe: true,
            no_rasl_output: true,
            no_output_of_prior_pics: true,
            ..FrameInfo::default()
        };
        let out = dpb_output_and_removal(&mut dpb, &mut pts_date, &irap);
        assert!(out.is_empty());
        assert_eq!(*released.borrow(), vec![2, 3]);
        assert_eq!(dpb.size, 0);
    }
}
