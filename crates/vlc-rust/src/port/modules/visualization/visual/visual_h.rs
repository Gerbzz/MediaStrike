//! Pure-Rust port of `videolan/vlc` header `modules/visualization/visual/visual.h`.
//!
//! Original upstream file: `modules/visualization/visual/visual.h`
//! Copyright (C) 2002-2009 VLC authors and VideoLAN
//! Authors: Clément Stenac <zorglub@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License as published by the Free Software
//! Foundation; either version 2.1 of the License, or (at your option) any later version
//! (LGPL-2.1-or-later).

use std::any::Any;
use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Maximum byte length (including NUL terminator in C) of `visual_cb_t::name` (`char name[16]`).
pub const VISUAL_EFFECT_NAME_MAX: usize = 16;

/// Lightweight safe representation of a `vlc_object_t` context passed to visualization effects.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VisualObject {
    pub vars: HashMap<String, VlcValue>,
}

impl VisualObject {
    /// Creates an empty `VisualObject`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts or updates a named VLC variable on the object.
    pub fn set_var(&mut self, name: impl Into<String>, value: VlcValue) {
        self.vars.insert(name.into(), value);
    }

    /// Retrieves a named VLC variable from the object.
    pub fn get_var(&self, name: &str) -> Option<&VlcValue> {
        self.vars.get(name)
    }

    /// Convenience accessor for integer variables (`var_InheritInteger` / `var_GetInteger`).
    pub fn get_int(&self, name: &str) -> Option<i64> {
        match self.vars.get(name) {
            Some(VlcValue::Int(v)) => Some(*v),
            _ => None,
        }
    }

    /// Convenience accessor for string variables (`var_InheritString` / `var_GetString`).
    pub fn get_str(&self, name: &str) -> Option<&str> {
        match self.vars.get(name) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// A single pixel plane within a [`VisualPicture`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualPlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

impl VisualPlane {
    /// Allocates a zero-initialized plane of `lines` rows by `pitch` bytes per row.
    pub fn new(lines: usize, pitch: usize) -> VlcResult<Self> {
        let len = lines
            .checked_mul(pitch)
            .ok_or_else(|| VlcError::InvalidArg("plane dimensions overflow".to_owned()))?;
        Ok(Self {
            pixels: vec![0u8; len],
            pitch,
            lines,
            visible_pitch: pitch,
            visible_lines: lines,
        })
    }
}

/// Safe pure-Rust representation of `picture_t` passed to visualization effect callbacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisualPicture {
    pub chroma: VlcFourcc,
    pub width: usize,
    pub height: usize,
    pub date: VlcTick,
    pub planes: Vec<VisualPlane>,
}

impl VisualPicture {
    /// Creates an empty picture descriptor with the given chroma and dimensions.
    pub fn new(chroma: VlcFourcc, width: usize, height: usize) -> Self {
        Self {
            chroma,
            width,
            height,
            date: VLC_TICK_INVALID,
            planes: Vec::new(),
        }
    }

    /// Allocates a standard 3-plane planar 4:2:0 (`I420`) picture buffer.
    pub fn new_i420(width: usize, height: usize) -> VlcResult<Self> {
        let uv_w = width.div_ceil(2);
        let uv_h = height.div_ceil(2);
        let y_plane = VisualPlane::new(height, width)?;
        let u_plane = VisualPlane::new(uv_h, uv_w)?;
        let v_plane = VisualPlane::new(uv_h, uv_w)?;
        Ok(Self {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width,
            height,
            date: VLC_TICK_INVALID,
            planes: vec![y_plane, u_plane, v_plane],
        })
    }

    /// Allocates a single packed-pixel plane picture buffer.
    pub fn new_packed(chroma: VlcFourcc, width: usize, height: usize, bpp: usize) -> VlcResult<Self> {
        let pitch = width
            .checked_mul(bpp)
            .ok_or_else(|| VlcError::InvalidArg("packed pitch overflow".to_owned()))?;
        let plane = VisualPlane::new(height, pitch)?;
        Ok(Self {
            chroma,
            width,
            height,
            date: VLC_TICK_INVALID,
            planes: vec![plane],
        })
    }
}

/// Callback invoked per audio block to render a visualization frame (`visual_run_t`).
///
/// Maps C signature:
/// `typedef int (*visual_run_t)(visual_effect_t *, vlc_object_t *, const block_t *, picture_t *);`
pub type VisualRunFn = fn(
    effect: &mut VisualEffect,
    obj: &mut VisualObject,
    block: &VlcFrame,
    picture: &mut VisualPicture,
) -> VlcResult<()>;

/// Cleanup callback invoked to release effect-private state (`visual_free_t`).
///
/// Maps C signature:
/// `typedef void (*visual_free_t)(void *);`
pub type VisualFreeFn = fn(data: Box<dyn Any + Send + Sync>);

/// Per-effect runtime state and geometry (`struct visual_effect_t`).
pub struct VisualEffect {
    /// Render callback (`pf_run`).
    pub pf_run: Option<VisualRunFn>,
    /// Optional private state cleanup callback (`pf_free`).
    pub pf_free: Option<VisualFreeFn>,
    /// Type-erased private effect data (`p_data`).
    pub p_data: Option<Box<dyn Any + Send + Sync>>,
    /// Target picture width in pixels (`i_width`).
    pub i_width: i32,
    /// Target picture height in pixels (`i_height`).
    pub i_height: i32,
    /// Number of audio channels (`i_nb_chans`).
    pub i_nb_chans: i32,
    /// Left channel index (`i_idx_left`).
    pub i_idx_left: i32,
    /// Right channel index (`i_idx_right`).
    pub i_idx_right: i32,
}

impl VisualEffect {
    /// Creates a new `VisualEffect` with validated dimensions and default channel mapping.
    pub fn new(width: i32, height: i32, nb_chans: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "visual effect dimensions must be non-negative (got {width}x{height})"
            )));
        }
        if nb_chans < 0 {
            return Err(VlcError::InvalidArg(format!(
                "visual effect channel count must be non-negative (got {nb_chans})"
            )));
        }
        let right = if nb_chans > 1 { 1 } else { 0 };
        Ok(Self {
            pf_run: None,
            pf_free: None,
            p_data: None,
            i_width: width,
            i_height: height,
            i_nb_chans: nb_chans,
            i_idx_left: 0,
            i_idx_right: right,
        })
    }

    /// Creates a new `VisualEffect` bound to the given callbacks.
    pub fn with_callbacks(
        width: i32,
        height: i32,
        nb_chans: i32,
        pf_run: VisualRunFn,
        pf_free: Option<VisualFreeFn>,
    ) -> VlcResult<Self> {
        let mut effect = Self::new(width, height, nb_chans)?;
        effect.pf_run = Some(pf_run);
        effect.pf_free = pf_free;
        Ok(effect)
    }

    /// Sets `i_idx_left` and `i_idx_right`, verifying they fall within `[0, i_nb_chans)` when channels exist.
    pub fn set_channel_indices(&mut self, left: i32, right: i32) -> VlcResult<()> {
        if self.i_nb_chans <= 0 {
            return Err(VlcError::InvalidArg(
                "cannot set channel indices when i_nb_chans <= 0".to_owned(),
            ));
        }
        if left < 0 || left >= self.i_nb_chans || right < 0 || right >= self.i_nb_chans {
            return Err(VlcError::InvalidArg(format!(
                "channel indices ({left}, {right}) out of range for {0} channels",
                self.i_nb_chans
            )));
        }
        self.i_idx_left = left;
        self.i_idx_right = right;
        Ok(())
    }

    /// Stores private effect state in `p_data`, freeing any previously stored state first.
    pub fn set_data<T: Any + Send + Sync>(&mut self, data: T) {
        self.free_data();
        self.p_data = Some(Box::new(data));
    }

    /// Borrows typed private effect state from `p_data`.
    pub fn data_ref<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.p_data.as_deref().and_then(|d| d.downcast_ref::<T>())
    }

    /// Mutably borrows typed private effect state from `p_data`.
    pub fn data_mut<T: Any + Send + Sync>(&mut self) -> Option<&mut T> {
        self.p_data.as_deref_mut().and_then(|d| d.downcast_mut::<T>())
    }

    /// Releases `p_data` using `pf_free` if registered, or by dropping it otherwise.
    pub fn free_data(&mut self) {
        if let Some(data) = self.p_data.take() {
            if let Some(free_fn) = self.pf_free {
                free_fn(data);
            }
        }
    }

    /// Executes `pf_run` with the given object, audio block, and target picture.
    pub fn run(
        &mut self,
        obj: &mut VisualObject,
        block: &VlcFrame,
        picture: &mut VisualPicture,
    ) -> VlcResult<()> {
        let run_cb = self
            .pf_run
            .ok_or_else(|| VlcError::Unsupported("visual effect has no pf_run callback".to_owned()))?;
        run_cb(self, obj, block, picture)
    }
}

impl Drop for VisualEffect {
    fn drop(&mut self) {
        self.free_data();
    }
}

impl fmt::Debug for VisualEffect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VisualEffect")
            .field("has_pf_run", &self.pf_run.is_some())
            .field("has_pf_free", &self.pf_free.is_some())
            .field("has_p_data", &self.p_data.is_some())
            .field("i_width", &self.i_width)
            .field("i_height", &self.i_height)
            .field("i_nb_chans", &self.i_nb_chans)
            .field("i_idx_left", &self.i_idx_left)
            .field("i_idx_right", &self.i_idx_right)
            .finish()
    }
}

/// Descriptor entry in the visualization effect callback table (`struct visual_cb_t`).
///
/// Upstream `visual.h` declares:
/// ```c
/// extern const struct visual_cb_t {
///     char name[16];
///     visual_run_t run_cb;
///     visual_free_t free_cb;
/// } effectv[];
/// extern const unsigned effectc;
/// ```
#[derive(Copy, Clone)]
pub struct VisualCb {
    /// Effect name (bounded by [`VISUAL_EFFECT_NAME_MAX`] including NUL in C, i.e. <= 15 bytes).
    pub name: &'static str,
    /// Effect frame render callback (`run_cb`).
    pub run_cb: VisualRunFn,
    /// Optional effect state destructor (`free_cb`).
    pub free_cb: Option<VisualFreeFn>,
}

impl VisualCb {
    /// Creates a new `VisualCb` entry.
    pub const fn new(
        name: &'static str,
        run_cb: VisualRunFn,
        free_cb: Option<VisualFreeFn>,
    ) -> Self {
        Self {
            name,
            run_cb,
            free_cb,
        }
    }

    /// Returns `true` if `name` fits within `char name[16]` (at most 15 non-NUL bytes).
    pub const fn has_valid_c_name(&self) -> bool {
        self.name.len() < VISUAL_EFFECT_NAME_MAX
    }

    /// Encodes `name` into a fixed 16-byte NUL-terminated buffer matching `char name[16]`.
    pub fn to_fixed_name(&self) -> VlcResult<[u8; VISUAL_EFFECT_NAME_MAX]> {
        let bytes = self.name.as_bytes();
        if bytes.len() >= VISUAL_EFFECT_NAME_MAX {
            return Err(VlcError::InvalidArg(format!(
                "visual effect name {:?} exceeds {} byte limit",
                self.name,
                VISUAL_EFFECT_NAME_MAX - 1
            )));
        }
        if bytes.contains(&0) {
            return Err(VlcError::InvalidArg(
                "visual effect name must not contain interior NUL bytes".to_owned(),
            ));
        }
        let mut buf = [0u8; VISUAL_EFFECT_NAME_MAX];
        buf[..bytes.len()].copy_from_slice(bytes);
        Ok(buf)
    }

    /// Instantiates a [`VisualEffect`] configured with this entry's `run_cb` and `free_cb`.
    pub fn instantiate(&self, width: i32, height: i32, nb_chans: i32) -> VlcResult<VisualEffect> {
        VisualEffect::with_callbacks(width, height, nb_chans, self.run_cb, self.free_cb)
    }
}

impl fmt::Debug for VisualCb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VisualCb")
            .field("name", &self.name)
            .field("has_free_cb", &self.free_cb.is_some())
            .finish()
    }
}

/// Looks up an effect descriptor by exact name in a `visual_cb_t` table (`effectv[]`).
pub fn find_effect<'a>(effectv: &'a [VisualCb], name: &str) -> Option<&'a VisualCb> {
    effectv.iter().find(|entry| entry.name == name)
}

/// Returns the number of entries in an effect table (`effectc`).
pub const fn effect_count(effectv: &[VisualCb]) -> usize {
    effectv.len()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    static FREE_CALLS: AtomicUsize = AtomicUsize::new(0);

    #[derive(Debug, Default)]
    struct DummyState {
        calls: usize,
    }

    fn dummy_run(
        effect: &mut VisualEffect,
        _obj: &mut VisualObject,
        block: &VlcFrame,
        picture: &mut VisualPicture,
    ) -> VlcResult<()> {
        if effect.data_ref::<DummyState>().is_none() {
            effect.set_data(DummyState::default());
        }
        if let Some(state) = effect.data_mut::<DummyState>() {
            state.calls += 1;
        }
        if let Some(plane) = picture.planes.first_mut() {
            if let Some(first_px) = plane.pixels.first_mut() {
                *first_px = block.data.first().copied().unwrap_or(0);
            }
        }
        Ok(())
    }

    fn dummy_free(_data: Box<dyn Any + Send + Sync>) {
        FREE_CALLS.fetch_add(1, Ordering::SeqCst);
    }

    #[test]
    fn effect_table_lookup_and_fixed_name() {
        const TABLE: &[VisualCb] = &[
            VisualCb::new("scope", dummy_run, Some(dummy_free)),
            VisualCb::new("spectrum", dummy_run, None),
        ];

        assert_eq!(effect_count(TABLE), 2);
        let scope = find_effect(TABLE, "scope").expect("scope effect should exist");
        assert!(scope.has_valid_c_name());
        let fixed = scope.to_fixed_name().expect("fixed name fits 16 bytes");
        assert_eq!(&fixed[..6], b"scope\0");
        assert!(find_effect(TABLE, "missing").is_none());

        let too_long = VisualCb::new("0123456789abcdef", dummy_run, None);
        assert!(!too_long.has_valid_c_name());
        assert!(too_long.to_fixed_name().is_err());
    }

    #[test]
    fn effect_lifecycle_run_and_free_callback() {
        let before = FREE_CALLS.load(Ordering::SeqCst);
        let cb = VisualCb::new("scope", dummy_run, Some(dummy_free));
        let mut obj = VisualObject::new();
        obj.set_var("effect-width", VlcValue::Int(64));
        let block = VlcFrame::new(vec![42, 99]);
        let mut pic = VisualPicture::new_i420(64, 32).expect("valid I420 picture");

        {
            let mut effect = cb.instantiate(64, 32, 2).expect("valid visual effect");
            assert_eq!(effect.i_idx_left, 0);
            assert_eq!(effect.i_idx_right, 1);

            effect.run(&mut obj, &block, &mut pic).expect("run succeeds");
            assert_eq!(pic.planes[0].pixels[0], 42);
            assert_eq!(effect.data_ref::<DummyState>().map(|s| s.calls), Some(1));
        }

        assert_eq!(FREE_CALLS.load(Ordering::SeqCst), before + 1);
    }

    #[test]
    fn channel_index_and_dimension_validation() {
        assert!(VisualEffect::new(-1, 480, 2).is_err());
        assert!(VisualEffect::new(640, 480, -2).is_err());

        let mut mono = VisualEffect::new(320, 240, 1).expect("valid mono effect");
        assert_eq!(mono.i_idx_left, 0);
        assert_eq!(mono.i_idx_right, 0);
        assert!(mono.set_channel_indices(0, 1).is_err());

        let mut stereo = VisualEffect::new(320, 240, 2).expect("valid stereo effect");
        stereo
            .set_channel_indices(1, 0)
            .expect("swapping L/R within range succeeds");
        assert_eq!(stereo.i_idx_left, 1);
        assert_eq!(stereo.i_idx_right, 0);

        let mut empty = VisualEffect::new(320, 240, 0).expect("valid 0-chan effect");
        let mut obj = VisualObject::new();
        let block = VlcFrame::new(vec![]);
        let mut pic = VisualPicture::new_packed(VlcFourcc::from_bytes(*b"RV32"), 4, 4, 4)
            .expect("valid packed picture");
        assert!(matches!(
            empty.run(&mut obj, &block, &mut pic),
            Err(VlcError::Unsupported(_))
        ));
    }
}
