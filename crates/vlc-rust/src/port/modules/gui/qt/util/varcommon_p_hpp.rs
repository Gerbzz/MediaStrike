//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/varcommon_p.hpp`.
//!
//! Upstream provenance: `modules/gui/qt/util/varcommon_p.hpp`
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Licensed under GPL-2.0-or-later (project provenance: LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! Provides polymorphic object-holder abstractions (`VlcObjectHolder` and typed
//! `VlcObjectHolderImpl<T>` specializations) for `VoutThread` (`vout_thread_t`),
//! `AudioOutput` (`audio_output_t`), `QtIntf` (`qt_intf_t`), and `VlcObject`
//! (`vlc_object_t`), preserving upstream reference-counting (`hold`/`release`)
//! versus non-owning handle semantics in safe pure Rust.

use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Weak};

use crate::prelude::*;

/// Identifies the concrete upstream VLC object family held by a [`VlcObject`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcObjectKind {
    Generic,
    VoutThread,
    AudioOutput,
    QtIntf,
}

/// Pure-Rust representation of an upstream `vlc_object_t` base header.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcObject {
    id: u64,
    kind: VlcObjectKind,
    type_name: &'static str,
}

impl VlcObject {
    /// Creates a new VLC object descriptor.
    pub const fn new(id: u64, kind: VlcObjectKind, type_name: &'static str) -> Self {
        Self { id, kind, type_name }
    }

    /// Creates a generic `vlc_object_t` descriptor.
    pub const fn generic(id: u64) -> Self {
        Self::new(id, VlcObjectKind::Generic, "vlc_object_t")
    }

    /// Returns the numeric object identifier.
    pub const fn id(&self) -> u64 {
        self.id
    }

    /// Returns the object family kind.
    pub const fn kind(&self) -> VlcObjectKind {
        self.kind
    }

    /// Returns the upstream C type name for diagnostics.
    pub const fn type_name(&self) -> &'static str {
        self.type_name
    }
}

fn increment_hold(counter: &AtomicUsize) {
    counter.fetch_add(1, Ordering::AcqRel);
}

fn decrement_hold(counter: &AtomicUsize) {
    let _ = counter.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
        Some(n.saturating_sub(1))
    });
}

/// Trait abstracting upstream VLC intrusive hold/release reference counting
/// used by `vlc::vlc_shared_data_ptr`.
pub trait VlcHoldable {
    /// Increments the object's hold count (mirrors `vout_Hold` / `aout_Hold`).
    fn hold(&self);

    /// Decrements the object's hold count (mirrors `vout_Release` / `aout_Release`).
    fn release(&self);

    /// Returns the current hold count.
    fn hold_count(&self) -> usize;

    /// Returns the underlying `vlc_object_t` base representation (`VLC_OBJECT`).
    fn as_vlc_object(&self) -> &Arc<VlcObject>;
}

/// Pure-Rust representation of `vout_thread_t` with explicit `vout_Hold`/`vout_Release` tracking.
#[derive(Debug)]
pub struct VoutThread {
    object: Arc<VlcObject>,
    holds: AtomicUsize,
}

impl VoutThread {
    /// Creates a new video output object with an initial hold count of `1`.
    pub fn new(id: u64) -> Self {
        Self {
            object: Arc::new(VlcObject::new(id, VlcObjectKind::VoutThread, "vout_thread_t")),
            holds: AtomicUsize::new(1),
        }
    }

    /// Returns the underlying `VlcObject` handle.
    pub fn vlc_object(&self) -> &Arc<VlcObject> {
        &self.object
    }
}

impl VlcHoldable for VoutThread {
    fn hold(&self) {
        increment_hold(&self.holds);
    }

    fn release(&self) {
        decrement_hold(&self.holds);
    }

    fn hold_count(&self) -> usize {
        self.holds.load(Ordering::Acquire)
    }

    fn as_vlc_object(&self) -> &Arc<VlcObject> {
        &self.object
    }
}

/// Equivalent of upstream `VLCObjectHolderImpl<vout_thread_t>::obj_hold`.
pub fn vout_hold(obj: &VoutThread) {
    obj.hold();
}

/// Equivalent of upstream `VLCObjectHolderImpl<vout_thread_t>::obj_release`.
pub fn vout_release(obj: &VoutThread) {
    obj.release();
}

/// Pure-Rust representation of `audio_output_t` with explicit `aout_Hold`/`aout_Release` tracking.
#[derive(Debug)]
pub struct AudioOutput {
    object: Arc<VlcObject>,
    holds: AtomicUsize,
}

impl AudioOutput {
    /// Creates a new audio output object with an initial hold count of `1`.
    pub fn new(id: u64) -> Self {
        Self {
            object: Arc::new(VlcObject::new(id, VlcObjectKind::AudioOutput, "audio_output_t")),
            holds: AtomicUsize::new(1),
        }
    }

    /// Returns the underlying `VlcObject` handle.
    pub fn vlc_object(&self) -> &Arc<VlcObject> {
        &self.object
    }
}

impl VlcHoldable for AudioOutput {
    fn hold(&self) {
        increment_hold(&self.holds);
    }

    fn release(&self) {
        decrement_hold(&self.holds);
    }

    fn hold_count(&self) -> usize {
        self.holds.load(Ordering::Acquire)
    }

    fn as_vlc_object(&self) -> &Arc<VlcObject> {
        &self.object
    }
}

/// Equivalent of upstream `VLCObjectHolderImpl<audio_output_t>::obj_hold`.
pub fn aout_hold(obj: &AudioOutput) {
    obj.hold();
}

/// Equivalent of upstream `VLCObjectHolderImpl<audio_output_t>::obj_release`.
pub fn aout_release(obj: &AudioOutput) {
    obj.release();
}

/// Pure-Rust representation of `qt_intf_t` (non-refcounted Qt interface object).
#[derive(Debug)]
pub struct QtIntf {
    object: Arc<VlcObject>,
}

impl QtIntf {
    /// Creates a new Qt interface object descriptor.
    pub fn new(id: u64) -> Self {
        Self {
            object: Arc::new(VlcObject::new(id, VlcObjectKind::QtIntf, "qt_intf_t")),
        }
    }

    /// Returns the underlying `VlcObject` handle.
    pub fn vlc_object(&self) -> &Arc<VlcObject> {
        &self.object
    }
}

/// Safe RAII smart-pointer equivalent of `::vlc::vlc_shared_data_ptr<T, &obj_hold, &obj_release>`.
pub struct VlcSharedDataPtr<T: VlcHoldable> {
    inner: Option<Arc<T>>,
}

impl<T: VlcHoldable> VlcSharedDataPtr<T> {
    /// Constructs a shared pointer, calling `hold()` if `obj` is `Some`.
    pub fn new(obj: Option<Arc<T>>) -> Self {
        Self::with_hold(obj, true)
    }

    /// Constructs a shared pointer, optionally acquiring a hold on `obj`.
    pub fn with_hold(obj: Option<Arc<T>>, hold: bool) -> Self {
        if hold {
            if let Some(ref inner) = obj {
                inner.hold();
            }
        }
        Self { inner: obj }
    }

    /// Returns a reference to the held object if non-null.
    pub fn get(&self) -> Option<&Arc<T>> {
        self.inner.as_ref()
    }

    /// Replaces the held object, releasing any previous object and optionally holding the new one.
    pub fn reset(&mut self, obj: Option<Arc<T>>, hold: bool) {
        if let Some(prev) = self.inner.take() {
            prev.release();
        }
        if hold {
            if let Some(ref next) = obj {
                next.hold();
            }
        }
        self.inner = obj;
    }

    /// Releases any held object and resets the pointer to empty (`NULL`).
    pub fn clear(&mut self) {
        self.reset(None, false);
    }

    /// Returns `true` when no object is held.
    pub fn is_empty(&self) -> bool {
        self.inner.is_none()
    }
}

impl<T: VlcHoldable> Default for VlcSharedDataPtr<T> {
    fn default() -> Self {
        Self { inner: None }
    }
}

impl<T: VlcHoldable> Clone for VlcSharedDataPtr<T> {
    fn clone(&self) -> Self {
        Self::with_hold(self.inner.clone(), true)
    }
}

impl<T: VlcHoldable> Drop for VlcSharedDataPtr<T> {
    fn drop(&mut self) {
        if let Some(prev) = self.inner.take() {
            prev.release();
        }
    }
}

impl<T: VlcHoldable + fmt::Debug> fmt::Debug for VlcSharedDataPtr<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcSharedDataPtr")
            .field("inner", &self.inner)
            .finish()
    }
}

/// Polymorphic base interface mirroring upstream `struct VLCObjectHolder`.
///
/// Methods that are invalid for a concrete specialization return `Err(VlcError::Unsupported(_))`
/// rather than triggering an abort (`assert(false)` in C++).
pub trait VlcObjectHolder {
    /// Returns the held `VlcObject` if present (`VLC_OBJECT(m_object)`).
    fn get(&self) -> Option<Arc<VlcObject>>;

    /// Resets the holder with a `VoutThread` (`vout_thread_t*`).
    fn reset_vout(&mut self, _vout: Option<Arc<VoutThread>>, _hold: bool) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "VlcObjectHolder::reset_vout called on incompatible holder".into(),
        ))
    }

    /// Resets the holder with an `AudioOutput` (`audio_output_t*`).
    fn reset_aout(&mut self, _aout: Option<Arc<AudioOutput>>, _hold: bool) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "VlcObjectHolder::reset_aout called on incompatible holder".into(),
        ))
    }

    /// Resets the holder with a generic non-owning `VlcObject` (`vlc_object_t*`).
    fn reset_object(&mut self, _obj: Option<Weak<VlcObject>>, _hold: bool) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "VlcObjectHolder::reset_object called on incompatible holder".into(),
        ))
    }

    /// Resets the holder with a non-owning `QtIntf` (`qt_intf_t*`).
    fn reset_qt_intf(&mut self, _intf: Option<Weak<QtIntf>>, _hold: bool) -> VlcResult<()> {
        Err(VlcError::Unsupported(
            "VlcObjectHolder::reset_qt_intf called on incompatible holder".into(),
        ))
    }

    /// Clears the held object reference.
    fn clear(&mut self) {}

    /// Mirrors `VLCObjectHolder::operator bool() const { return get() != nullptr; }`.
    fn is_valid(&self) -> bool {
        self.get().is_some()
    }
}

/// Maps each supported target type `T` to its internal storage representation in
/// [`VlcObjectHolderImpl<T>`].
pub trait VlcHolderStorage: Sized {
    type Storage: fmt::Debug;
}

impl VlcHolderStorage for VoutThread {
    type Storage = VlcSharedDataPtr<VoutThread>;
}

impl VlcHolderStorage for AudioOutput {
    type Storage = VlcSharedDataPtr<AudioOutput>;
}

impl VlcHolderStorage for QtIntf {
    type Storage = Option<Weak<QtIntf>>;
}

impl VlcHolderStorage for VlcObject {
    type Storage = Option<Weak<VlcObject>>;
}

/// Generic typed holder mirroring `template<typename T> struct VLCObjectHolderImpl`.
#[derive(Debug)]
pub struct VlcObjectHolderImpl<T: VlcHolderStorage> {
    object: T::Storage,
}

impl VlcObjectHolderImpl<VoutThread> {
    /// Creates a `vout_thread_t` holder, holding `vout` if `Some`.
    pub fn new(vout: Option<Arc<VoutThread>>) -> Self {
        Self {
            object: VlcSharedDataPtr::new(vout),
        }
    }

    /// Returns a reference to the underlying `VoutThread` if present.
    pub fn vout(&self) -> Option<&Arc<VoutThread>> {
        self.object.get()
    }
}

impl Default for VlcObjectHolderImpl<VoutThread> {
    fn default() -> Self {
        Self::new(None)
    }
}

impl VlcObjectHolder for VlcObjectHolderImpl<VoutThread> {
    fn get(&self) -> Option<Arc<VlcObject>> {
        self.object
            .get()
            .map(|vout| Arc::clone(vout.as_vlc_object()))
    }

    fn reset_vout(&mut self, vout: Option<Arc<VoutThread>>, hold: bool) -> VlcResult<()> {
        self.object.reset(vout, hold);
        Ok(())
    }

    fn clear(&mut self) {
        self.object.clear();
    }
}

impl VlcObjectHolderImpl<QtIntf> {
    /// Creates a non-owning `qt_intf_t` holder.
    pub fn new(intf: Option<Weak<QtIntf>>) -> Self {
        Self { object: intf }
    }
}

impl Default for VlcObjectHolderImpl<QtIntf> {
    fn default() -> Self {
        Self::new(None)
    }
}

impl VlcObjectHolder for VlcObjectHolderImpl<QtIntf> {
    fn get(&self) -> Option<Arc<VlcObject>> {
        self.object
            .as_ref()
            .and_then(Weak::upgrade)
            .map(|intf| Arc::clone(intf.vlc_object()))
    }

    fn reset_qt_intf(&mut self, intf: Option<Weak<QtIntf>>, _hold: bool) -> VlcResult<()> {
        self.object = intf;
        Ok(())
    }

    fn clear(&mut self) {
        self.object = None;
    }
}

impl VlcObjectHolderImpl<AudioOutput> {
    /// Creates an `audio_output_t` holder, holding `aout` if `Some`.
    pub fn new(aout: Option<Arc<AudioOutput>>) -> Self {
        Self {
            object: VlcSharedDataPtr::new(aout),
        }
    }

    /// Returns a reference to the underlying `AudioOutput` if present.
    pub fn aout(&self) -> Option<&Arc<AudioOutput>> {
        self.object.get()
    }
}

impl Default for VlcObjectHolderImpl<AudioOutput> {
    fn default() -> Self {
        Self::new(None)
    }
}

impl VlcObjectHolder for VlcObjectHolderImpl<AudioOutput> {
    fn get(&self) -> Option<Arc<VlcObject>> {
        self.object
            .get()
            .map(|aout| Arc::clone(aout.as_vlc_object()))
    }

    fn reset_aout(&mut self, aout: Option<Arc<AudioOutput>>, hold: bool) -> VlcResult<()> {
        self.object.reset(aout, hold);
        Ok(())
    }

    fn clear(&mut self) {
        self.object.clear();
    }
}

impl VlcObjectHolderImpl<VlcObject> {
    /// Creates a non-owning generic `vlc_object_t` holder.
    pub fn new(obj: Option<Weak<VlcObject>>) -> Self {
        Self { object: obj }
    }
}

impl Default for VlcObjectHolderImpl<VlcObject> {
    fn default() -> Self {
        Self::new(None)
    }
}

impl VlcObjectHolder for VlcObjectHolderImpl<VlcObject> {
    fn get(&self) -> Option<Arc<VlcObject>> {
        self.object.as_ref().and_then(Weak::upgrade)
    }

    fn reset_object(&mut self, obj: Option<Weak<VlcObject>>, _hold: bool) -> VlcResult<()> {
        self.object = obj;
        Ok(())
    }

    fn clear(&mut self) {
        self.object = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vout_holder_tracks_hold_and_release() {
        let vout = Arc::new(VoutThread::new(42));
        assert_eq!(vout.hold_count(), 1);

        let mut holder = VlcObjectHolderImpl::<VoutThread>::new(Some(Arc::clone(&vout)));
        assert!(holder.is_valid());
        assert_eq!(vout.hold_count(), 2);
        assert_eq!(holder.get().unwrap().id(), 42);
        assert_eq!(holder.get().unwrap().kind(), VlcObjectKind::VoutThread);

        holder.clear();
        assert!(!holder.is_valid());
        assert_eq!(vout.hold_count(), 1);

        // Adopt an already-held reference (`hold = false`) and ensure drop releases it.
        vout_hold(&vout);
        assert_eq!(vout.hold_count(), 2);
        holder.reset_vout(Some(Arc::clone(&vout)), false).unwrap();
        assert_eq!(vout.hold_count(), 2);
        drop(holder);
        assert_eq!(vout.hold_count(), 1);
    }

    #[test]
    fn aout_holder_tracks_hold_and_type_checks() {
        let aout = Arc::new(AudioOutput::new(7));
        let mut holder: Box<dyn VlcObjectHolder> =
            Box::new(VlcObjectHolderImpl::<AudioOutput>::new(None));
        assert!(!holder.is_valid());

        assert!(matches!(
            holder.reset_vout(None, true),
            Err(VlcError::Unsupported(_))
        ));

        holder.reset_aout(Some(Arc::clone(&aout)), true).unwrap();
        assert!(holder.is_valid());
        assert_eq!(aout.hold_count(), 2);
        assert_eq!(holder.get().unwrap().kind(), VlcObjectKind::AudioOutput);

        holder.clear();
        assert!(!holder.is_valid());
        assert_eq!(aout.hold_count(), 1);
    }

    #[test]
    fn non_owning_qt_intf_and_generic_object_holders() {
        let intf = Arc::new(QtIntf::new(100));
        let mut qt_holder = VlcObjectHolderImpl::<QtIntf>::new(Some(Arc::downgrade(&intf)));
        assert!(qt_holder.is_valid());
        assert_eq!(qt_holder.get().unwrap().kind(), VlcObjectKind::QtIntf);
        qt_holder.clear();
        assert!(!qt_holder.is_valid());

        qt_holder.reset_qt_intf(Some(Arc::downgrade(&intf)), true).unwrap();
        assert!(qt_holder.is_valid());
        drop(intf);
        assert!(!qt_holder.is_valid());

        let obj = Arc::new(VlcObject::generic(200));
        let mut obj_holder = VlcObjectHolderImpl::<VlcObject>::default();
        assert!(!obj_holder.is_valid());
        obj_holder.reset_object(Some(Arc::downgrade(&obj)), false).unwrap();
        assert_eq!(obj_holder.get().unwrap().id(), 200);
        obj_holder.clear();
        assert!(!obj_holder.is_valid());
    }
}
