//! Pure-Rust port of `videolan/vlc` `modules/codec/videotoolbox/dpb_test.c`.
//!
//! Upstream provenance:
//! - File: `modules/codec/videotoolbox/dpb_test.c` (VideoToolbox DPB unit test suite)
//! - Copyright © 2023 VideoLabs, VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module provides a 100% self-contained, safe pure-Rust port of the
//! VideoToolbox Decoded Picture Buffer (DPB) test harness (`CheckDPBWithFramesTest`
//! and `CheckDPBWithFieldsTest`) along with the minimal self-contained DPB
//! pacing/reordering engine required to execute the full test suite deterministically.

use std::fmt;

use crate::prelude::{CLOCK_FREQ, VLC_TICK_0, VLC_TICK_INVALID, VlcTick};

/// Maximum number of picture slots in a VideoToolbox DPB (`DPB_MAX_PICS`).
pub const DPB_MAX_PICS: usize = 16;

/// Minimal VLC `date_t` timestamp accumulator used by DPB pacing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DpbDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl DpbDate {
    /// Initializes a `DpbDate` with a rational field/frame rate (`date_Init`).
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = divider_num;
        self.divider_den = divider_den;
        self.remainder = 0;
    }

    /// Sets the current tick value and clears the remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current tick value (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the date by `count` ticks of the configured rational rate (`date_Increment`).
    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let num = self.divider_num as i128;
        let den = self.divider_den as i128;
        let total = (count as i128) * (CLOCK_FREQ as i128) * den + (self.remainder as i128);
        let delta = total / num;
        let rem = total % num;
        self.date = self.date.saturating_add(delta as VlcTick);
        self.remainder = rem as u32;
        self.date
    }
}

/// Picture stub tracked by the DPB test harness (mirrors `picture_t` with `p_sys` POC tag).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DpbPicture {
    pub sys_poc: i32,
    pub date: VlcTick,
}

impl DpbPicture {
    /// Creates a new picture tagged with `poc` and invalid date.
    pub const fn new(poc: i32) -> Self {
        Self {
            sys_poc: poc,
            date: VLC_TICK_INVALID,
        }
    }
}

/// Mastering display color volume metadata (`frame_info_t::mastering`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MasteringDisplayMetadata {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

/// Content light level metadata (`frame_info_t::lighting`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ContentLightLevel {
    pub max_cll: u16,
    pub max_fall: u16,
}

/// DPB slot metadata for a decoded frame or field (mirrors `frame_info_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameInfo {
    pub picture: Option<DpbPicture>,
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
    pub mastering: MasteringDisplayMetadata,
    pub lighting: ContentLightLevel,
}

impl Default for FrameInfo {
    fn default() -> Self {
        Self {
            picture: None,
            i_poc: 0,
            i_foc: 0,
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
            field_rate_num: 0,
            field_rate_den: 0,
            b_flush: false,
            b_eos: false,
            b_keyframe: false,
            b_leading: false,
            b_field: false,
            b_progressive: false,
            b_top_field_first: false,
            b_output_needed: false,
            b_no_output_of_prior_pics: false,
            b_no_rasl_output: false,
            i_num_ts: 0,
            i_max_pics_buffering: 0,
            i_max_num_reorder: 0,
            i_max_latency_pics: 0,
            i_latency: 0,
            i_length: 0,
            mastering: MasteringDisplayMetadata::default(),
            lighting: ContentLightLevel::default(),
        }
    }
}

/// Picture release callback signature (mirrors `void (*pf_release)(picture_t *)`).
pub type PictureReleaseFn = fn(DpbPicture);

/// Default picture release handler matching `pic_release` in `dpb_test.c`.
pub fn pic_release(pic: DpbPicture) {
    drop(pic);
}

/// Attaches a newly allocated picture tagged with `poc` to `info` (`withpic`).
pub fn with_pic(mut info: FrameInfo, poc: i32) -> FrameInfo {
    info.picture = Some(DpbPicture::new(poc));
    info
}

/// Clones `ref_info` without its attached picture, or creates a zeroed `FrameInfo` (`infocopy`).
pub fn info_copy(ref_info: Option<&FrameInfo>) -> FrameInfo {
    match ref_info {
        Some(src) => {
            let mut copy = src.clone();
            copy.picture = None;
            copy
        }
        None => FrameInfo::default(),
    }
}

/// Decoded Picture Buffer state machine (mirrors `struct dpb_s`).
#[derive(Clone)]
pub struct Dpb {
    pub entries: Vec<FrameInfo>,
    pub i_size: u8,
    pub i_stored_fields: u8,
    pub i_need_output_size: u8,
    pub i_max_pics: u8,
    pub i_fields_per_buffer: u8,
    pub b_strict_reorder: bool,
    pub b_invalid_pic_reorder_max: bool,
    pub b_poc_based_reorder: bool,
    pub pf_release: Option<PictureReleaseFn>,
    pub released_pocs: Vec<i32>,
}

impl Default for Dpb {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            i_size: 0,
            i_stored_fields: 0,
            i_need_output_size: 0,
            i_max_pics: 0,
            i_fields_per_buffer: 0,
            b_strict_reorder: false,
            b_invalid_pic_reorder_max: false,
            b_poc_based_reorder: false,
            pf_release: None,
            released_pocs: Vec::new(),
        }
    }
}

impl fmt::Debug for Dpb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Dpb")
            .field("entries_len", &self.entries.len())
            .field("i_size", &self.i_size)
            .field("i_stored_fields", &self.i_stored_fields)
            .field("i_need_output_size", &self.i_need_output_size)
            .field("i_max_pics", &self.i_max_pics)
            .field("i_fields_per_buffer", &self.i_fields_per_buffer)
            .field("b_strict_reorder", &self.b_strict_reorder)
            .field("b_invalid_pic_reorder_max", &self.b_invalid_pic_reorder_max)
            .field("b_poc_based_reorder", &self.b_poc_based_reorder)
            .field("has_release_fn", &self.pf_release.is_some())
            .field("released_pocs", &self.released_pocs)
            .finish()
    }
}

impl Dpb {
    /// Creates a zero-initialized `Dpb`.
    pub fn new() -> Self {
        Self::default()
    }

    fn release_picture(&mut self, pic: DpbPicture) {
        self.released_pocs.push(pic.sys_poc);
        if let Some(release_fn) = self.pf_release {
            release_fn(pic);
        }
    }

    /// Inserts `info` into the DPB sorted by `i_foc` or `pts` (`InsertIntoDPB`).
    pub fn insert_into_dpb(&mut self, info: FrameInfo) {
        let mut insert_idx = self.entries.len();
        for (idx, existing) in self.entries.iter().enumerate() {
            let should_insert = if self.b_poc_based_reorder {
                existing.i_foc > info.i_foc
            } else {
                existing.pts >= info.pts
            };
            if should_insert {
                insert_idx = idx;
                break;
            }
        }

        self.i_stored_fields = self
            .i_stored_fields
            .saturating_add(if info.b_field { 1 } else { 2 });
        if self.i_fields_per_buffer == 2 {
            self.i_size = self.i_stored_fields.div_ceil(2);
        } else {
            self.i_size = self.i_size.saturating_add(1);
        }
        if info.b_output_needed {
            self.i_need_output_size = self.i_need_output_size.saturating_add(1);
        }
        assert!(self.i_need_output_size <= self.i_stored_fields);

        self.entries.insert(insert_idx, info);
    }

    /// Removes the slot at `idx`, updating counters and releasing any remaining picture (`RemoveDPBSlot`).
    pub fn remove_dpb_slot(&mut self, idx: usize) {
        assert!(self.i_stored_fields >= self.i_need_output_size);
        if idx >= self.entries.len() {
            return;
        }

        let mut removed = self.entries.remove(idx);
        let field_count = if removed.b_field { 1 } else { 2 };
        assert!(self.i_stored_fields >= field_count);
        self.i_stored_fields -= field_count;
        if self.i_fields_per_buffer == 2 {
            self.i_size = self.i_stored_fields.div_ceil(2);
        } else {
            assert!(self.i_size > 0);
            self.i_size -= 1;
        }

        if removed.b_output_needed {
            assert!(self.i_need_output_size > 0);
            self.i_need_output_size -= 1;
        }

        if let Some(pic) = removed.picture.take() {
            self.release_picture(pic);
        }
    }

    fn reduce_dpb_size(&mut self) {
        self.remove_dpb_slot(0);
    }

    /// Detaches and timestamps the picture at `idx` (`DPBOutputFrame`).
    pub fn dpb_output_frame(&mut self, ptsdate: &mut DpbDate, idx: usize) -> Option<DpbPicture> {
        if idx >= self.entries.len() {
            return None;
        }

        if ptsdate.get() == VLC_TICK_INVALID {
            let fallback = if self.entries[idx].pts != VLC_TICK_INVALID {
                self.entries[idx].pts
            } else {
                self.entries[idx].dts
            };
            ptsdate.set(fallback);
        }

        if self.entries[idx].pts == VLC_TICK_INVALID {
            self.entries[idx].pts = ptsdate.get();
        } else {
            ptsdate.set(self.entries[idx].pts);
        }

        let field_rate_num = self.entries[idx].field_rate_num;
        let field_rate_den = self.entries[idx].field_rate_den;
        let entry_pts = self.entries[idx].pts;
        if field_rate_num != ptsdate.divider_num || field_rate_den != ptsdate.divider_den {
            ptsdate.init(field_rate_num, field_rate_den);
            ptsdate.set(entry_pts);
        }

        if self.entries[idx].i_length != 0 {
            ptsdate.set(entry_pts.saturating_add(self.entries[idx].i_length as VlcTick));
        } else {
            let num_ts = self.entries[idx].i_num_ts;
            ptsdate.increment(num_ts as u32);
        }

        let mut output = self.entries[idx].picture.take();
        if let Some(pic) = output.as_mut() {
            if pic.date == VLC_TICK_INVALID {
                pic.date = entry_pts;
            }
        }

        if self.entries[idx].b_output_needed {
            assert!(self.i_need_output_size > 0);
            self.i_need_output_size -= 1;
            self.entries[idx].b_output_needed = false;
        }
        assert!(self.i_need_output_size <= self.i_stored_fields);

        output
    }

    fn bump_dpb(&mut self, ptsdate: &mut DpbDate, info: &FrameInfo) -> Vec<DpbPicture> {
        let mut output = Vec::new();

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
                for entry in &self.entries {
                    if entry.b_output_needed && entry.i_latency >= info.i_max_latency_pics {
                        should_output = true;
                        break;
                    }
                }
            }

            if !should_output {
                break;
            }

            if let Some(pic) = self.dpb_output_frame(ptsdate, 0) {
                output.push(pic);
            }
            self.reduce_dpb_size();
        }

        output
    }

    /// Drains all pictures remaining in the DPB (`EmptyDPB`).
    pub fn empty_dpb(&mut self, ptsdate: &mut DpbDate) -> Vec<DpbPicture> {
        let mut output = Vec::new();
        while self.i_size > 0 {
            if let Some(pic) = self.dpb_output_frame(ptsdate, 0) {
                output.push(pic);
            }
            self.reduce_dpb_size();
        }
        output
    }

    /// Updates latencies and bumps/drains pictures prior to inserting `info` (`DPBOutputAndRemoval`).
    pub fn dpb_output_and_removal(
        &mut self,
        ptsdate: &mut DpbDate,
        info: &FrameInfo,
    ) -> Vec<DpbPicture> {
        if info.b_output_needed {
            for entry in &mut self.entries {
                if entry.b_output_needed && entry.i_foc > info.i_foc {
                    entry.i_latency = entry.i_latency.saturating_add(1);
                }
            }
        }

        if info.b_no_rasl_output && info.b_keyframe {
            if info.b_no_output_of_prior_pics {
                let discarded = self.empty_dpb(ptsdate);
                for pic in discarded {
                    self.release_picture(pic);
                }
            } else {
                let mut idx = 0;
                while idx < self.entries.len() {
                    if !self.entries[idx].b_output_needed {
                        self.remove_dpb_slot(idx);
                    } else {
                        idx += 1;
                    }
                }
            }

            self.empty_dpb(ptsdate)
        } else {
            self.bump_dpb(ptsdate, info)
        }
    }
}

/// Verifies that `output` contains the exact sequence of `expected_pocs` (`VaCheckOutput`).
pub fn check_output_list(output: Vec<DpbPicture>, expected_pocs: &[i32]) {
    let actual_pocs: Vec<i32> = output.iter().map(|pic| pic.sys_poc).collect();
    assert_eq!(
        actual_pocs.as_slice(),
        expected_pocs,
        "DPB output POC sequence mismatch: got {:?}, expected {:?}",
        actual_pocs,
        expected_pocs
    );
}

/// Drains the DPB and asserts the exact sequence of output POCs (`CheckDrain`).
pub fn check_drain(dpb: &mut Dpb, ptsdate: &mut DpbDate, expected_pocs: &[i32]) {
    let output = dpb.empty_dpb(ptsdate);
    check_output_list(output, expected_pocs);
}

/// Runs `DPBOutputAndRemoval`, asserts `dpb.i_size < DPB_MAX_PICS`, verifies output POCs,
/// and inserts `info` into the DPB (`CheckOutput`).
pub fn check_output(
    dpb: &mut Dpb,
    ptsdate: &mut DpbDate,
    info: FrameInfo,
    expected_pocs: &[i32],
) {
    let output = dpb.dpb_output_and_removal(ptsdate, &info);
    assert!((dpb.i_size as usize) < DPB_MAX_PICS);
    check_output_list(output, expected_pocs);
    dpb.insert_into_dpb(info);
}

fn prepare_step(info: &mut FrameInfo, foc: i32) {
    info.i_foc = foc;
    info.i_poc = foc & !1;
    info.b_flush = foc == 0;
}

/// Executes the frame-based DPB reordering, depth reduction, RASL/IRAP, and latency tests
/// (`CheckDPBWithFramesTest`).
pub fn check_dpb_with_frames_test() {
    let mut dpb = Dpb::new();
    dpb.b_strict_reorder = true;
    dpb.b_poc_based_reorder = true;
    dpb.i_fields_per_buffer = 2;
    dpb.pf_release = Some(pic_release);

    let mut info = FrameInfo {
        field_rate_num: 30000,
        field_rate_den: 1000,
        b_progressive: true,
        b_output_needed: true,
        b_top_field_first: true,
        i_num_ts: 2,
        i_max_pics_buffering: 4,
        i_max_num_reorder: 0,
        i_max_latency_pics: 0,
        i_latency: 0,
        ..FrameInfo::default()
    };

    let mut pts = DpbDate::default();
    pts.init(info.field_rate_num, info.field_rate_den);
    pts.set(VLC_TICK_0);

    prepare_step(&mut info, 0);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 4);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 2);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 0);
    check_output(
        &mut dpb,
        &mut pts,
        with_pic(info_copy(Some(&info)), info.i_foc),
        &[0, 2, 4],
    );

    prepare_step(&mut info, 8);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 2);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 6);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 4);
    check_output(
        &mut dpb,
        &mut pts,
        with_pic(info_copy(Some(&info)), info.i_foc),
        &[0],
    );

    // depth reduction
    info.i_max_pics_buffering = 2;

    prepare_step(&mut info, 10);
    check_output(
        &mut dpb,
        &mut pts,
        with_pic(info_copy(Some(&info)), info.i_foc),
        &[2, 4, 6],
    );

    prepare_step(&mut info, 0);
    check_output(
        &mut dpb,
        &mut pts,
        with_pic(info_copy(Some(&info)), info.i_foc),
        &[8, 10],
    );
    assert_eq!(dpb.i_size, 1);

    check_drain(&mut dpb, &mut pts, &[0]);
    assert_eq!(dpb.i_size, 0);

    // dual parameters
    info.i_max_pics_buffering = 10;
    info.i_max_num_reorder = 2;

    prepare_step(&mut info, 4);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 2);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 8);
    // dpb.i_size == max_num_reorder before enqueue
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 6);
    // dpb.i_size > max_num_reorder before enqueue
    check_output(
        &mut dpb,
        &mut pts,
        with_pic(info_copy(Some(&info)), info.i_foc),
        &[2],
    );

    // plain drained reorder output, no pre enqueue BUMP
    check_drain(&mut dpb, &mut pts, &[4, 6, 8]);

    // RASL, non-needed slots (trigger on needed output only)
    info.i_max_pics_buffering = 10;

    prepare_step(&mut info, 22);
    info.b_output_needed = false;
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 20);
    info.b_output_needed = true;
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 24);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    assert!(dpb.i_size < info.i_max_pics_buffering);
    assert_eq!(dpb.i_need_output_size, info.i_max_num_reorder);

    prepare_step(&mut info, 26);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 28);
    check_output(
        &mut dpb,
        &mut pts,
        with_pic(info_copy(Some(&info)), info.i_foc),
        &[20],
    );

    check_drain(&mut dpb, &mut pts, &[22, 24, 26, 28]);
    assert_eq!(dpb.i_size, 0);

    // IRAP, RASL, non-needed slots (trigger on needed output only)
    info.i_max_pics_buffering = 10;

    prepare_step(&mut info, 22);
    info.b_output_needed = false;
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 20);
    info.b_output_needed = true;
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 24);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 0);
    check_output(
        &mut dpb,
        &mut pts,
        with_pic(info_copy(Some(&info)), info.i_foc),
        &[20, 22, 24],
    );

    check_drain(&mut dpb, &mut pts, &[0]);
    assert_eq!(dpb.i_size, 0);

    // IRAP, RASL, non-needed slots, NoRaslOutputFlag (trigger on needed output only)
    info.i_max_pics_buffering = 10;

    prepare_step(&mut info, 22);
    info.b_output_needed = false;
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 20);
    info.b_output_needed = true;
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 24);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 0);
    info.b_no_rasl_output = true;
    info.b_keyframe = true;
    check_output(
        &mut dpb,
        &mut pts,
        with_pic(info_copy(Some(&info)), info.i_foc),
        &[20, 24],
    );
    info.b_no_rasl_output = false;
    info.b_keyframe = false;

    check_drain(&mut dpb, &mut pts, &[0]);
    assert_eq!(dpb.i_size, 0);

    // Max latency requirements
    info.i_max_pics_buffering = 10;
    info.i_max_num_reorder = 7;
    info.i_max_latency_pics = 3;
    info.b_output_needed = true;

    prepare_step(&mut info, 10);
    // latency == 0
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 8);
    // latency == 1
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 6);
    // latency == 2
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 2);
    // 10 has latency == 3
    check_output(
        &mut dpb,
        &mut pts,
        with_pic(info_copy(Some(&info)), info.i_foc),
        &[6, 8, 10],
    );

    check_drain(&mut dpb, &mut pts, &[2]);
    assert_eq!(dpb.i_size, 0);
}

/// Executes the field-based and mixed progressive/MBAFF/field DPB tests
/// (`CheckDPBWithFieldsTest`).
pub fn check_dpb_with_fields_test() {
    let mut dpb = Dpb::new();
    dpb.b_strict_reorder = true;
    dpb.b_poc_based_reorder = true;
    dpb.i_fields_per_buffer = 1;

    let mut info = FrameInfo {
        field_rate_num: 30000,
        field_rate_den: 1000,
        b_progressive: true,
        b_top_field_first: true,
        i_num_ts: 1,
        i_max_pics_buffering: 2,
        ..FrameInfo::default()
    };

    // Codec stores 1 field per buffer
    let mut pts = DpbDate::default();
    pts.init(info.field_rate_num, info.field_rate_den);
    pts.set(VLC_TICK_0);

    info.b_field = true;

    prepare_step(&mut info, 0);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 2);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    assert_eq!(dpb.i_stored_fields, 2);
    assert_eq!(dpb.i_size, 2);

    prepare_step(&mut info, 1);
    check_output(
        &mut dpb,
        &mut pts,
        with_pic(info_copy(Some(&info)), info.i_foc),
        &[0],
    );

    check_drain(&mut dpb, &mut pts, &[1, 2]);
    assert_eq!(dpb.i_stored_fields, 0);
    assert_eq!(dpb.i_size, 0);

    // Codec stores 2 fields per buffer
    dpb.i_fields_per_buffer = 2;

    prepare_step(&mut info, 0);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    prepare_step(&mut info, 2);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    assert_eq!(dpb.i_stored_fields, 2);
    assert_eq!(dpb.i_size, 1);

    prepare_step(&mut info, 1);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    assert_eq!(dpb.i_stored_fields, 3);
    assert_eq!(dpb.i_size, 2);

    check_drain(&mut dpb, &mut pts, &[0, 1, 2]);
    assert_eq!(dpb.i_stored_fields, 0);
    assert_eq!(dpb.i_size, 0);

    // progressive/mbaff/field mix for fun 1 field per buffer
    dpb.i_fields_per_buffer = 1;
    info.i_max_pics_buffering = 3;

    info.b_field = false;
    prepare_step(&mut info, 0);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    info.b_field = true;
    prepare_step(&mut info, 3);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    assert_eq!(dpb.i_stored_fields, 3);
    assert_eq!(dpb.i_size, 2);

    prepare_step(&mut info, 2);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    assert_eq!(dpb.i_stored_fields, 4);
    assert_eq!(dpb.i_size, 3);

    check_drain(&mut dpb, &mut pts, &[0, 2, 3]);
    assert_eq!(dpb.i_stored_fields, 0);
    assert_eq!(dpb.i_size, 0);

    // progressive/mbaff/field mix for fun 2 fields per buffer
    dpb.i_fields_per_buffer = 2;
    info.i_max_pics_buffering = 3;

    info.b_field = false;
    prepare_step(&mut info, 0);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    info.b_field = true;
    prepare_step(&mut info, 3);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    assert_eq!(dpb.i_stored_fields, 3);
    assert_eq!(dpb.i_size, 2);

    prepare_step(&mut info, 2);
    check_output(&mut dpb, &mut pts, with_pic(info_copy(Some(&info)), info.i_foc), &[]);

    assert_eq!(dpb.i_stored_fields, 4);
    assert_eq!(dpb.i_size, 2);

    check_drain(&mut dpb, &mut pts, &[0, 2, 3]);
    assert_eq!(dpb.i_stored_fields, 0);
    assert_eq!(dpb.i_size, 0);
}

/// Entry point mirroring `main()` in `dpb_test.c`.
pub fn run_dpb_tests() {
    check_dpb_with_frames_test();
    check_dpb_with_fields_test();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dpb_frames_suite() {
        check_dpb_with_frames_test();
    }

    #[test]
    fn test_dpb_fields_suite() {
        check_dpb_with_fields_test();
    }

    #[test]
    fn test_helpers_and_constants() {
        assert_eq!(DPB_MAX_PICS, 16);

        let mut base = FrameInfo::default();
        base.i_foc = 12;
        base.b_output_needed = true;
        let attached = with_pic(base.clone(), 12);
        assert_eq!(attached.picture.as_ref().map(|p| p.sys_poc), Some(12));

        let copied = info_copy(Some(&attached));
        assert!(copied.picture.is_none());
        assert_eq!(copied.i_foc, 12);
        assert!(copied.b_output_needed);

        let blank = info_copy(None);
        assert!(blank.picture.is_none());
        assert_eq!(blank.i_foc, 0);
    }

    #[test]
    fn test_no_output_of_prior_pics_discards_and_releases() {
        let mut dpb = Dpb::new();
        dpb.b_strict_reorder = true;
        dpb.b_poc_based_reorder = true;
        dpb.i_fields_per_buffer = 2;
        dpb.pf_release = Some(pic_release);

        let mut pts = DpbDate::default();
        pts.init(30000, 1000);
        pts.set(VLC_TICK_0);

        let mut info = FrameInfo {
            field_rate_num: 30000,
            field_rate_den: 1000,
            b_output_needed: true,
            i_num_ts: 2,
            i_max_pics_buffering: 6,
            ..FrameInfo::default()
        };

        prepare_step(&mut info, 4);
        dpb.insert_into_dpb(with_pic(info_copy(Some(&info)), 4));
        prepare_step(&mut info, 6);
        dpb.insert_into_dpb(with_pic(info_copy(Some(&info)), 6));

        prepare_step(&mut info, 0);
        info.b_keyframe = true;
        info.b_no_rasl_output = true;
        info.b_no_output_of_prior_pics = true;
        let out = dpb.dpb_output_and_removal(&mut pts, &info);
        assert!(out.is_empty());
        assert_eq!(dpb.i_size, 0);
        assert_eq!(dpb.released_pocs, vec![4, 6]);
    }
}
