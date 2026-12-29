//! Pure-Rust port of `videolan/vlc` `src/input/source.c` (and accompanying
//! `input_source_t` state from `src/input/source.h`).
//!
//! Original C source: `src/input/source.c` — input thread source handling.
//! Copyright (C) 1998-2007 VLC authors and VideoLAN.
//! Licensed under LGPL-2.1-or-later (compatible with GPL-2.0-or-later).

use std::sync::Arc;
use std::sync::atomic::{AtomicI32, AtomicUsize, Ordering, fence};

use crate::prelude::*;

/// Atomic reference counter mirroring VLC's `vlc_atomic_rc_t`.
#[derive(Debug)]
pub struct VlcAtomicRc {
    refs: AtomicUsize,
}

impl Default for VlcAtomicRc {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcAtomicRc {
    /// Initializes a reference counter with count `1` (`vlc_atomic_rc_init`).
    pub const fn new() -> Self {
        Self {
            refs: AtomicUsize::new(1),
        }
    }

    /// Increments the reference count (`vlc_atomic_rc_inc`).
    pub fn inc(&self) {
        let prev = self.refs.fetch_add(1, Ordering::Relaxed);
        debug_assert!(prev > 0, "incremented a zeroed reference counter");
    }

    /// Decrements the reference count and returns `true` when it reaches zero
    /// (`vlc_atomic_rc_dec`).
    pub fn dec(&self) -> bool {
        let prev = self.refs.fetch_sub(1, Ordering::Release);
        debug_assert!(prev > 0, "reference counter underflow");
        if prev == 1 {
            fence(Ordering::Acquire);
            true
        } else {
            false
        }
    }

    /// Returns the current reference count.
    pub fn count(&self) -> usize {
        self.refs.load(Ordering::Relaxed)
    }
}

/// Lightweight title metadata attached to an [`InputSource`] (`input_title_t` summary).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputTitleInfo {
    pub name: Option<String>,
    pub length: VlcTick,
    pub flags: u32,
}

/// Pure-Rust representation of VLC's `struct input_source_t`.
///
/// Gathers per-input-source state, string identifier, auto-incrementing ES ID
/// counter, title/seekpoint offsets, playback capability flags, and timing state.
#[derive(Debug)]
pub struct InputSource {
    /// String identifier for slave sources, or `None` for the master source.
    pub str_id: Option<String>,
    /// Monotonic per-source ES auto ID counter (post-incremented by
    /// [`input_source_GetNewAutoId`]).
    pub auto_id: AtomicI32,
    /// Whether this source should be auto-selected.
    pub autoselected: bool,

    /// Titles/seekpoints provided by the demuxer.
    pub b_title_demux: bool,
    pub titles: Vec<InputTitleInfo>,

    pub i_title_offset: i32,
    pub i_seekpoint_offset: i32,
    pub i_title_start: i32,
    pub i_title_end: i32,
    pub i_seekpoint_start: i32,
    pub i_seekpoint_end: i32,

    /* Properties */
    pub b_can_pause: bool,
    pub b_can_seek: bool,
    pub b_can_pace_control: bool,
    pub b_can_rate_control: bool,
    pub b_can_stream_record: bool,
    pub b_rescale_ts: bool,
    pub f_fps: f64,

    /* sub-fps handling */
    pub b_slave_sub: bool,
    pub sub_rate: f32,

    /* Timing & EOF */
    pub i_pts_delay: VlcTick,
    pub i_normal_time: VlcTick,
    pub reported_normal_time: VlcTick,
    pub b_eof: bool,
}

/// C-style type alias matching `input_source_t`.
pub type input_source_t = InputSource;

impl Default for InputSource {
    fn default() -> Self {
        Self {
            str_id: None,
            auto_id: AtomicI32::new(0),
            autoselected: false,
            b_title_demux: false,
            titles: Vec::new(),
            i_title_offset: 0,
            i_seekpoint_offset: 0,
            i_title_start: 0,
            i_title_end: 0,
            i_seekpoint_start: 0,
            i_seekpoint_end: 0,
            b_can_pause: false,
            b_can_seek: false,
            b_can_pace_control: false,
            b_can_rate_control: false,
            b_can_stream_record: false,
            b_rescale_ts: false,
            f_fps: 0.0,
            b_slave_sub: false,
            sub_rate: 0.0,
            i_pts_delay: VLC_TICK_INVALID,
            i_normal_time: VLC_TICK_INVALID,
            reported_normal_time: VLC_TICK_INVALID,
            b_eof: false,
        }
    }
}

impl InputSource {
    /// Creates a new reference-counted [`InputSource`].
    pub fn new(str_id: Option<impl Into<String>>, autoselected: bool) -> Arc<Self> {
        Arc::new(Self {
            str_id: str_id.map(Into::into),
            autoselected,
            ..Self::default()
        })
    }

    /// Creates a new reference-counted master [`InputSource`] (`str_id == None`).
    pub fn new_master(autoselected: bool) -> Arc<Self> {
        Arc::new(Self {
            str_id: None,
            autoselected,
            ..Self::default()
        })
    }

    /// Holds (increments the reference count of) this [`InputSource`].
    pub fn hold(this: &Arc<Self>) -> Arc<Self> {
        Arc::clone(this)
    }

    /// Releases a reference to this [`InputSource`].
    ///
    /// Returns `true` if this was the final strong reference and the source
    /// (along with `str_id`) was dropped/freed.
    pub fn release(this: Arc<Self>) -> bool {
        Arc::into_inner(this).is_some()
    }

    /// Returns the string identifying this input source, or `None` if this is
    /// the master source.
    pub fn str_id(&self) -> Option<&str> {
        self.str_id.as_deref()
    }

    /// Returns a new auto ID relative to this input source (`in->auto_id++`).
    ///
    /// Produces stable IDs across playback instances without relying on source
    /// addition order.
    pub fn get_new_auto_id(&self) -> i32 {
        self.auto_id.fetch_add(1, Ordering::Relaxed)
    }

    /// Checked variant of [`Self::get_new_auto_id`] that rejects `i32::MAX`
    /// overflow instead of wrapping.
    pub fn try_get_new_auto_id(&self) -> VlcResult<i32> {
        self.auto_id
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |cur| cur.checked_add(1))
            .map_err(|_| VlcError::Generic("input source auto_id overflow".to_string()))
    }

    /// Returns `true` if this source should be auto-selected.
    pub fn is_auto_selected(&self) -> bool {
        self.autoselected
    }
}

/// Port of `input_source_Hold(input_source_t *in)`.
pub fn input_source_Hold(source: &Arc<InputSource>) -> Arc<InputSource> {
    InputSource::hold(source)
}

/// Port of `input_source_Release(input_source_t *in)`.
///
/// Drops this handle and returns `true` when the last reference was released.
pub fn input_source_Release(source: Arc<InputSource>) -> bool {
    InputSource::release(source)
}

/// Port of `input_source_GetStrId(input_source_t *in)`.
///
/// Returns `None` for the master source (`NULL` in C).
pub fn input_source_GetStrId(source: &InputSource) -> Option<&str> {
    source.str_id()
}

/// Port of `input_source_GetNewAutoId(input_source_t *in)`.
pub fn input_source_GetNewAutoId(source: &InputSource) -> i32 {
    source.get_new_auto_id()
}

/// Port of `input_source_IsAutoSelected(input_source_t *in)`.
pub fn input_source_IsAutoSelected(source: &InputSource) -> bool {
    source.is_auto_selected()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hold_and_release_lifecycle() {
        let src = InputSource::new(Some("slave://audio0"), true);
        assert_eq!(Arc::strong_count(&src), 1);

        let held = input_source_Hold(&src);
        assert_eq!(Arc::strong_count(&src), 2);
        assert!(Arc::ptr_eq(&src, &held));

        assert!(!input_source_Release(held));
        assert_eq!(Arc::strong_count(&src), 1);

        assert!(input_source_Release(src));
    }

    #[test]
    fn str_id_and_autoselected_match_master_and_slave() {
        let master = InputSource::new_master(false);
        assert_eq!(input_source_GetStrId(&master), None);
        assert!(!input_source_IsAutoSelected(&master));

        let slave = InputSource::new(Some("sub#1"), true);
        assert_eq!(input_source_GetStrId(&slave), Some("sub#1"));
        assert!(input_source_IsAutoSelected(&slave));
    }

    #[test]
    fn auto_id_post_increments_from_zero() {
        let src = InputSource::new_master(true);
        assert_eq!(input_source_GetNewAutoId(&src), 0);
        assert_eq!(input_source_GetNewAutoId(&src), 1);
        assert_eq!(input_source_GetNewAutoId(&src), 2);
        assert_eq!(src.auto_id.load(Ordering::Relaxed), 3);

        src.auto_id.store(i32::MAX, Ordering::Relaxed);
        assert!(src.try_get_new_auto_id().is_err());
    }

    #[test]
    fn atomic_rc_tracks_inc_and_final_dec() {
        let rc = VlcAtomicRc::new();
        assert_eq!(rc.count(), 1);
        rc.inc();
        assert_eq!(rc.count(), 2);
        assert!(!rc.dec());
        assert_eq!(rc.count(), 1);
        assert!(rc.dec());
        assert_eq!(rc.count(), 0);
    }
}
