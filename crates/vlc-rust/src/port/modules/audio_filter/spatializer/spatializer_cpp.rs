//! Pure-Rust port of `videolan/vlc`: `modules/audio_filter/spatializer/spatializer.cpp`.
//!
//! Sound reverberation / audio spatializer filter wrapping the Freeverb
//! reverberation model (`revmodel`) and exposing live parameter callbacks.
//!
//! Upstream provenance:
//! - Original C++ source: `modules/audio_filter/spatializer/spatializer.cpp`
//! - Copyright (C) 2004, 2006, 2007 VLC authors and VideoLAN
//! - Google Summer of Code 2007
//! - Authors: Biodun Osunkunle <biodun@videolan.org>
//! - Mentor: Jean-Baptiste Kempf <jb@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Input pre-amplification factor (`#define SPAT_AMP 0.3`).
pub const SPAT_AMP: f32 = 0.3;

/// FourCC for 32-bit little-endian floating point PCM (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

/// VLC audio filter subcategory identifier (`SUBCAT_AUDIO_AFILTER`).
pub const SUBCAT_AUDIO_AFILTER: i32 = 204;

/// Module description string (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Audio Spatializer";
/// Module short name (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Spatializer";
/// Module capability (`set_capability`).
pub const MODULE_CAPABILITY: &str = "audio filter";
/// Module capability priority score (`set_capability`).
pub const MODULE_SCORE: i32 = 0;
/// Module shortcut (`add_shortcut`).
pub const MODULE_SHORTCUT: &str = "spatializer";

/// Configuration variable name for virtual room size.
pub const CFG_ROOMSIZE: &str = "spatializer-roomsize";
/// Configuration variable name for virtual room width.
pub const CFG_WIDTH: &str = "spatializer-width";
/// Configuration variable name for wet reverberation level.
pub const CFG_WET: &str = "spatializer-wet";
/// Configuration variable name for dry signal level.
pub const CFG_DRY: &str = "spatializer-dry";
/// Configuration variable name for damping factor.
pub const CFG_DAMP: &str = "spatializer-damp";

/// `ROOMSIZE_TEXT` label.
pub const ROOMSIZE_TEXT: &str = "Room size";
/// `ROOMSIZE_LONGTEXT` description.
pub const ROOMSIZE_LONGTEXT: &str = "Defines the virtual surface of the room emulated by the filter.";
/// `WIDTH_TEXT` label.
pub const WIDTH_TEXT: &str = "Room width";
/// `WIDTH_LONGTEXT` description.
pub const WIDTH_LONGTEXT: &str = "Width of the virtual room";
/// `WET_TEXT` label.
pub const WET_TEXT: &str = "Wet";
/// `DRY_TEXT` label.
pub const DRY_TEXT: &str = "Dry";
/// `DAMP_TEXT` label.
pub const DAMP_TEXT: &str = "Damp";

/// Default room size (`add_float_with_range( "spatializer-roomsize", 0.85, 0., 1.1, ... )`).
pub const DEFAULT_ROOMSIZE: f32 = 0.85;
pub const MIN_ROOMSIZE: f32 = 0.0;
pub const MAX_ROOMSIZE: f32 = 1.1;

/// Default room width (`add_float_with_range( "spatializer-width", 1, 0., 1., ... )`).
pub const DEFAULT_WIDTH: f32 = 1.0;
pub const MIN_WIDTH: f32 = 0.0;
pub const MAX_WIDTH: f32 = 1.0;

/// Default wet level (`add_float_with_range( "spatializer-wet", 0.4, 0., 1., ... )`).
pub const DEFAULT_WET: f32 = 0.4;
pub const MIN_WET: f32 = 0.0;
pub const MAX_WET: f32 = 1.0;

/// Default dry level (`add_float_with_range( "spatializer-dry", 0.5, 0., 1., ... )`).
pub const DEFAULT_DRY: f32 = 0.5;
pub const MIN_DRY: f32 = 0.0;
pub const MAX_DRY: f32 = 1.0;

/// Default damp level (`add_float_with_range( "spatializer-damp", 0.5, 0., 1., ... )`).
pub const DEFAULT_DAMP: f32 = 0.5;
pub const MIN_DAMP: f32 = 0.0;
pub const MAX_DAMP: f32 = 1.0;

/// Specification for a float-with-range VLC module option.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct FloatOptionSpec {
    pub name: &'static str,
    pub default: f32,
    pub min: f32,
    pub max: f32,
    pub text: &'static str,
    pub longtext: Option<&'static str>,
}

/// Static module descriptor mirroring `vlc_module_begin() ... vlc_module_end()`.
#[derive(Debug, Clone, PartialEq)]
pub struct ModuleDescriptor {
    pub description: &'static str,
    pub shortname: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub subcategory: i32,
    pub shortcut: &'static str,
    pub options: [FloatOptionSpec; 5],
}

/// Returns the static module descriptor for `modules/audio_filter/spatializer/spatializer.cpp`.
pub const fn module_descriptor() -> ModuleDescriptor {
    ModuleDescriptor {
        description: MODULE_DESCRIPTION,
        shortname: MODULE_SHORTNAME,
        capability: MODULE_CAPABILITY,
        score: MODULE_SCORE,
        subcategory: SUBCAT_AUDIO_AFILTER,
        shortcut: MODULE_SHORTCUT,
        options: [
            FloatOptionSpec {
                name: CFG_ROOMSIZE,
                default: DEFAULT_ROOMSIZE,
                min: MIN_ROOMSIZE,
                max: MAX_ROOMSIZE,
                text: ROOMSIZE_TEXT,
                longtext: Some(ROOMSIZE_LONGTEXT),
            },
            FloatOptionSpec {
                name: CFG_WIDTH,
                default: DEFAULT_WIDTH,
                min: MIN_WIDTH,
                max: MAX_WIDTH,
                text: WIDTH_TEXT,
                longtext: Some(WIDTH_LONGTEXT),
            },
            FloatOptionSpec {
                name: CFG_WET,
                default: DEFAULT_WET,
                min: MIN_WET,
                max: MAX_WET,
                text: WET_TEXT,
                longtext: None,
            },
            FloatOptionSpec {
                name: CFG_DRY,
                default: DEFAULT_DRY,
                min: MIN_DRY,
                max: MAX_DRY,
                text: DRY_TEXT,
                longtext: None,
            },
            FloatOptionSpec {
                name: CFG_DAMP,
                default: DEFAULT_DAMP,
                min: MIN_DAMP,
                max: MAX_DAMP,
                text: DAMP_TEXT,
                longtext: None,
            },
        ],
    }
}

/// Audio stream format metadata mirroring VLC's `audio_format_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AudioFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_channels: u16,
    pub i_physical_channels: u32,
    pub i_bitspersample: u16,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
}

impl AudioFormat {
    /// Creates an `AudioFormat` for the given codec fourcc, sample rate, and channel count.
    pub const fn new(i_format: VlcFourcc, i_rate: u32, i_channels: u16) -> Self {
        let mut fmt = Self {
            i_format,
            i_rate,
            i_channels,
            i_physical_channels: 0,
            i_bitspersample: 0,
            i_bytes_per_frame: 0,
            i_frame_length: 1,
        };
        aout_format_prepare(&mut fmt);
        fmt
    }
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self::new(VLC_CODEC_FL32, 44_100, 2)
    }
}

/// Mirrors `aout_FormatPrepare` for `VLC_CODEC_FL32`.
pub const fn aout_format_prepare(fmt: &mut AudioFormat) {
    if fmt.i_format.0 == VLC_CODEC_FL32.0 {
        fmt.i_bitspersample = 32;
        fmt.i_bytes_per_frame = 4 * (fmt.i_channels as u32);
        fmt.i_frame_length = 1;
    }
}

/// Mirrors `aout_FormatNbChannels`.
pub const fn aout_format_nb_channels(fmt: &AudioFormat) -> usize {
    fmt.i_channels as usize
}

/// Parameters exposed by `spatializer.cpp` and forwarded to `revmodel`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SpatializerParam {
    RoomSize,
    Width,
    Wet,
    Dry,
    Damp,
}

impl SpatializerParam {
    /// Returns the VLC variable name for this parameter.
    pub const fn var_name(self) -> &'static str {
        match self {
            Self::RoomSize => CFG_ROOMSIZE,
            Self::Width => CFG_WIDTH,
            Self::Wet => CFG_WET,
            Self::Dry => CFG_DRY,
            Self::Damp => CFG_DAMP,
        }
    }

    /// Formats the debug message logged by the corresponding upstream callback.
    pub fn debug_message(self, value: f32) -> String {
        match self {
            Self::RoomSize => format!("room size is now {value:3.1}"),
            Self::Width => format!("width is now {value:3.1}"),
            Self::Wet => format!("'wet' value is now {value:3.1}"),
            Self::Dry => format!("'dry' value is now {value:3.1}"),
            Self::Damp => format!("'damp' value is now {value:3.1}"),
        }
    }
}

/// Interface matching the `revmodel` methods used by `spatializer.cpp`.
pub trait ReverbEngine {
    fn mute(&mut self);
    fn set_room_size(&mut self, value: f32);
    fn set_width(&mut self, value: f32);
    fn set_wet(&mut self, value: f32);
    fn set_dry(&mut self, value: f32);
    fn set_damp(&mut self, value: f32);
    fn process_replace(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        num_samples: usize,
        skip: usize,
    );
}

// ---------------------------------------------------------------------------
// Self-contained Freeverb (`revmodel`) engine matching `spatializer/tuning.h`,
// `comb.hpp`, `allpass.hpp`, and `revmodel.cpp` so `spatializer_cpp.rs` has
// zero unported dependencies.
// ---------------------------------------------------------------------------

const NUM_COMBS: usize = 8;
const NUM_ALLPASSES: usize = 4;
const MUTED: f32 = 0.0;
const FIXED_GAIN: f32 = 0.005;
const SCALE_WET: f32 = 3.0;
const SCALE_DRY: f32 = 2.0;
const SCALE_DAMP: f32 = 0.4;
const SCALE_ROOM: f32 = 0.28;
const OFFSET_ROOM: f32 = 0.7;
const INITIAL_ROOM: f32 = 0.5;
const INITIAL_DAMP: f32 = 0.5;
const INITIAL_WET: f32 = 1.0 / SCALE_WET;
const INITIAL_DRY: f32 = 0.0;
const INITIAL_WIDTH: f32 = 1.0;
const INITIAL_MODE: f32 = 0.0;
const FREEZE_MODE: f32 = 0.5;
const STEREO_SPREAD: usize = 23;

const COMB_TUNINGS_L: [usize; NUM_COMBS] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASS_TUNINGS_L: [usize; NUM_ALLPASSES] = [556, 441, 341, 225];

#[inline]
fn undenormalise(sample: f32) -> f32 {
    if sample.is_subnormal() { 0.0 } else { sample }
}

#[derive(Debug, Clone)]
struct CombFilter {
    feedback: f32,
    filterstore: f32,
    damp1: f32,
    damp2: f32,
    buffer: Vec<f32>,
    bufidx: usize,
}

impl CombFilter {
    fn new(size: usize) -> Self {
        Self {
            feedback: 0.0,
            filterstore: 0.0,
            damp1: 0.0,
            damp2: 0.0,
            buffer: vec![0.0; size.max(1)],
            bufidx: 0,
        }
    }

    fn mute(&mut self) {
        self.buffer.fill(0.0);
    }

    fn set_damp(&mut self, val: f32) {
        self.damp1 = val;
        self.damp2 = 1.0 - val;
    }

    fn set_feedback(&mut self, val: f32) {
        self.feedback = val;
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let output = undenormalise(self.buffer[self.bufidx]);
        self.filterstore = undenormalise(output * self.damp2);
        self.buffer[self.bufidx] = input + self.filterstore * self.feedback;
        self.bufidx += 1;
        if self.bufidx >= self.buffer.len() {
            self.bufidx = 0;
        }
        output
    }
}

#[derive(Debug, Clone)]
struct AllpassFilter {
    feedback: f32,
    buffer: Vec<f32>,
    bufidx: usize,
}

impl AllpassFilter {
    fn new(size: usize) -> Self {
        Self {
            feedback: 0.5,
            buffer: vec![0.0; size.max(1)],
            bufidx: 0,
        }
    }

    fn mute(&mut self) {
        self.buffer.fill(0.0);
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let bufout = undenormalise(self.buffer[self.bufidx]);
        let output = -input + bufout;
        self.buffer[self.bufidx] = input + (bufout * self.feedback);
        self.bufidx += 1;
        if self.bufidx >= self.buffer.len() {
            self.bufidx = 0;
        }
        output
    }
}

/// Self-contained Freeverb reverberation model (`revmodel`).
#[derive(Debug, Clone)]
pub struct FreeverbModel {
    gain: f32,
    roomsize: f32,
    roomsize1: f32,
    damp: f32,
    damp1: f32,
    wet: f32,
    wet1: f32,
    wet2: f32,
    dry: f32,
    width: f32,
    mode: f32,
    comb_l: Vec<CombFilter>,
    comb_r: Vec<CombFilter>,
    allpass_l: Vec<AllpassFilter>,
    allpass_r: Vec<AllpassFilter>,
}

impl Default for FreeverbModel {
    fn default() -> Self {
        Self::new()
    }
}

impl FreeverbModel {
    /// Constructs and initializes a `FreeverbModel` with muted delay buffers.
    pub fn new() -> Self {
        let comb_l = COMB_TUNINGS_L.iter().map(|&n| CombFilter::new(n)).collect();
        let comb_r = COMB_TUNINGS_L
            .iter()
            .map(|&n| CombFilter::new(n + STEREO_SPREAD))
            .collect();
        let allpass_l = ALLPASS_TUNINGS_L
            .iter()
            .map(|&n| AllpassFilter::new(n))
            .collect();
        let allpass_r = ALLPASS_TUNINGS_L
            .iter()
            .map(|&n| AllpassFilter::new(n + STEREO_SPREAD))
            .collect();

        let mut model = Self {
            gain: FIXED_GAIN,
            roomsize: INITIAL_ROOM * SCALE_ROOM + OFFSET_ROOM,
            roomsize1: 0.0,
            damp: INITIAL_DAMP * SCALE_DAMP,
            damp1: 0.0,
            wet: INITIAL_WET * SCALE_WET,
            wet1: 0.0,
            wet2: 0.0,
            dry: INITIAL_DRY * SCALE_DRY,
            width: INITIAL_WIDTH,
            mode: INITIAL_MODE,
            comb_l,
            comb_r,
            allpass_l,
            allpass_r,
        };
        model.update();
        model.mute();
        model
    }

    fn update(&mut self) {
        self.wet1 = self.wet * (self.width / 2.0 + 0.5);
        self.wet2 = self.wet * ((1.0 - self.width) / 2.0);

        if self.mode >= FREEZE_MODE {
            self.roomsize1 = 1.0;
            self.damp1 = 0.0;
            self.gain = MUTED;
        } else {
            self.roomsize1 = self.roomsize;
            self.damp1 = self.damp;
            self.gain = FIXED_GAIN;
        }

        for i in 0..NUM_COMBS {
            self.comb_l[i].set_feedback(self.roomsize1);
            self.comb_r[i].set_feedback(self.roomsize1);
        }

        for i in 0..NUM_COMBS {
            self.comb_l[i].set_damp(self.damp1);
            self.comb_r[i].set_damp(self.damp1);
        }
    }
}

impl ReverbEngine for FreeverbModel {
    fn mute(&mut self) {
        if self.mode >= FREEZE_MODE {
            return;
        }
        for i in 0..NUM_COMBS {
            self.comb_l[i].mute();
            self.comb_r[i].mute();
        }
        for i in 0..NUM_ALLPASSES {
            self.allpass_l[i].mute();
            self.allpass_r[i].mute();
        }
    }

    fn process_replace(
        &mut self,
        input: &[f32],
        output: &mut [f32],
        _num_samples: usize,
        skip: usize,
    ) {
        if input.is_empty() || output.is_empty() || skip == 0 {
            return;
        }
        let input_r = if skip > 1 && input.len() > 1 {
            input[1]
        } else {
            input[0]
        };
        let mixed = (input[0] + input_r) * self.gain;

        let mut out_l = 0.0_f32;
        let mut out_r = 0.0_f32;
        for i in 0..NUM_COMBS {
            out_l += self.comb_l[i].process(mixed);
            out_r += self.comb_r[i].process(mixed);
        }
        for i in 0..NUM_ALLPASSES {
            out_l = self.allpass_l[i].process(out_l);
            out_r = self.allpass_r[i].process(out_r);
        }

        output[0] = out_l * self.wet1 + out_r * self.wet2 + input_r * self.dry;
        if skip > 1 && output.len() > 1 {
            output[1] = out_r * self.wet1 + out_l * self.wet2 + input_r * self.dry;
        }
    }

    fn set_room_size(&mut self, value: f32) {
        self.roomsize = (value * SCALE_ROOM) + OFFSET_ROOM;
        self.update();
    }

    fn set_damp(&mut self, value: f32) {
        self.damp = value * SCALE_DAMP;
        self.update();
    }

    fn set_wet(&mut self, value: f32) {
        self.wet = value * SCALE_WET;
        self.update();
    }

    fn set_dry(&mut self, value: f32) {
        self.dry = value * SCALE_DRY;
    }

    fn set_width(&mut self, value: f32) {
        self.width = value;
        self.update();
    }
}

/// Callback dispatch table entry mirroring `struct callback_s` in `spatializer.cpp`.
#[derive(Copy, Clone)]
pub struct CallbackEntry {
    pub psz_name: &'static str,
    pub param: SpatializerParam,
    pub fp_callback: fn(&FilterSys<FreeverbModel>, &str, &VlcValue, &VlcValue) -> VlcResult<String>,
    pub fp_set: fn(&mut FreeverbModel, f32),
}

/// Static callback table (`callbacks`) mirroring `std::array<callback_s, 5>`.
pub const CALLBACKS: [CallbackEntry; 5] = [
    CallbackEntry {
        psz_name: CFG_ROOMSIZE,
        param: SpatializerParam::RoomSize,
        fp_callback: room_callback,
        fp_set: FreeverbModel::set_room_size,
    },
    CallbackEntry {
        psz_name: CFG_WIDTH,
        param: SpatializerParam::Width,
        fp_callback: width_callback,
        fp_set: FreeverbModel::set_width,
    },
    CallbackEntry {
        psz_name: CFG_WET,
        param: SpatializerParam::Wet,
        fp_callback: wet_callback,
        fp_set: FreeverbModel::set_wet,
    },
    CallbackEntry {
        psz_name: CFG_DRY,
        param: SpatializerParam::Dry,
        fp_callback: dry_callback,
        fp_set: FreeverbModel::set_dry,
    },
    CallbackEntry {
        psz_name: CFG_DAMP,
        param: SpatializerParam::Damp,
        fp_callback: damp_callback,
        fp_set: FreeverbModel::set_damp,
    },
];

/// Configuration parameters for opening the spatializer filter.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct SpatializerConfig {
    pub roomsize: f32,
    pub width: f32,
    pub wet: f32,
    pub dry: f32,
    pub damp: f32,
}

impl Default for SpatializerConfig {
    fn default() -> Self {
        Self {
            roomsize: DEFAULT_ROOMSIZE,
            width: DEFAULT_WIDTH,
            wet: DEFAULT_WET,
            dry: DEFAULT_DRY,
            damp: DEFAULT_DAMP,
        }
    }
}

impl SpatializerConfig {
    /// Reads the value corresponding to a [`SpatializerParam`].
    pub const fn get(&self, param: SpatializerParam) -> f32 {
        match param {
            SpatializerParam::RoomSize => self.roomsize,
            SpatializerParam::Width => self.width,
            SpatializerParam::Wet => self.wet,
            SpatializerParam::Dry => self.dry,
            SpatializerParam::Damp => self.damp,
        }
    }

    /// Clamps every parameter to its `add_float_with_range` descriptor bounds.
    pub fn clamped(self) -> Self {
        Self {
            roomsize: self.roomsize.clamp(MIN_ROOMSIZE, MAX_ROOMSIZE),
            width: self.width.clamp(MIN_WIDTH, MAX_WIDTH),
            wet: self.wet.clamp(MIN_WET, MAX_WET),
            dry: self.dry.clamp(MIN_DRY, MAX_DRY),
            damp: self.damp.clamp(MIN_DAMP, MAX_DAMP),
        }
    }
}

/// Internal filter state mirroring `struct filter_sys_t { vlc_mutex_t lock; revmodel *p_reverbm; }`.
#[derive(Debug)]
pub struct FilterSys<R: ReverbEngine = FreeverbModel> {
    pub lock: Mutex<R>,
}

impl<R: ReverbEngine> FilterSys<R> {
    /// Wraps a reverb engine inside a mutex lock.
    pub fn new(engine: R) -> Self {
        Self {
            lock: Mutex::new(engine),
        }
    }

    /// Applies a parameter update under the mutex lock, mirroring `vlc_mutex_locker`.
    pub fn apply_param(&self, param: SpatializerParam, value: f32) -> VlcResult<String> {
        let mut rev = self
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("spatializer mutex poisoned".to_owned()))?;
        match param {
            SpatializerParam::RoomSize => rev.set_room_size(value),
            SpatializerParam::Width => rev.set_width(value),
            SpatializerParam::Wet => rev.set_wet(value),
            SpatializerParam::Dry => rev.set_dry(value),
            SpatializerParam::Damp => rev.set_damp(value),
        }
        Ok(param.debug_message(value))
    }
}

/// Pure-Rust representation of the VLC `spatializer` audio filter instance.
#[derive(Debug)]
pub struct SpatializerFilter<R: ReverbEngine = FreeverbModel> {
    pub fmt_in: AudioFormat,
    pub fmt_out: AudioFormat,
    pub p_sys: Arc<FilterSys<R>>,
    pub registered_callbacks: Vec<&'static str>,
}

impl<R: ReverbEngine + Default> SpatializerFilter<R> {
    /// Mirrors `Open( vlc_object_t *p_this )` using the default `R` reverb engine.
    pub fn open(fmt_in: AudioFormat, config: SpatializerConfig) -> VlcResult<Self> {
        Self::open_with_engine(fmt_in, config, R::default())
    }
}

impl<R: ReverbEngine> SpatializerFilter<R> {
    /// Mirrors `Open( vlc_object_t *p_this )` with a caller-supplied `ReverbEngine`.
    pub fn open_with_engine(
        mut fmt_in: AudioFormat,
        config: SpatializerConfig,
        mut engine: R,
    ) -> VlcResult<Self> {
        let mut registered_callbacks = Vec::with_capacity(CALLBACKS.len());
        for cb in &CALLBACKS {
            let value = config.get(cb.param);
            match cb.param {
                SpatializerParam::RoomSize => engine.set_room_size(value),
                SpatializerParam::Width => engine.set_width(value),
                SpatializerParam::Wet => engine.set_wet(value),
                SpatializerParam::Dry => engine.set_dry(value),
                SpatializerParam::Damp => engine.set_damp(value),
            }
            registered_callbacks.push(cb.psz_name);
        }

        fmt_in.i_format = VLC_CODEC_FL32;
        aout_format_prepare(&mut fmt_in);
        let fmt_out = fmt_in;

        Ok(Self {
            fmt_in,
            fmt_out,
            p_sys: Arc::new(FilterSys::new(engine)),
            registered_callbacks,
        })
    }

    /// Mirrors `Close( filter_t *p_filter )`, unregistering callbacks and releasing `p_sys`.
    pub fn close(mut self) -> Vec<&'static str> {
        let removed: Vec<&'static str> = self.registered_callbacks.drain(..).collect();
        drop(self.p_sys);
        removed
    }

    /// Mirrors `SpatFilter( filter_t *, float *out, float *in, unsigned i_samples, unsigned i_channels )`
    /// for separate input and output slices.
    pub fn spat_filter(
        &self,
        out: &mut [f32],
        inp: &mut [f32],
        i_samples: usize,
        i_channels: usize,
    ) -> VlcResult<()> {
        if i_channels == 0 {
            return Err(VlcError::InvalidArg(
                "spatializer requires at least 1 audio channel".to_owned(),
            ));
        }
        let required = i_samples
            .checked_mul(i_channels)
            .ok_or_else(|| VlcError::InvalidArg("sample count overflow".to_owned()))?;
        if inp.len() < required || out.len() < required {
            return Err(VlcError::InvalidArg(
                "input or output buffer smaller than i_samples * i_channels".to_owned(),
            ));
        }

        let mut rev = self
            .p_sys
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("spatializer mutex poisoned".to_owned()))?;

        let stereo_limit = i_channels.min(2);
        for i in 0..i_samples {
            let offset = i * i_channels;
            let in_frame = &mut inp[offset..offset + i_channels];
            let out_frame = &mut out[offset..offset + i_channels];
            for sample in &mut in_frame[..stereo_limit] {
                *sample *= SPAT_AMP;
            }
            rev.process_replace(in_frame, out_frame, 1, i_channels);
        }
        Ok(())
    }

    /// In-place variant of `SpatFilter` used by `DoWork` where `out` and `in` alias `p_in_buf`.
    pub fn spat_filter_in_place(
        &self,
        buf: &mut [f32],
        i_samples: usize,
        i_channels: usize,
    ) -> VlcResult<()> {
        if i_channels == 0 {
            return Err(VlcError::InvalidArg(
                "spatializer requires at least 1 audio channel".to_owned(),
            ));
        }
        let required = i_samples
            .checked_mul(i_channels)
            .ok_or_else(|| VlcError::InvalidArg("sample count overflow".to_owned()))?;
        if buf.len() < required {
            return Err(VlcError::InvalidArg(
                "audio buffer smaller than i_samples * i_channels".to_owned(),
            ));
        }

        let mut rev = self
            .p_sys
            .lock
            .lock()
            .map_err(|_| VlcError::Generic("spatializer mutex poisoned".to_owned()))?;

        let stereo_limit = i_channels.min(2);
        let mut scratch_in = vec![0.0_f32; i_channels];
        for i in 0..i_samples {
            let offset = i * i_channels;
            let frame = &mut buf[offset..offset + i_channels];
            scratch_in.copy_from_slice(frame);
            for sample in &mut scratch_in[..stereo_limit] {
                *sample *= SPAT_AMP;
            }
            rev.process_replace(&scratch_in, frame, 1, i_channels);
        }
        Ok(())
    }

    /// Mirrors `DoWork( filter_t *p_filter, block_t *p_in_buf )` on a `VlcFrame` carrying `f32` PCM.
    pub fn do_work(&self, mut p_in_buf: VlcFrame) -> VlcResult<VlcFrame> {
        let channels = aout_format_nb_channels(&self.fmt_in.audio_or_self());
        let nb_samples = p_in_buf.nb_samples as usize;
        let required_floats = nb_samples
            .checked_mul(channels)
            .ok_or_else(|| VlcError::InvalidArg("sample count overflow".to_owned()))?;
        let required_bytes = required_floats
            .checked_mul(4)
            .ok_or_else(|| VlcError::InvalidArg("byte count overflow".to_owned()))?;
        if p_in_buf.data.len() < required_bytes {
            return Err(VlcError::InvalidArg(
                "frame buffer shorter than nb_samples * channels * sizeof(f32)".to_owned(),
            ));
        }

        let mut samples = Vec::with_capacity(required_floats);
        for chunk in p_in_buf.data[..required_bytes].chunks_exact(4) {
            samples.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }

        self.spat_filter_in_place(&mut samples, nb_samples, channels)?;

        for (dst, &sample) in p_in_buf.data[..required_bytes]
            .chunks_exact_mut(4)
            .zip(samples.iter())
        {
            dst.copy_from_slice(&sample.to_le_bytes());
        }
        Ok(p_in_buf)
    }

    /// Dispatches a variable callback by name using the `CALLBACKS` table.
    pub fn dispatch_callback(
        &self,
        var_name: &str,
        old_val: &VlcValue,
        new_val: &VlcValue,
    ) -> VlcResult<String> {
        let entry = CALLBACKS
            .iter()
            .find(|cb| cb.psz_name == var_name)
            .ok_or(VlcError::NoVar)?;
        let value = extract_float(new_val)?;
        let _ = old_val;
        self.p_sys.apply_param(entry.param, value)
    }
}

trait AudioFormatSelfExt {
    fn audio_or_self(&self) -> AudioFormat;
}

impl AudioFormatSelfExt for AudioFormat {
    fn audio_or_self(&self) -> AudioFormat {
        *self
    }
}

fn extract_float(val: &VlcValue) -> VlcResult<f32> {
    match val {
        VlcValue::Float(f) => Ok(*f),
        _ => Err(VlcError::BadVar),
    }
}

fn callback_impl<R: ReverbEngine>(
    p_sys: &FilterSys<R>,
    param: SpatializerParam,
    newval: &VlcValue,
) -> VlcResult<String> {
    let f = extract_float(newval)?;
    p_sys.apply_param(param, f)
}

/// Mirrors `RoomCallback`.
pub fn room_callback<R: ReverbEngine>(
    p_sys: &FilterSys<R>,
    _var: &str,
    _oldval: &VlcValue,
    newval: &VlcValue,
) -> VlcResult<String> {
    callback_impl(p_sys, SpatializerParam::RoomSize, newval)
}

/// Mirrors `WidthCallback`.
pub fn width_callback<R: ReverbEngine>(
    p_sys: &FilterSys<R>,
    _var: &str,
    _oldval: &VlcValue,
    newval: &VlcValue,
) -> VlcResult<String> {
    callback_impl(p_sys, SpatializerParam::Width, newval)
}

/// Mirrors `WetCallback`.
pub fn wet_callback<R: ReverbEngine>(
    p_sys: &FilterSys<R>,
    _var: &str,
    _oldval: &VlcValue,
    newval: &VlcValue,
) -> VlcResult<String> {
    callback_impl(p_sys, SpatializerParam::Wet, newval)
}

/// Mirrors `DryCallback`.
pub fn dry_callback<R: ReverbEngine>(
    p_sys: &FilterSys<R>,
    _var: &str,
    _oldval: &VlcValue,
    newval: &VlcValue,
) -> VlcResult<String> {
    callback_impl(p_sys, SpatializerParam::Dry, newval)
}

/// Mirrors `DampCallback`.
pub fn damp_callback<R: ReverbEngine>(
    p_sys: &FilterSys<R>,
    _var: &str,
    _oldval: &VlcValue,
    newval: &VlcValue,
) -> VlcResult<String> {
    callback_impl(p_sys, SpatializerParam::Damp, newval)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_and_callbacks_match_upstream() {
        let desc = module_descriptor();
        assert_eq!(desc.description, "Audio Spatializer");
        assert_eq!(desc.shortname, "Spatializer");
        assert_eq!(desc.capability, "audio filter");
        assert_eq!(desc.shortcut, "spatializer");
        assert_eq!(desc.score, 0);
        assert_eq!(desc.options.len(), 5);
        assert_eq!(desc.options[0].name, CFG_ROOMSIZE);
        assert!((desc.options[0].default - 0.85).abs() < 1e-6);
        assert!((desc.options[0].max - 1.1).abs() < 1e-6);

        assert_eq!(CALLBACKS.len(), 5);
        assert_eq!(CALLBACKS[0].psz_name, CFG_ROOMSIZE);
        assert_eq!(CALLBACKS[1].psz_name, CFG_WIDTH);
        assert_eq!(CALLBACKS[2].psz_name, CFG_WET);
        assert_eq!(CALLBACKS[3].psz_name, CFG_DRY);
        assert_eq!(CALLBACKS[4].psz_name, CFG_DAMP);
        assert!((SPAT_AMP - 0.3).abs() < 1e-6);
    }

    #[test]
    fn open_prepares_fl32_format_and_close_unregisters_callbacks() {
        let raw_fmt = AudioFormat {
            i_format: VlcFourcc::from_bytes(*b"s16l"),
            i_rate: 48_000,
            i_channels: 2,
            i_physical_channels: 0,
            i_bitspersample: 16,
            i_bytes_per_frame: 4,
            i_frame_length: 1,
        };
        let filter = SpatializerFilter::<FreeverbModel>::open(raw_fmt, SpatializerConfig::default())
            .expect("open should succeed");

        assert_eq!(filter.fmt_in.i_format, VLC_CODEC_FL32);
        assert_eq!(filter.fmt_in.i_bitspersample, 32);
        assert_eq!(filter.fmt_in.i_bytes_per_frame, 8);
        assert_eq!(filter.fmt_out, filter.fmt_in);
        assert_eq!(filter.registered_callbacks.len(), 5);

        let removed = filter.close();
        assert_eq!(
            removed,
            vec![CFG_ROOMSIZE, CFG_WIDTH, CFG_WET, CFG_DRY, CFG_DAMP]
        );
    }

    #[test]
    fn do_work_processes_stereo_and_dry_pass_matches_spat_amp() {
        let cfg = SpatializerConfig {
            roomsize: 0.5,
            width: 1.0,
            wet: 0.0,
            dry: 0.5,
            damp: 0.5,
        };
        let filter =
            SpatializerFilter::<FreeverbModel>::open(AudioFormat::default(), cfg).expect("open");

        let samples = [1.0_f32, 0.5_f32, -1.0_f32, 0.25_f32];
        let mut bytes = Vec::with_capacity(samples.len() * 4);
        for s in samples {
            bytes.extend_from_slice(&s.to_le_bytes());
        }
        let mut frame = VlcFrame::new(bytes);
        frame.nb_samples = 2;

        let out_frame = filter.do_work(frame).expect("do_work should succeed");
        let out_samples: Vec<f32> = out_frame
            .data
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();

        // With wet=0.0 and dry=0.5 (scaled by SCALE_DRY=2.0 -> 1.0), revmodel writes
        // (input_r * SPAT_AMP) * 1.0 into both L and R channels.
        assert!((out_samples[0] - 0.5 * SPAT_AMP).abs() < 1e-6);
        assert!((out_samples[1] - 0.5 * SPAT_AMP).abs() < 1e-6);
        assert!((out_samples[2] - 0.25 * SPAT_AMP).abs() < 1e-6);
        assert!((out_samples[3] - 0.25 * SPAT_AMP).abs() < 1e-6);
    }

    #[test]
    fn callbacks_update_parameters_and_validate_types() {
        let filter = SpatializerFilter::<FreeverbModel>::open(
            AudioFormat::default(),
            SpatializerConfig::default(),
        )
        .expect("open");

        let msg = room_callback(&filter.p_sys, CFG_ROOMSIZE, &VlcValue::Void, &VlcValue::Float(0.9))
            .expect("room_callback");
        assert_eq!(msg, "room size is now 0.9");

        let msg = width_callback(&filter.p_sys, CFG_WIDTH, &VlcValue::Void, &VlcValue::Float(0.7))
            .expect("width_callback");
        assert_eq!(msg, "width is now 0.7");

        let msg = wet_callback(&filter.p_sys, CFG_WET, &VlcValue::Void, &VlcValue::Float(0.3))
            .expect("wet_callback");
        assert_eq!(msg, "'wet' value is now 0.3");

        let msg = dry_callback(&filter.p_sys, CFG_DRY, &VlcValue::Void, &VlcValue::Float(0.6))
            .expect("dry_callback");
        assert_eq!(msg, "'dry' value is now 0.6");

        let msg = damp_callback(&filter.p_sys, CFG_DAMP, &VlcValue::Void, &VlcValue::Float(0.2))
            .expect("damp_callback");
        assert_eq!(msg, "'damp' value is now 0.2");

        assert_eq!(
            filter.dispatch_callback(CFG_WET, &VlcValue::Void, &VlcValue::Int(1)),
            Err(VlcError::BadVar)
        );
        assert_eq!(
            filter.dispatch_callback("unknown-var", &VlcValue::Void, &VlcValue::Float(0.1)),
            Err(VlcError::NoVar)
        );
    }
}
