//! Internal input source structures and reference-counted handle API.
//!
//! Pure-Rust port of `videolan/vlc` `src/input/source.h` (and its inline
//! state/reference-count semantics from `src/input/source.c`).
//!
//! Upstream provenance:
//! - Copyright (C) 1998-2006 VLC authors and VideoLAN
//! - Author: Laurent Aimar <fenrir@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::prelude::*;

/// Atomic reference counter mirroring `vlc_atomic_rc_t` (`<vlc_atomic.h>`).
#[derive(Debug)]
pub struct VlcAtomicRc {
    refs: AtomicUsize,
}

impl VlcAtomicRc {
    /// Creates a new reference counter initialized to `1`.
    pub const fn new() -> Self {
        Self {
            refs: AtomicUsize::new(1),
        }
    }

    /// Resets the reference counter to `1`.
    pub fn init(&self) {
        self.refs.store(1, Ordering::Release);
    }

    /// Increments the reference count (`vlc_atomic_rc_inc`).
    pub fn inc(&self) {
        self.refs.fetch_add(1, Ordering::Relaxed);
    }

    /// Decrements the reference count (`vlc_atomic_rc_dec`).
    ///
    /// Returns `true` when the count transitions from `1` to `0` (caller owns
    /// final cleanup). Returns `false` if references remain or if the counter
    /// was already `0`.
    pub fn dec(&self) -> bool {
        let mut cur = self.refs.load(Ordering::Acquire);
        loop {
            if cur == 0 {
                return false;
            }
            match self.refs.compare_exchange_weak(
                cur,
                cur - 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(prev) => return prev == 1,
                Err(actual) => cur = actual,
            }
        }
    }

    /// Returns the current reference count.
    pub fn count(&self) -> usize {
        self.refs.load(Ordering::Acquire)
    }
}

impl Default for VlcAtomicRc {
    fn default() -> Self {
        Self::new()
    }
}

/// Opaque handle representing a downstream demuxer (`demux_t *`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DemuxHandle(pub u64);

/// Opaque handle representing a slave ES output (`struct vlc_input_es_out *`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VlcInputEsOutHandle(pub u64);

/// Descriptor for an input title (`input_title_t` forward-declared in `source.h`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputTitle {
    pub name: Option<String>,
    pub length: VlcTick,
    pub flags: u32,
    pub seekpoint_count: usize,
}

impl InputTitle {
    /// Creates a new title descriptor with the given name, duration, and flags.
    pub fn new(name: impl Into<String>, length: VlcTick, flags: u32) -> Self {
        Self {
            name: Some(name.into()),
            length,
            flags,
            seekpoint_count: 0,
        }
    }
}

/// Gathers all per-source state for an input thread (`struct input_source_t`).
#[derive(Debug)]
pub struct InputSource {
    /// Atomic reference counter (`vlc_atomic_rc_t rc`).
    pub rc: VlcAtomicRc,

    /// Most downstream demuxer object (`demux_t *p_demux`).
    pub demux: Option<DemuxHandle>,
    /// Slave elementary-stream output (`struct vlc_input_es_out *p_slave_es_out`).
    pub slave_es_out: Option<VlcInputEsOutHandle>,

    /// Source string identifier (`None` when this source is the master input).
    pub str_id: Option<String>,
    /// Next relative auto-assigned ES identifier (`int auto_id`).
    pub auto_id: i32,
    /// Whether this source should be auto-selected (`bool autoselected`).
    pub autoselected: bool,

    // Title infos for this input
    /// Titles/seekpoints provided by the demuxer (`bool b_title_demux`).
    pub b_title_demux: bool,
    /// Titles attached to this source (replaces `i_title` + `input_title_t **title`).
    pub titles: Vec<InputTitle>,

    pub i_title_offset: i32,
    pub i_seekpoint_offset: i32,

    pub i_title_start: i32,
    pub i_title_end: i32,
    pub i_seekpoint_start: i32,
    pub i_seekpoint_end: i32,

    // Properties
    pub b_can_pause: bool,
    pub b_can_seek: bool,
    pub b_can_pace_control: bool,
    pub b_can_rate_control: bool,
    pub b_can_stream_record: bool,
    pub b_rescale_ts: bool,
    pub f_fps: f64,

    // Sub-fps handling
    pub b_slave_sub: bool,
    pub sub_rate: f32,

    /// Presentation timestamp delay (`vlc_tick_t i_pts_delay`).
    pub i_pts_delay: VlcTick,

    /// Read-write protected by `es_out` lock in upstream C (`vlc_tick_t i_normal_time`).
    pub i_normal_time: VlcTick,

    /// Last valid normal time reported by the input thread (`vlc_tick_t reported_normal_time`).
    pub reported_normal_time: VlcTick,

    /// End-of-stream flag of the demuxer (`bool b_eof`).
    pub b_eof: bool,
}

impl Default for InputSource {
    fn default() -> Self {
        Self {
            rc: VlcAtomicRc::new(),
            demux: None,
            slave_es_out: None,
            str_id: None,
            auto_id: 0,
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
    /// Creates a new `InputSource` with reference count `1`.
    pub fn new(str_id: Option<String>, autoselected: bool) -> Self {
        Self {
            str_id,
            autoselected,
            ..Self::default()
        }
    }

    /// Creates a master `InputSource` (`str_id = None`, `autoselected = true`).
    pub fn master() -> Self {
        Self::new(None, true)
    }

    /// Increments the reference count and returns `self` (`input_source_Hold`).
    pub fn hold(&self) -> &Self {
        self.rc.inc();
        self
    }

    /// Decrements the reference count (`input_source_Release`).
    ///
    /// Returns `true` if the final reference was released.
    pub fn release(&self) -> bool {
        self.rc.dec()
    }

    /// Returns the string identifying this input source, or `None` if master
    /// (`input_source_GetStrId`).
    pub fn str_id(&self) -> Option<&str> {
        self.str_id.as_deref()
    }

    /// Allocates and returns a new source-relative ES `fmt.i_id`
    /// (`input_source_GetNewAutoId`).
    pub fn get_new_auto_id(&mut self) -> i32 {
        let id = self.auto_id;
        self.auto_id = self.auto_id.wrapping_add(1);
        id
    }

    /// Returns `true` if this source should be auto-selected
    /// (`input_source_IsAutoSelected`).
    pub fn is_auto_selected(&self) -> bool {
        self.autoselected
    }

    /// Returns `true` if this source is the master source (`str_id.is_none()`).
    pub fn is_master(&self) -> bool {
        self.str_id.is_none()
    }

    /// Returns the number of titles (`i_title` in upstream C).
    pub fn title_count(&self) -> usize {
        self.titles.len()
    }
}

/// Holds the `InputSource` by incrementing its atomic reference count
/// (`input_source_Hold`).
pub fn input_source_hold(source: &InputSource) -> &InputSource {
    source.hold()
}

/// Releases one reference to the `InputSource`, returning `true` when the
/// reference count reaches zero (`input_source_Release`).
pub fn input_source_release(source: &InputSource) -> bool {
    source.release()
}

/// Returns the string identifying this input source, or `None` if the source
/// is the master (`input_source_GetStrId`).
pub fn input_source_get_str_id(source: &InputSource) -> Option<&str> {
    source.str_id()
}

/// Gets a new `fmt.i_id` relative to this input source (`input_source_GetNewAutoId`).
///
/// Allows stable ES IDs across playback instances without relying on input
/// source addition order.
pub fn input_source_get_new_auto_id(source: &mut InputSource) -> i32 {
    source.get_new_auto_id()
}

/// Returns `true` if the given source should be auto-selected
/// (`input_source_IsAutoSelected`).
pub fn input_source_is_auto_selected(source: &InputSource) -> bool {
    source.is_auto_selected()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_refcount_hold_and_release() {
        let src = InputSource::master();
        assert_eq!(src.rc.count(), 1);

        let held = input_source_hold(&src);
        assert_eq!(held.rc.count(), 2);

        assert!(!input_source_release(held));
        assert_eq!(src.rc.count(), 1);

        assert!(input_source_release(&src));
        assert_eq!(src.rc.count(), 0);

        // Additional release on zero count must not underflow.
        assert!(!input_source_release(&src));
        assert_eq!(src.rc.count(), 0);
    }

    #[test]
    fn test_str_id_and_autoselected() {
        let master = InputSource::master();
        assert!(master.is_master());
        assert_eq!(input_source_get_str_id(&master), None);
        assert!(input_source_is_auto_selected(&master));

        let slave = InputSource::new(Some("file:///track.srt".to_string()), false);
        assert!(!slave.is_master());
        assert_eq!(input_source_get_str_id(&slave), Some("file:///track.srt"));
        assert!(!input_source_is_auto_selected(&slave));
    }

    #[test]
    fn test_get_new_auto_id_monotonic_and_wrapping() {
        let mut src = InputSource::new(Some("slave-1".to_string()), true);
        assert_eq!(input_source_get_new_auto_id(&mut src), 0);
        assert_eq!(input_source_get_new_auto_id(&mut src), 1);
        assert_eq!(input_source_get_new_auto_id(&mut src), 2);
        assert_eq!(src.auto_id, 3);

        src.auto_id = i32::MAX;
        assert_eq!(input_source_get_new_auto_id(&mut src), i32::MAX);
        assert_eq!(src.auto_id, i32::MIN);
    }

    #[test]
    fn test_titles_capabilities_and_timing_state() {
        let mut src = InputSource::master();
        assert_eq!(src.i_pts_delay, VLC_TICK_INVALID);
        assert_eq!(src.i_normal_time, VLC_TICK_INVALID);
        assert_eq!(src.reported_normal_time, VLC_TICK_INVALID);
        assert!(!src.b_eof);
        assert_eq!(src.title_count(), 0);

        src.demux = Some(DemuxHandle(42));
        src.slave_es_out = Some(VlcInputEsOutHandle(7));
        src.b_title_demux = true;
        src.titles.push(InputTitle::new(
            "Chapter 1",
            vlc_tick_from_sec(120),
            0x01,
        ));
        src.b_can_pause = true;
        src.b_can_seek = true;
        src.f_fps = 23.976;
        src.i_pts_delay = vlc_tick_from_ms(300);
        src.i_normal_time = VLC_TICK_0;
        src.reported_normal_time = VLC_TICK_0 + vlc_tick_from_sec(5);
        src.b_eof = true;

        assert_eq!(src.title_count(), 1);
        assert_eq!(src.titles[0].name.as_deref(), Some("Chapter 1"));
        assert_eq!(src.titles[0].length, 120 * CLOCK_FREQ);
        assert_eq!(src.i_pts_delay, 300_000);
        assert_eq!(src.demux, Some(DemuxHandle(42)));
        assert_eq!(src.slave_es_out, Some(VlcInputEsOutHandle(7)));
        assert!(src.b_eof);
    }
}
