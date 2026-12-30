//! Pure-Rust port of `videolan/vlc` `modules/access/dshow/crossbar.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/access/dshow/crossbar.cpp` (DirectShow access module for VLC)
//! - Copyright (C) 2002, 2004, 2009 VLC authors and VideoLAN
//! - Author: Damien Fouilleul
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! This module models DirectShow crossbar pin-type naming, crossbar route
//! cleanup (`delete_crossbar_routes`), pin/index lookup (`get_crossbar_ipin_at_index`,
//! `get_crossbar_index_from_ipin`), and recursive upstream crossbar graph routing
//! (`find_crossbar_routes`) in safe pure Rust without Windows COM dependencies.

#![allow(dead_code)]

use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Maximum crossbar cascade depth supported by `access_sys_t` (`MAX_CROSSBAR_DEPTH`).
pub const MAX_CROSSBAR_DEPTH: usize = 10;

/// DirectShow `PhysicalConnectorType` video connector constants (`strmif.h`).
pub const PHYS_CONN_VIDEO_TUNER: i32 = 1;
pub const PHYS_CONN_VIDEO_COMPOSITE: i32 = 2;
pub const PHYS_CONN_VIDEO_SVIDEO: i32 = 3;
pub const PHYS_CONN_VIDEO_RGB: i32 = 4;
pub const PHYS_CONN_VIDEO_YRYBY: i32 = 5;
pub const PHYS_CONN_VIDEO_SERIAL_DIGITAL: i32 = 6;
pub const PHYS_CONN_VIDEO_PARALLEL_DIGITAL: i32 = 7;
pub const PHYS_CONN_VIDEO_SCSI: i32 = 8;
pub const PHYS_CONN_VIDEO_AUX: i32 = 9;
pub const PHYS_CONN_VIDEO_1394: i32 = 10;
pub const PHYS_CONN_VIDEO_USB: i32 = 11;
pub const PHYS_CONN_VIDEO_VIDEO_DECODER: i32 = 12;
pub const PHYS_CONN_VIDEO_VIDEO_ENCODER: i32 = 13;

/// DirectShow `PhysicalConnectorType` audio connector constants (`strmif.h`).
pub const PHYS_CONN_AUDIO_TUNER: i32 = 0x1000;
pub const PHYS_CONN_AUDIO_LINE: i32 = 0x1001;
pub const PHYS_CONN_AUDIO_MIC: i32 = 0x1002;
pub const PHYS_CONN_AUDIO_AES_DIGITAL: i32 = 0x1003;
pub const PHYS_CONN_AUDIO_SPDIF_DIGITAL: i32 = 0x1004;
pub const PHYS_CONN_AUDIO_SCSI: i32 = 0x1005;
pub const PHYS_CONN_AUDIO_AUX: i32 = 0x1006;
pub const PHYS_CONN_AUDIO_1394: i32 = 0x1007;
pub const PHYS_CONN_AUDIO_USB: i32 = 0x1008;
pub const PHYS_CONN_AUDIO_AUDIO_DECODER: i32 = 0x1009;

/// Pin direction matching DirectShow `PIN_DIRECTION`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PinDirection {
    Input,
    Output,
}

/// Result status matching DirectShow `S_OK` vs `S_FALSE` for crossbar route search.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RouteSearchResult {
    Found,
    NotFound,
}

/// Metadata returned by `CrossbarPin::query_pin_info` (`PIN_INFO`).
#[derive(Clone)]
pub struct PinInfo {
    pub filter: Arc<dyn BaseFilter>,
    pub dir: PinDirection,
    pub name: String,
}

impl fmt::Debug for PinInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PinInfo")
            .field("dir", &self.dir)
            .field("name", &self.name)
            .finish()
    }
}

/// Pin descriptor returned by `IAMCrossbar::get_CrossbarPinInfo`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CrossbarPinInfo {
    pub related_pin_index: i32,
    pub physical_type: i32,
}

/// Abstraction over DirectShow `IPin`.
pub trait CrossbarPin: Send + Sync {
    /// Stable unique identity used to compare pin pointers (`pPin.Get() == pP.Get()`).
    fn pin_id(&self) -> u64;

    /// Returns the peer pin this pin is connected to, if any (`IPin::ConnectedTo`).
    fn connected_to(&self) -> Option<Arc<dyn CrossbarPin>>;

    /// Queries the owning filter and direction (`IPin::QueryPinInfo`).
    fn query_pin_info(&self) -> VlcResult<PinInfo>;
}

/// Abstraction over DirectShow `IBaseFilter`.
pub trait BaseFilter: Send + Sync {
    /// Enumerates all pins on the filter in DirectShow order (`IBaseFilter::EnumPins`).
    fn enum_pins(&self) -> VlcResult<Vec<Arc<dyn CrossbarPin>>>;

    /// Queries whether this filter implements `IAMCrossbar` (`QueryInterface`).
    fn as_crossbar(&self) -> Option<Arc<dyn Crossbar>>;
}

/// Abstraction over DirectShow `IAMCrossbar`.
pub trait Crossbar: Send + Sync {
    /// Casts this crossbar back to its `IBaseFilter` interface (`pXbar.As(&pFilter)`).
    fn as_base_filter(&self) -> Option<Arc<dyn BaseFilter>>;

    /// Returns `(output_pin_count, input_pin_count)` (`IAMCrossbar::get_PinCounts`).
    fn get_pin_counts(&self) -> VlcResult<(i32, i32)>;

    /// Queries pin metadata (`IAMCrossbar::get_CrossbarPinInfo`).
    fn get_crossbar_pin_info(
        &self,
        is_input_pin: bool,
        pin_index: i32,
    ) -> VlcResult<CrossbarPinInfo>;

    /// Checks whether `output_pin_index` can route from `input_pin_index` (`IAMCrossbar::CanRoute`).
    fn can_route(&self, output_pin_index: i32, input_pin_index: i32) -> bool;

    /// Returns the currently routed input pin index for `output_pin_index` (`IAMCrossbar::get_IsRoutedTo`).
    fn get_is_routed_to(&self, output_pin_index: i32) -> VlcResult<i32>;
}

/// Recorded crossbar hop (`dshow::CrossbarRoute` in `access.h`).
#[derive(Clone, Default)]
pub struct CrossbarRoute {
    pub xbar: Option<Arc<dyn Crossbar>>,
    pub video_input_index: i32,
    pub video_output_index: i32,
    pub audio_input_index: i32,
    pub audio_output_index: i32,
}

impl fmt::Debug for CrossbarRoute {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CrossbarRoute")
            .field("has_xbar", &self.xbar.is_some())
            .field("video_input_index", &self.video_input_index)
            .field("video_output_index", &self.video_output_index)
            .field("audio_input_index", &self.audio_input_index)
            .field("audio_output_index", &self.audio_output_index)
            .finish()
    }
}

/// Crossbar routing state held inside `dshow::access_sys_t`.
#[derive(Debug, Clone)]
pub struct CrossbarState {
    pub crossbar_route_depth: usize,
    pub crossbar_routes: [CrossbarRoute; MAX_CROSSBAR_DEPTH],
    pub debug_logs: Vec<String>,
}

impl Default for CrossbarState {
    fn default() -> Self {
        Self {
            crossbar_route_depth: 0,
            crossbar_routes: std::array::from_fn(|_| CrossbarRoute::default()),
            debug_logs: Vec::new(),
        }
    }
}

impl CrossbarState {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Helper function to associate a crossbar pin name with its `PhysicalConnectorType`
/// (`dshow::GetPhysicalPinName`).
pub fn get_physical_pin_name(pin_type: i32) -> &'static str {
    match pin_type {
        PHYS_CONN_VIDEO_TUNER => "Video Tuner",
        PHYS_CONN_VIDEO_COMPOSITE => "Video Composite",
        PHYS_CONN_VIDEO_SVIDEO => "S-Video",
        PHYS_CONN_VIDEO_RGB => "Video RGB",
        PHYS_CONN_VIDEO_YRYBY => "Video YRYBY",
        PHYS_CONN_VIDEO_SERIAL_DIGITAL => "Video Serial Digital",
        PHYS_CONN_VIDEO_PARALLEL_DIGITAL => "Video Parallel Digital",
        PHYS_CONN_VIDEO_SCSI => "Video SCSI",
        PHYS_CONN_VIDEO_AUX => "Video AUX",
        PHYS_CONN_VIDEO_1394 => "Video 1394",
        PHYS_CONN_VIDEO_USB => "Video USB",
        PHYS_CONN_VIDEO_VIDEO_DECODER => "Video Decoder",
        PHYS_CONN_VIDEO_VIDEO_ENCODER => "Video Encoder",
        PHYS_CONN_AUDIO_TUNER => "Audio Tuner",
        PHYS_CONN_AUDIO_LINE => "Audio Line",
        PHYS_CONN_AUDIO_MIC => "Audio Microphone",
        PHYS_CONN_AUDIO_AES_DIGITAL => "Audio AES/EBU Digital",
        PHYS_CONN_AUDIO_SPDIF_DIGITAL => "Audio S/PDIF",
        PHYS_CONN_AUDIO_SCSI => "Audio SCSI",
        PHYS_CONN_AUDIO_AUX => "Audio AUX",
        PHYS_CONN_AUDIO_1394 => "Audio 1394",
        PHYS_CONN_AUDIO_USB => "Audio USB",
        PHYS_CONN_AUDIO_AUDIO_DECODER => "Audio Decoder",
        _ => "Unknown Type",
    }
}

/// Remove crossbar filters from the routing state (`dshow::DeleteCrossbarRoutes`).
pub fn delete_crossbar_routes(state: &mut CrossbarState) {
    let limit = state.crossbar_route_depth.min(MAX_CROSSBAR_DEPTH);
    for route in &mut state.crossbar_routes[..limit] {
        route.xbar = None;
    }
    state.crossbar_route_depth = 0;
}

/// Resolve the `IPin` at `pin_index` on `xbar` (`dshow::GetCrossbarIPinAtIndex`).
pub fn get_crossbar_ipin_at_index(
    xbar: &dyn Crossbar,
    pin_index: i32,
    is_input_pin: bool,
) -> VlcResult<Arc<dyn CrossbarPin>> {
    let (_cnt_out_pins, cnt_in_pins) = xbar.get_pin_counts()?;
    let true_index = if is_input_pin {
        pin_index
    } else {
        pin_index
            .checked_add(cnt_in_pins)
            .ok_or_else(|| VlcError::InvalidArg("pin index overflow".into()))?
    };

    if true_index < 0 {
        return Err(VlcError::NotFound(format!(
            "negative crossbar pin index {true_index}"
        )));
    }

    let filter = xbar
        .as_base_filter()
        .ok_or_else(|| VlcError::Unsupported("crossbar has no IBaseFilter".into()))?;
    let pins = filter.enum_pins()?;

    pins.into_iter()
        .nth(true_index as usize)
        .ok_or_else(|| VlcError::NotFound(format!("crossbar pin index {true_index} out of range")))
}

/// Find the crossbar input or output index corresponding to `pin`
/// (`dshow::GetCrossbarIndexFromIPin`).
pub fn get_crossbar_index_from_ipin(
    xbar: &dyn Crossbar,
    is_input_pin: bool,
    pin: &dyn CrossbarPin,
) -> VlcResult<i32> {
    let (_cnt_out_pins, cnt_in_pins) = xbar.get_pin_counts()?;
    let filter = xbar
        .as_base_filter()
        .ok_or_else(|| VlcError::Unsupported("crossbar has no IBaseFilter".into()))?;
    let pins = filter.enum_pins()?;
    let target_id = pin.pin_id();

    for (i, candidate) in pins.iter().enumerate() {
        if candidate.pin_id() == target_id {
            let idx = i as i32;
            return Ok(if is_input_pin { idx } else { idx - cnt_in_pins });
        }
    }

    Err(VlcError::NotFound(format!(
        "pin id {target_id} not found on crossbar"
    )))
}

/// Recursively discover crossbar routes starting upstream from `input_pin`
/// (`dshow::FindCrossbarRoutes`).
///
/// When `physical_type` is `0`, the function inspects any existing crossbar route
/// on the output pin (`get_is_routed_to`) and otherwise defaults to
/// `PHYS_CONN_VIDEO_TUNER`.
pub fn find_crossbar_routes(
    state: &mut CrossbarState,
    input_pin: &dyn CrossbarPin,
    mut physical_type: i32,
    depth: usize,
) -> RouteSearchResult {
    let mut result = RouteSearchResult::NotFound;

    let Some(output_pin) = input_pin.connected_to() else {
        return RouteSearchResult::NotFound;
    };

    let Ok(pin_info) = output_pin.query_pin_info() else {
        return RouteSearchResult::NotFound;
    };
    if pin_info.dir != PinDirection::Output {
        return RouteSearchResult::NotFound;
    }

    let Some(xbar) = pin_info.filter.as_crossbar() else {
        return RouteSearchResult::NotFound;
    };

    let Ok((_output_pin_count, input_pin_count)) = xbar.get_pin_counts() else {
        return RouteSearchResult::NotFound;
    };

    let Ok(output_pin_index) = get_crossbar_index_from_ipin(&*xbar, false, &*output_pin) else {
        return RouteSearchResult::NotFound;
    };
    let Ok(output_pin_info) = xbar.get_crossbar_pin_info(false, output_pin_index) else {
        return RouteSearchResult::NotFound;
    };
    let output_pin_index_related = output_pin_info.related_pin_index;
    let output_pin_physical_type = output_pin_info.physical_type;

    let mut input_pin_index: i32 = 0;

    // If physical type is 0, use default/existing route to physical connector.
    if physical_type == 0 {
        physical_type = PHYS_CONN_VIDEO_TUNER;
        if let Ok(routed_input_idx) = xbar.get_is_routed_to(output_pin_index) {
            input_pin_index = routed_input_idx;
            if let Ok(routed_input_info) = xbar.get_crossbar_pin_info(true, input_pin_index) {
                physical_type = routed_input_info.physical_type;
                state.debug_logs.push(format!(
                    "found existing route for output {output_pin_index} (type {}) to input {input_pin_index} (type {})",
                    get_physical_pin_name(output_pin_physical_type),
                    get_physical_pin_name(routed_input_info.physical_type),
                ));
                // Keep `input_pin_index` at the existing routed pin so the loop does not rewind.
            }
        } else {
            // Reset to first pin for complete loop iteration.
            input_pin_index = 0;
        }
    }

    // Iterate over candidate input pins.
    while result != RouteSearchResult::Found && input_pin_index < input_pin_count {
        let Ok(input_pin_info) = xbar.get_crossbar_pin_info(true, input_pin_index) else {
            input_pin_index += 1;
            continue;
        };
        let input_pin_index_related = input_pin_info.related_pin_index;
        let input_pin_physical_type = input_pin_info.physical_type;

        // Is this pin matching required connector physical type?
        if input_pin_physical_type != physical_type {
            input_pin_index += 1;
            continue;
        }

        // Can we route it?
        if !xbar.can_route(output_pin_index, input_pin_index) {
            input_pin_index += 1;
            continue;
        }

        let Ok(next_pin) = get_crossbar_ipin_at_index(&*xbar, input_pin_index, true) else {
            input_pin_index += 1;
            continue;
        };

        result = find_crossbar_routes(state, &*next_pin, physical_type, depth + 1);

        let record_route = if result == RouteSearchResult::Found {
            true
        } else if result == RouteSearchResult::NotFound && physical_type == input_pin_physical_type
        {
            state.crossbar_route_depth = depth + 1;
            state.crossbar_route_depth < MAX_CROSSBAR_DEPTH
        } else {
            false
        };

        if record_route && depth < MAX_CROSSBAR_DEPTH {
            state.crossbar_routes[depth] = CrossbarRoute {
                xbar: Some(Arc::clone(&xbar)),
                video_input_index: input_pin_index,
                video_output_index: output_pin_index,
                audio_input_index: input_pin_index_related,
                audio_output_index: output_pin_index_related,
            };

            state.debug_logs.push(format!(
                "crossbar at depth {depth}, found route for output {output_pin_index} (type {}) to input {input_pin_index} (type {})",
                get_physical_pin_name(output_pin_physical_type),
                get_physical_pin_name(input_pin_physical_type),
            ));

            result = RouteSearchResult::Found;
        }

        input_pin_index += 1;
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Mutex, Weak};

    struct MockPin {
        id: u64,
        name: String,
        dir: PinDirection,
        owner: Mutex<Option<Arc<dyn BaseFilter>>>,
        peer: Mutex<Option<Arc<dyn CrossbarPin>>>,
    }

    impl MockPin {
        fn new(id: u64, name: &str, dir: PinDirection) -> Arc<Self> {
            Arc::new(Self {
                id,
                name: name.to_string(),
                dir,
                owner: Mutex::new(None),
                peer: Mutex::new(None),
            })
        }

        fn set_owner(&self, filter: Arc<dyn BaseFilter>) {
            *self.owner.lock().unwrap() = Some(filter);
        }

        fn connect_to(&self, target: Arc<dyn CrossbarPin>) {
            *self.peer.lock().unwrap() = Some(target);
        }
    }

    impl CrossbarPin for MockPin {
        fn pin_id(&self) -> u64 {
            self.id
        }

        fn connected_to(&self) -> Option<Arc<dyn CrossbarPin>> {
            self.peer.lock().unwrap().clone()
        }

        fn query_pin_info(&self) -> VlcResult<PinInfo> {
            let filter = self
                .owner
                .lock()
                .unwrap()
                .clone()
                .ok_or_else(|| VlcError::NoObj)?;
            Ok(PinInfo {
                filter,
                dir: self.dir,
                name: self.name.clone(),
            })
        }
    }

    struct MockCrossbarFilter {
        pins: Mutex<Vec<Arc<MockPin>>>,
        in_info: Vec<CrossbarPinInfo>,
        out_info: Vec<CrossbarPinInfo>,
        routed_to: Vec<Option<i32>>,
        allowed_routes: Vec<(i32, i32)>,
        self_weak: Mutex<Weak<MockCrossbarFilter>>,
    }

    impl MockCrossbarFilter {
        fn new(
            in_info: Vec<CrossbarPinInfo>,
            out_info: Vec<CrossbarPinInfo>,
            routed_to: Vec<Option<i32>>,
            allowed_routes: Vec<(i32, i32)>,
            base_id: u64,
        ) -> (Arc<Self>, Vec<Arc<MockPin>>, Vec<Arc<MockPin>>) {
            let mut in_pins = Vec::with_capacity(in_info.len());
            let mut out_pins = Vec::with_capacity(out_info.len());
            let mut all_pins = Vec::with_capacity(in_info.len() + out_info.len());

            for i in 0..in_info.len() {
                let p = MockPin::new(base_id + i as u64, &format!("In{i}"), PinDirection::Input);
                in_pins.push(Arc::clone(&p));
                all_pins.push(p);
            }
            for o in 0..out_info.len() {
                let p = MockPin::new(
                    base_id + 100 + o as u64,
                    &format!("Out{o}"),
                    PinDirection::Output,
                );
                out_pins.push(Arc::clone(&p));
                all_pins.push(p);
            }

            let filter = Arc::new(Self {
                pins: Mutex::new(all_pins.clone()),
                in_info,
                out_info,
                routed_to,
                allowed_routes,
                self_weak: Mutex::new(Weak::new()),
            });
            *filter.self_weak.lock().unwrap() = Arc::downgrade(&filter);
            for p in &all_pins {
                p.set_owner(Arc::clone(&filter) as Arc<dyn BaseFilter>);
            }
            (filter, in_pins, out_pins)
        }
    }

    impl BaseFilter for MockCrossbarFilter {
        fn enum_pins(&self) -> VlcResult<Vec<Arc<dyn CrossbarPin>>> {
            Ok(self
                .pins
                .lock()
                .unwrap()
                .iter()
                .map(|p| Arc::clone(p) as Arc<dyn CrossbarPin>)
                .collect())
        }

        fn as_crossbar(&self) -> Option<Arc<dyn Crossbar>> {
            self.self_weak
                .lock()
                .unwrap()
                .upgrade()
                .map(|f| f as Arc<dyn Crossbar>)
        }
    }

    impl Crossbar for MockCrossbarFilter {
        fn as_base_filter(&self) -> Option<Arc<dyn BaseFilter>> {
            self.self_weak
                .lock()
                .unwrap()
                .upgrade()
                .map(|f| f as Arc<dyn BaseFilter>)
        }

        fn get_pin_counts(&self) -> VlcResult<(i32, i32)> {
            Ok((self.out_info.len() as i32, self.in_info.len() as i32))
        }

        fn get_crossbar_pin_info(
            &self,
            is_input_pin: bool,
            pin_index: i32,
        ) -> VlcResult<CrossbarPinInfo> {
            if pin_index < 0 {
                return Err(VlcError::InvalidArg("negative pin index".into()));
            }
            let slice = if is_input_pin {
                &self.in_info
            } else {
                &self.out_info
            };
            slice
                .get(pin_index as usize)
                .copied()
                .ok_or_else(|| VlcError::NotFound("crossbar pin index out of bounds".into()))
        }

        fn can_route(&self, output_pin_index: i32, input_pin_index: i32) -> bool {
            self.allowed_routes
                .contains(&(output_pin_index, input_pin_index))
        }

        fn get_is_routed_to(&self, output_pin_index: i32) -> VlcResult<i32> {
            if output_pin_index < 0 {
                return Err(VlcError::InvalidArg("negative output index".into()));
            }
            self.routed_to
                .get(output_pin_index as usize)
                .and_then(|opt| *opt)
                .ok_or_else(|| VlcError::NotFound("not routed".into()))
        }
    }

    #[test]
    fn physical_pin_names_match_upstream() {
        assert_eq!(get_physical_pin_name(PHYS_CONN_VIDEO_TUNER), "Video Tuner");
        assert_eq!(get_physical_pin_name(PHYS_CONN_VIDEO_SVIDEO), "S-Video");
        assert_eq!(
            get_physical_pin_name(PHYS_CONN_AUDIO_MIC),
            "Audio Microphone"
        );
        assert_eq!(
            get_physical_pin_name(PHYS_CONN_AUDIO_SPDIF_DIGITAL),
            "Audio S/PDIF"
        );
        assert_eq!(get_physical_pin_name(99999), "Unknown Type");
    }

    #[test]
    fn pin_index_and_ipin_roundtrip() {
        let (xbar, in_pins, out_pins) = MockCrossbarFilter::new(
            vec![
                CrossbarPinInfo {
                    related_pin_index: 2,
                    physical_type: PHYS_CONN_VIDEO_TUNER,
                },
                CrossbarPinInfo {
                    related_pin_index: 3,
                    physical_type: PHYS_CONN_VIDEO_COMPOSITE,
                },
            ],
            vec![CrossbarPinInfo {
                related_pin_index: 1,
                physical_type: PHYS_CONN_VIDEO_VIDEO_DECODER,
            }],
            vec![Some(0)],
            vec![(0, 0), (0, 1)],
            10,
        );

        let resolved_in = get_crossbar_ipin_at_index(&*xbar, 1, true).unwrap();
        assert_eq!(resolved_in.pin_id(), in_pins[1].pin_id());
        assert_eq!(
            get_crossbar_index_from_ipin(&*xbar, true, &*resolved_in).unwrap(),
            1
        );

        let resolved_out = get_crossbar_ipin_at_index(&*xbar, 0, false).unwrap();
        assert_eq!(resolved_out.pin_id(), out_pins[0].pin_id());
        assert_eq!(
            get_crossbar_index_from_ipin(&*xbar, false, &*resolved_out).unwrap(),
            0
        );
    }

    #[test]
    fn find_and_delete_multi_hop_crossbar_routes() {
        // Upstream crossbar (depth 1): Composite (in 0) -> VideoDecoder (out 0)
        let (xbar_upstream, _up_in, up_out) = MockCrossbarFilter::new(
            vec![CrossbarPinInfo {
                related_pin_index: 4,
                physical_type: PHYS_CONN_VIDEO_COMPOSITE,
            }],
            vec![CrossbarPinInfo {
                related_pin_index: 1,
                physical_type: PHYS_CONN_VIDEO_VIDEO_DECODER,
            }],
            vec![None],
            vec![(0, 0)],
            1000,
        );

        // Downstream crossbar (depth 0): Tuner (in 0) or Composite (in 1) -> VideoDecoder (out 0)
        let (xbar_downstream, down_in, down_out) = MockCrossbarFilter::new(
            vec![
                CrossbarPinInfo {
                    related_pin_index: 2,
                    physical_type: PHYS_CONN_VIDEO_TUNER,
                },
                CrossbarPinInfo {
                    related_pin_index: 3,
                    physical_type: PHYS_CONN_VIDEO_COMPOSITE,
                },
            ],
            vec![CrossbarPinInfo {
                related_pin_index: 1,
                physical_type: PHYS_CONN_VIDEO_VIDEO_DECODER,
            }],
            vec![Some(1)],
            vec![(0, 0), (0, 1)],
            2000,
        );

        // Wire capture input pin -> downstream out0; downstream in1 -> upstream out0
        let capture_in = MockPin::new(1, "CaptureIn", PinDirection::Input);
        capture_in.connect_to(Arc::clone(&down_out[0]) as Arc<dyn CrossbarPin>);
        down_in[1].connect_to(Arc::clone(&up_out[0]) as Arc<dyn CrossbarPin>);

        let mut state = CrossbarState::new();
        // Passing physical_type = 0 uses existing route (in 1: Video Composite)
        let res = find_crossbar_routes(&mut state, &*capture_in, 0, 0);
        assert_eq!(res, RouteSearchResult::Found);
        assert_eq!(state.crossbar_route_depth, 2);

        assert!(state.crossbar_routes[0].xbar.is_some());
        assert_eq!(state.crossbar_routes[0].video_input_index, 1);
        assert_eq!(state.crossbar_routes[0].video_output_index, 0);
        assert_eq!(state.crossbar_routes[0].audio_input_index, 3);
        assert_eq!(state.crossbar_routes[0].audio_output_index, 1);

        assert!(state.crossbar_routes[1].xbar.is_some());
        assert_eq!(state.crossbar_routes[1].video_input_index, 0);
        assert_eq!(state.crossbar_routes[1].video_output_index, 0);
        assert_eq!(state.crossbar_routes[1].audio_input_index, 4);
        assert_eq!(state.crossbar_routes[1].audio_output_index, 1);

        // Keep strong refs alive until after assertions, then test delete_crossbar_routes.
        drop(xbar_upstream);
        drop(xbar_downstream);
        delete_crossbar_routes(&mut state);
        assert_eq!(state.crossbar_route_depth, 0);
        assert!(state.crossbar_routes[0].xbar.is_none());
        assert!(state.crossbar_routes[1].xbar.is_none());
    }

    #[test]
    fn find_routes_returns_not_found_when_unconnected_or_depth_exceeded() {
        let unconnected = MockPin::new(42, "Unconnected", PinDirection::Input);
        let mut state = CrossbarState::new();
        assert_eq!(
            find_crossbar_routes(&mut state, &*unconnected, PHYS_CONN_VIDEO_TUNER, 0),
            RouteSearchResult::NotFound
        );
        assert_eq!(state.crossbar_route_depth, 0);

        let (_xbar, _in_pins, out_pins) = MockCrossbarFilter::new(
            vec![CrossbarPinInfo {
                related_pin_index: 1,
                physical_type: PHYS_CONN_VIDEO_TUNER,
            }],
            vec![CrossbarPinInfo {
                related_pin_index: 1,
                physical_type: PHYS_CONN_VIDEO_VIDEO_DECODER,
            }],
            vec![None],
            vec![(0, 0)],
            3000,
        );
        let cap_in = MockPin::new(43, "Cap", PinDirection::Input);
        cap_in.connect_to(Arc::clone(&out_pins[0]) as Arc<dyn CrossbarPin>);

        // At depth = MAX_CROSSBAR_DEPTH - 1, depth + 1 == MAX_CROSSBAR_DEPTH so it cannot record.
        let res = find_crossbar_routes(
            &mut state,
            &*cap_in,
            PHYS_CONN_VIDEO_TUNER,
            MAX_CROSSBAR_DEPTH - 1,
        );
        assert_eq!(res, RouteSearchResult::NotFound);
    }
}
