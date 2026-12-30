//! Pure-Rust port of `videolan/vlc` `modules/access/dshow/access.h`
//! (DirectShow access module `access_sys_t` and crossbar route definitions).
//!
//! Upstream provenance:
//! - Original file: `modules/access/dshow/access.h`
//! - Copyright (C) 2002, 2004, 2010-2011 VLC authors and VideoLAN
//! - Author: Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::array;
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

/// Maximum recursion depth when walking DirectShow crossbar filter chains (`MAX_CROSSBAR_DEPTH`).
pub const MAX_CROSSBAR_DEPTH: usize = 10;

/// Sentinel pin index indicating an unassigned or absent DirectShow crossbar pin.
pub const INVALID_PIN_INDEX: i32 = -1;

/// Safe reference-counted smart pointer mirroring `Microsoft::WRL::ComPtr<T>`.
#[derive(Debug)]
pub struct ComPtr<T>(Option<Arc<T>>);

impl<T> Clone for ComPtr<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Default for ComPtr<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T: PartialEq> PartialEq for ComPtr<T> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<T: Eq> Eq for ComPtr<T> {}

impl<T> ComPtr<T> {
    /// Wraps a newly allocated interface object in a `ComPtr`.
    pub fn new(value: T) -> Self {
        Self(Some(Arc::new(value)))
    }

    /// Wraps an existing `Arc<T>` in a `ComPtr`.
    pub fn from_arc(arc: Arc<T>) -> Self {
        Self(Some(arc))
    }

    /// Constructs a null `ComPtr`.
    pub const fn null() -> Self {
        Self(None)
    }

    /// Returns `true` if no interface instance is held.
    pub const fn is_null(&self) -> bool {
        self.0.is_none()
    }

    /// Returns a shared reference to the underlying object, if present.
    pub fn as_ref(&self) -> Option<&T> {
        self.0.as_deref()
    }

    /// Releases the held interface reference, resetting to null.
    pub fn reset(&mut self) {
        self.0 = None;
    }
}

/// Forward-declared demuxer private state placeholder (`struct demux_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DemuxSys {
    pub active: bool,
    pub start_tick: VlcTick,
}

/// DirectShow filter-graph playback state (`IMediaControl` state).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum MediaControlState {
    #[default]
    Stopped,
    Paused,
    Running,
}

/// DirectShow filter graph descriptor (`IFilterGraph`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IFilterGraph {
    pub name: String,
    pub filters: Vec<String>,
}

/// DirectShow capture graph builder descriptor (`ICaptureGraphBuilder2`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ICaptureGraphBuilder2 {
    pub filter_graph: ComPtr<IFilterGraph>,
}

/// DirectShow media control descriptor (`IMediaControl`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IMediaControl {
    pub state: MediaControlState,
}

/// Pin direction within a DirectShow filter graph (`PIN_DIRECTION`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum PinDirection {
    #[default]
    Input,
    Output,
}

/// Crossbar pin descriptor used to resolve upstream video/audio routing in pure Rust.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CrossbarPinInfo {
    pub index: i32,
    pub physical_type: i32,
    pub related_pin_index: i32,
    pub upstream_pin: ComPtr<IPin>,
}

/// DirectShow crossbar interface descriptor (`IAMCrossbar`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IamCrossbar {
    pub name: String,
    pub input_pins: Vec<CrossbarPinInfo>,
    pub output_pins: Vec<CrossbarPinInfo>,
}

impl IamCrossbar {
    /// Finds the first input pin matching `physical_type`, or returns `None`.
    pub fn find_input_by_physical_type(&self, physical_type: i32) -> Option<&CrossbarPinInfo> {
        self.input_pins
            .iter()
            .find(|pin| pin.physical_type == physical_type)
    }

    /// Finds an output pin by its index.
    pub fn find_output_by_index(&self, index: i32) -> Option<&CrossbarPinInfo> {
        self.output_pins.iter().find(|pin| pin.index == index)
    }
}

/// DirectShow pin descriptor (`IPin`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IPin {
    pub name: String,
    pub direction: PinDirection,
    pub output_index: i32,
    pub crossbar: ComPtr<IamCrossbar>,
    pub connected_to: Option<Box<IPin>>,
}

/// DirectShow elementary stream descriptor (`struct dshow_stream_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DshowStream {
    pub id: i32,
    pub category: EsCategory,
    pub chroma: VlcFourcc,
    pub width: i32,
    pub height: i32,
    pub sample_rate: u32,
    pub channels: u16,
    pub enabled: bool,
}

/// One routed stage in a DirectShow crossbar chain (`dshow::CrossbarRoute`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossbarRoute {
    pub p_xbar: ComPtr<IamCrossbar>,
    pub video_input_index: i32,
    pub video_output_index: i32,
    pub audio_input_index: i32,
    pub audio_output_index: i32,
}

impl Default for CrossbarRoute {
    fn default() -> Self {
        Self {
            p_xbar: ComPtr::null(),
            video_input_index: INVALID_PIN_INDEX,
            video_output_index: INVALID_PIN_INDEX,
            audio_input_index: INVALID_PIN_INDEX,
            audio_output_index: INVALID_PIN_INDEX,
        }
    }
}

impl CrossbarRoute {
    /// Returns `true` if this route slot holds an active crossbar interface.
    pub fn is_assigned(&self) -> bool {
        !self.p_xbar.is_null()
    }
}

/// DirectShow access module instance state (`dshow::access_sys_t`).
///
/// `lock` and `wait` remain at the beginning of the struct, matching upstream
/// layout requirements in `modules/access/dshow/access.h`.
#[derive(Debug)]
pub struct AccessSys {
    pub lock: Mutex<()>,
    pub wait: Condvar,

    pub p_graph: ComPtr<IFilterGraph>,
    pub p_capture_graph_builder2: ComPtr<ICaptureGraphBuilder2>,
    pub p_control: ComPtr<IMediaControl>,

    pub i_crossbar_route_depth: usize,
    pub crossbar_routes: [CrossbarRoute; MAX_CROSSBAR_DEPTH],

    /// List of elementary streams (`pp_streams`).
    pub pp_streams: Vec<DshowStream>,
    pub i_current_stream: Option<usize>,

    /// Miscellaneous video/clock properties.
    pub i_width: i32,
    pub i_height: i32,
    pub i_chroma: VlcFourcc,
    pub i_start: VlcTick,
}

impl Default for AccessSys {
    fn default() -> Self {
        Self {
            lock: Mutex::new(()),
            wait: Condvar::new(),
            p_graph: ComPtr::null(),
            p_capture_graph_builder2: ComPtr::null(),
            p_control: ComPtr::null(),
            i_crossbar_route_depth: 0,
            crossbar_routes: array::from_fn(|_| CrossbarRoute::default()),
            pp_streams: Vec::new(),
            i_current_stream: None,
            i_width: 0,
            i_height: 0,
            i_chroma: VlcFourcc::default(),
            i_start: VLC_TICK_INVALID,
        }
    }
}

impl AccessSys {
    /// Creates a zero-initialized `AccessSys`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the currently selected elementary stream, if valid.
    pub fn current_stream(&self) -> Option<&DshowStream> {
        self.i_current_stream
            .and_then(|idx| self.pp_streams.get(idx))
    }

    /// Appends an elementary stream and selects it if none is currently active.
    pub fn add_stream(&mut self, stream: DshowStream) -> usize {
        let idx = self.pp_streams.len();
        self.pp_streams.push(stream);
        if self.i_current_stream.is_none() {
            self.i_current_stream = Some(idx);
        }
        idx
    }

    /// Returns a slice of all active crossbar routes recorded so far.
    pub fn active_crossbar_routes(&self) -> &[CrossbarRoute] {
        let count = self.i_crossbar_route_depth.min(MAX_CROSSBAR_DEPTH);
        &self.crossbar_routes[..count]
    }
}

/// Clears all recorded crossbar routes and resets `i_crossbar_route_depth` to `0`
/// (`dshow::DeleteCrossbarRoutes`).
pub fn delete_crossbar_routes(sys: &mut AccessSys) {
    for route in &mut sys.crossbar_routes {
        *route = CrossbarRoute::default();
    }
    sys.i_crossbar_route_depth = 0;
}

/// Walks upstream from `pin` across DirectShow crossbar filters up to
/// [`MAX_CROSSBAR_DEPTH`] and records matching video/audio pin routes into
/// `sys.crossbar_routes` (`dshow::FindCrossbarRoutes`).
pub fn find_crossbar_routes(
    sys: &mut AccessSys,
    pin: &ComPtr<IPin>,
    physical_type: i32,
    depth: usize,
) -> VlcResult<()> {
    let Some(pin_ref) = pin.as_ref() else {
        return Err(VlcError::InvalidArg("null DirectShow pin".to_string()));
    };

    if depth >= MAX_CROSSBAR_DEPTH || sys.i_crossbar_route_depth >= MAX_CROSSBAR_DEPTH {
        return Err(VlcError::Generic(format!(
            "crossbar routing depth exceeded MAX_CROSSBAR_DEPTH ({MAX_CROSSBAR_DEPTH})"
        )));
    }

    if let Some(xbar) = pin_ref.crossbar.as_ref() {
        let video_output_index = pin_ref.output_index;
        let audio_output_index = xbar
            .find_output_by_index(video_output_index)
            .map_or(INVALID_PIN_INDEX, |out_pin| out_pin.related_pin_index);

        let matched_input = xbar.find_input_by_physical_type(physical_type);
        let (video_input_index, audio_input_index, upstream_pin) = match matched_input {
            Some(in_pin) => (
                in_pin.index,
                in_pin.related_pin_index,
                in_pin.upstream_pin.clone(),
            ),
            None => (INVALID_PIN_INDEX, INVALID_PIN_INDEX, ComPtr::null()),
        };

        let slot = sys.i_crossbar_route_depth;
        sys.crossbar_routes[slot] = CrossbarRoute {
            p_xbar: pin_ref.crossbar.clone(),
            video_input_index,
            video_output_index,
            audio_input_index,
            audio_output_index,
        };
        sys.i_crossbar_route_depth = slot + 1;

        if !upstream_pin.is_null() {
            return find_crossbar_routes(sys, &upstream_pin, physical_type, depth + 1);
        }
        return Ok(());
    }

    if let Some(connected) = pin_ref.connected_to.as_deref() {
        let next_pin = ComPtr::new(connected.clone());
        return find_crossbar_routes(sys, &next_pin, physical_type, depth + 1);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_access_sys_initializes_cleanly() {
        let sys = AccessSys::new();
        assert_eq!(MAX_CROSSBAR_DEPTH, 10);
        assert_eq!(sys.i_crossbar_route_depth, 0);
        assert!(sys.active_crossbar_routes().is_empty());
        assert!(sys.p_graph.is_null());
        assert!(sys.p_capture_graph_builder2.is_null());
        assert!(sys.p_control.is_null());
        assert_eq!(sys.i_start, VLC_TICK_INVALID);
        assert!(sys.current_stream().is_none());
        assert!(sys.crossbar_routes.iter().all(|r| !r.is_assigned()));
    }

    #[test]
    fn find_and_delete_crossbar_routes_roundtrip() {
        let upstream_xbar = ComPtr::new(IamCrossbar {
            name: "UpstreamXbar".to_string(),
            input_pins: vec![CrossbarPinInfo {
                index: 1,
                physical_type: 2,
                related_pin_index: 5,
                upstream_pin: ComPtr::null(),
            }],
            output_pins: vec![CrossbarPinInfo {
                index: 0,
                physical_type: 2,
                related_pin_index: 4,
                upstream_pin: ComPtr::null(),
            }],
        });

        let upstream_pin = ComPtr::new(IPin {
            name: "UpstreamOut".to_string(),
            direction: PinDirection::Output,
            output_index: 0,
            crossbar: upstream_xbar,
            connected_to: None,
        });

        let primary_xbar = ComPtr::new(IamCrossbar {
            name: "PrimaryXbar".to_string(),
            input_pins: vec![CrossbarPinInfo {
                index: 3,
                physical_type: 2,
                related_pin_index: 7,
                upstream_pin,
            }],
            output_pins: vec![CrossbarPinInfo {
                index: 1,
                physical_type: 2,
                related_pin_index: 2,
                upstream_pin: ComPtr::null(),
            }],
        });

        let capture_pin = ComPtr::new(IPin {
            name: "CaptureIn".to_string(),
            direction: PinDirection::Input,
            output_index: 1,
            crossbar: primary_xbar,
            connected_to: None,
        });

        let mut sys = AccessSys::new();
        find_crossbar_routes(&mut sys, &capture_pin, 2, 0).expect("routing should succeed");

        assert_eq!(sys.i_crossbar_route_depth, 2);
        let routes = sys.active_crossbar_routes();
        assert_eq!(routes.len(), 2);
        assert_eq!(routes[0].video_input_index, 3);
        assert_eq!(routes[0].video_output_index, 1);
        assert_eq!(routes[0].audio_input_index, 7);
        assert_eq!(routes[0].audio_output_index, 2);
        assert_eq!(routes[1].video_input_index, 1);
        assert_eq!(routes[1].video_output_index, 0);

        delete_crossbar_routes(&mut sys);
        assert_eq!(sys.i_crossbar_route_depth, 0);
        assert!(sys.active_crossbar_routes().is_empty());
        assert!(sys.crossbar_routes.iter().all(|r| !r.is_assigned()));
    }

    #[test]
    fn find_crossbar_routes_rejects_null_and_max_depth() {
        let mut sys = AccessSys::new();
        let null_pin: ComPtr<IPin> = ComPtr::null();
        let err = find_crossbar_routes(&mut sys, &null_pin, 1, 0).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let valid_pin = ComPtr::new(IPin::default());
        let depth_err =
            find_crossbar_routes(&mut sys, &valid_pin, 1, MAX_CROSSBAR_DEPTH).unwrap_err();
        assert!(matches!(depth_err, VlcError::Generic(_)));
    }

    #[test]
    fn stream_registration_and_fourcc_properties() {
        let mut sys = AccessSys::new();
        sys.i_width = 1920;
        sys.i_height = 1080;
        sys.i_chroma = VlcFourcc::from_bytes(*b"YUY2");
        sys.i_start = vlc_tick_from_ms(500);

        let idx = sys.add_stream(DshowStream {
            id: 1,
            category: EsCategory::Video,
            chroma: sys.i_chroma,
            width: sys.i_width,
            height: sys.i_height,
            sample_rate: 0,
            channels: 0,
            enabled: true,
        });

        assert_eq!(idx, 0);
        assert_eq!(sys.i_start, 500_000);
        let cur = sys.current_stream().expect("first stream should be active");
        assert_eq!(cur.category, EsCategory::Video);
        assert_eq!(cur.chroma, VlcFourcc::from_bytes(*b"YUY2"));
        assert_eq!(cur.width, 1920);
        assert_eq!(cur.height, 1080);
    }
}
