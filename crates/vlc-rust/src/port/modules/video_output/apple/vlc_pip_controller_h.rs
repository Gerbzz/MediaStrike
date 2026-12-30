//! Picture-in-Picture (PiP) controller module API for Apple platforms.
//!
//! Pure-Rust port of upstream `videolan/vlc` header:
//! `modules/video_output/apple/vlc_pip_controller.h`
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//! Authors: Maxime Chapelet <umxprime at videolabs dot io>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), matching upstream `videolan/vlc` provenance.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Header include guard constant (`VLC_PIP_CONTROLLER_H`).
pub const VLC_PIP_CONTROLLER_H: bool = true;

/// Completion callback passed to [`PipControllerMediaCallbacks::seek_by`],
/// corresponding to Apple `dispatch_block_t`.
pub type PipCompletionBlock = Box<dyn FnOnce() + Send>;

/// Lightweight object header mirroring the embedded `struct vlc_object_t obj`
/// field of `pip_controller_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipObjectMeta {
    pub object_type: &'static str,
    pub name: Option<String>,
}

impl Default for PipObjectMeta {
    fn default() -> Self {
        Self {
            object_type: "pip_controller",
            name: None,
        }
    }
}

impl PipObjectMeta {
    /// Creates metadata for a PiP controller object with an optional instance name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            object_type: "pip_controller",
            name: Some(name.into()),
        }
    }
}

/// Safe opaque handle representing a platform display layer (`void *`),
/// such as an Apple `CALayer` or `AVSampleBufferDisplayLayer`.
#[derive(Clone)]
pub struct DisplayLayer {
    id: u64,
    payload: Option<Arc<dyn Any + Send + Sync>>,
}

impl DisplayLayer {
    /// Creates a layer handle identified solely by a numeric ID.
    pub fn from_id(id: u64) -> Self {
        Self { id, payload: None }
    }

    /// Creates a layer handle carrying a type-erased safe Rust payload.
    pub fn new<T: Any + Send + Sync>(id: u64, layer: T) -> Self {
        Self {
            id,
            payload: Some(Arc::new(layer)),
        }
    }

    /// Returns the numeric layer identifier.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Attempts to downcast the attached layer payload to `T`.
    pub fn downcast_ref<T: Any>(&self) -> Option<&T> {
        self.payload.as_deref().and_then(|p| p.downcast_ref::<T>())
    }
}

impl fmt::Debug for DisplayLayer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DisplayLayer")
            .field("id", &self.id)
            .field("has_payload", &self.payload.is_some())
            .finish()
    }
}

impl PartialEq for DisplayLayer {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for DisplayLayer {}

/// Module operations implemented by an Apple Picture-in-Picture backend
/// (`struct pip_controller_operations`).
pub trait PipControllerOperations: Send {
    /// Attaches or detaches (`None`) the display layer used for PiP rendering.
    fn set_display_layer(
        &mut self,
        controller: &mut PipController,
        layer: Option<DisplayLayer>,
    );

    /// Closes and tears down the PiP controller module (`int (*close)(pip_controller_t *)`).
    fn close(&mut self, controller: &mut PipController) -> VlcResult<()>;
}

/// Display-side callbacks invoked by the PiP controller when PiP presentation state changes
/// (`struct pip_controller_display_callbacks`).
pub trait PipControllerDisplayCallbacks: Send + Sync {
    /// Notifies the display whether Picture-in-Picture mode is currently active.
    fn state_changed(&self, is_active: bool);
}

/// Media playback and timeline callbacks provided to the PiP controller
/// (`struct pip_controller_media_callbacks`).
pub trait PipControllerMediaCallbacks: Send + Sync {
    /// Requests playback start / resume.
    fn play(&self);

    /// Requests playback pause.
    fn pause(&self);

    /// Requests a relative seek by `time`, invoking `completion` once finished.
    fn seek_by(&self, time: VlcTick, completion: Option<PipCompletionBlock>);

    /// Returns total media duration, or `VLC_TICK_INVALID` if unknown.
    fn media_length(&self) -> VlcTick;

    /// Returns current playback timestamp, or `VLC_TICK_INVALID` if unavailable.
    fn media_time(&self) -> VlcTick;

    /// Returns `true` if the active media supports seeking.
    fn is_media_seekable(&self) -> bool;

    /// Returns `true` if media playback is currently active.
    fn is_media_playing(&self) -> bool;
}

/// Picture-in-Picture controller instance (`struct pip_controller_t`).
pub struct PipController {
    /// Base VLC object metadata (`struct vlc_object_t obj`).
    pub obj: PipObjectMeta,
    /// Module-private state (`void *p_sys`).
    pub sys: Option<Box<dyn Any + Send>>,
    /// Module operations table (`const struct pip_controller_operations *ops`).
    pub ops: Option<Box<dyn PipControllerOperations>>,
    /// Media control callbacks (`const struct pip_controller_media_callbacks *media_cbs`).
    pub media_cbs: Option<Arc<dyn PipControllerMediaCallbacks>>,
    /// Display state callbacks (`const struct pip_controller_display_callbacks *display_cbs`).
    pub display_cbs: Option<Arc<dyn PipControllerDisplayCallbacks>>,
    /// Optional caller-owned opaque context (`void *display_opaque`).
    pub display_opaque: Option<Box<dyn Any + Send + Sync>>,
}

impl Default for PipController {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for PipController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PipController")
            .field("obj", &self.obj)
            .field("has_sys", &self.sys.is_some())
            .field("has_ops", &self.ops.is_some())
            .field("has_media_cbs", &self.media_cbs.is_some())
            .field("has_display_cbs", &self.display_cbs.is_some())
            .field("has_display_opaque", &self.display_opaque.is_some())
            .finish()
    }
}

impl PipController {
    /// Creates an unconfigured `PipController` with default object metadata.
    pub fn new() -> Self {
        Self {
            obj: PipObjectMeta::default(),
            sys: None,
            ops: None,
            media_cbs: None,
            display_cbs: None,
            display_opaque: None,
        }
    }

    /// Creates a `PipController` preconfigured with module operations.
    pub fn with_ops(ops: Box<dyn PipControllerOperations>) -> Self {
        let mut ctrl = Self::new();
        ctrl.ops = Some(ops);
        ctrl
    }

    /// Stores module-private state (`p_sys`).
    pub fn set_sys<T: Any + Send>(&mut self, sys: T) {
        self.sys = Some(Box::new(sys));
    }

    /// Returns an immutable reference to `p_sys` if present and of type `T`.
    pub fn sys_ref<T: Any>(&self) -> Option<&T> {
        self.sys.as_deref().and_then(|s| s.downcast_ref::<T>())
    }

    /// Returns a mutable reference to `p_sys` if present and of type `T`.
    pub fn sys_mut<T: Any>(&mut self) -> Option<&mut T> {
        self.sys.as_deref_mut().and_then(|s| s.downcast_mut::<T>())
    }

    /// Removes and returns `p_sys`.
    pub fn take_sys(&mut self) -> Option<Box<dyn Any + Send>> {
        self.sys.take()
    }

    /// Stores caller-owned opaque context (`display_opaque`).
    pub fn set_display_opaque<T: Any + Send + Sync>(&mut self, opaque: T) {
        self.display_opaque = Some(Box::new(opaque));
    }

    /// Returns an immutable reference to `display_opaque` if present and of type `T`.
    pub fn display_opaque_ref<T: Any>(&self) -> Option<&T> {
        self.display_opaque
            .as_deref()
            .and_then(|o| o.downcast_ref::<T>())
    }

    /// Invokes `ops.set_display_layer(self, layer)`.
    pub fn set_display_layer(&mut self, layer: Option<DisplayLayer>) -> VlcResult<()> {
        let mut ops = self.ops.take().ok_or(VlcError::NoObj)?;
        ops.set_display_layer(self, layer);
        if self.ops.is_none() {
            self.ops = Some(ops);
        }
        Ok(())
    }

    /// Invokes `ops.close(self)`.
    pub fn close(&mut self) -> VlcResult<()> {
        let mut ops = self.ops.take().ok_or(VlcError::NoObj)?;
        let res = ops.close(self);
        if self.ops.is_none() {
            self.ops = Some(ops);
        }
        res
    }

    /// Invokes `display_cbs.state_changed(is_active)`.
    pub fn notify_state_changed(&self, is_active: bool) -> VlcResult<()> {
        let cbs = self.display_cbs.as_ref().ok_or(VlcError::NoObj)?;
        cbs.state_changed(is_active);
        Ok(())
    }

    /// Invokes `media_cbs.play()`.
    pub fn play(&self) -> VlcResult<()> {
        let cbs = self.media_cbs.as_ref().ok_or(VlcError::NoObj)?;
        cbs.play();
        Ok(())
    }

    /// Invokes `media_cbs.pause()`.
    pub fn pause(&self) -> VlcResult<()> {
        let cbs = self.media_cbs.as_ref().ok_or(VlcError::NoObj)?;
        cbs.pause();
        Ok(())
    }

    /// Invokes `media_cbs.seek_by(time, completion)`.
    pub fn seek_by(&self, time: VlcTick, completion: Option<PipCompletionBlock>) -> VlcResult<()> {
        let cbs = self.media_cbs.as_ref().ok_or(VlcError::NoObj)?;
        cbs.seek_by(time, completion);
        Ok(())
    }

    /// Invokes `media_cbs.media_length()`.
    pub fn media_length(&self) -> VlcResult<VlcTick> {
        let cbs = self.media_cbs.as_ref().ok_or(VlcError::NoObj)?;
        Ok(cbs.media_length())
    }

    /// Invokes `media_cbs.media_time()`.
    pub fn media_time(&self) -> VlcResult<VlcTick> {
        let cbs = self.media_cbs.as_ref().ok_or(VlcError::NoObj)?;
        Ok(cbs.media_time())
    }

    /// Invokes `media_cbs.is_media_seekable()`.
    pub fn is_media_seekable(&self) -> VlcResult<bool> {
        let cbs = self.media_cbs.as_ref().ok_or(VlcError::NoObj)?;
        Ok(cbs.is_media_seekable())
    }

    /// Invokes `media_cbs.is_media_playing()`.
    pub fn is_media_playing(&self) -> VlcResult<bool> {
        let cbs = self.media_cbs.as_ref().ok_or(VlcError::NoObj)?;
        Ok(cbs.is_media_playing())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};

    #[derive(Debug, Default)]
    struct MockSys {
        active_layer_id: Option<u64>,
        layer_tag: Option<String>,
        closed: bool,
    }

    struct MockOps;

    impl PipControllerOperations for MockOps {
        fn set_display_layer(
            &mut self,
            controller: &mut PipController,
            layer: Option<DisplayLayer>,
        ) {
            if let Some(sys) = controller.sys_mut::<MockSys>() {
                match layer {
                    Some(l) => {
                        sys.active_layer_id = Some(l.id());
                        sys.layer_tag = l.downcast_ref::<String>().cloned();
                    }
                    None => {
                        sys.active_layer_id = None;
                        sys.layer_tag = None;
                    }
                }
            }
        }

        fn close(&mut self, controller: &mut PipController) -> VlcResult<()> {
            let sys = controller.sys_mut::<MockSys>().ok_or(VlcError::NoObj)?;
            sys.closed = true;
            sys.active_layer_id = None;
            Ok(())
        }
    }

    struct MockMedia {
        playing: AtomicBool,
        seekable: bool,
        length: VlcTick,
        time: AtomicI64,
    }

    impl PipControllerMediaCallbacks for MockMedia {
        fn play(&self) {
            self.playing.store(true, Ordering::SeqCst);
        }

        fn pause(&self) {
            self.playing.store(false, Ordering::SeqCst);
        }

        fn seek_by(&self, delta: VlcTick, completion: Option<PipCompletionBlock>) {
            let current = self.time.load(Ordering::SeqCst);
            let next = (current + delta).clamp(0, self.length);
            self.time.store(next, Ordering::SeqCst);
            if let Some(done) = completion {
                done();
            }
        }

        fn media_length(&self) -> VlcTick {
            self.length
        }

        fn media_time(&self) -> VlcTick {
            self.time.load(Ordering::SeqCst)
        }

        fn is_media_seekable(&self) -> bool {
            self.seekable
        }

        fn is_media_playing(&self) -> bool {
            self.playing.load(Ordering::SeqCst)
        }
    }

    struct MockDisplay {
        states: Mutex<Vec<bool>>,
    }

    impl PipControllerDisplayCallbacks for MockDisplay {
        fn state_changed(&self, is_active: bool) {
            self.states.lock().unwrap().push(is_active);
        }
    }

    #[test]
    fn defaults_and_missing_callbacks_return_no_obj() {
        assert!(VLC_PIP_CONTROLLER_H);
        let mut ctrl = PipController::new();
        assert_eq!(ctrl.obj.object_type, "pip_controller");
        assert_eq!(ctrl.set_display_layer(None), Err(VlcError::NoObj));
        assert_eq!(ctrl.close(), Err(VlcError::NoObj));
        assert_eq!(ctrl.play(), Err(VlcError::NoObj));
        assert_eq!(ctrl.media_time(), Err(VlcError::NoObj));
        assert_eq!(ctrl.notify_state_changed(true), Err(VlcError::NoObj));
    }

    #[test]
    fn display_layer_lifecycle_and_close() {
        let mut ctrl = PipController::with_ops(Box::new(MockOps));
        ctrl.obj = PipObjectMeta::new("apple_pip");
        ctrl.set_sys(MockSys::default());

        let layer = DisplayLayer::new(42, String::from("AVSampleBufferDisplayLayer"));
        assert_eq!(layer.id(), 42);
        assert_eq!(
            layer.downcast_ref::<String>().map(String::as_str),
            Some("AVSampleBufferDisplayLayer")
        );

        ctrl.set_display_layer(Some(layer)).unwrap();
        {
            let sys = ctrl.sys_ref::<MockSys>().unwrap();
            assert_eq!(sys.active_layer_id, Some(42));
            assert_eq!(
                sys.layer_tag.as_deref(),
                Some("AVSampleBufferDisplayLayer")
            );
            assert!(!sys.closed);
        }

        ctrl.set_display_layer(None).unwrap();
        assert_eq!(ctrl.sys_ref::<MockSys>().unwrap().active_layer_id, None);

        ctrl.close().unwrap();
        assert!(ctrl.sys_ref::<MockSys>().unwrap().closed);
    }

    #[test]
    fn media_callbacks_and_seek_completion() {
        let mut ctrl = PipController::new();
        ctrl.media_cbs = Some(Arc::new(MockMedia {
            playing: AtomicBool::new(false),
            seekable: true,
            length: vlc_tick_from_sec(120),
            time: AtomicI64::new(vlc_tick_from_sec(10)),
        }));

        assert!(!ctrl.is_media_playing().unwrap());
        assert!(ctrl.is_media_seekable().unwrap());
        assert_eq!(ctrl.media_length().unwrap(), vlc_tick_from_sec(120));

        ctrl.play().unwrap();
        assert!(ctrl.is_media_playing().unwrap());

        let completed = Arc::new(AtomicBool::new(false));
        let completed_flag = Arc::clone(&completed);
        ctrl.seek_by(
            vlc_tick_from_sec(15),
            Some(Box::new(move || {
                completed_flag.store(true, Ordering::SeqCst);
            })),
        )
        .unwrap();

        assert!(completed.load(Ordering::SeqCst));
        assert_eq!(ctrl.media_time().unwrap(), vlc_tick_from_sec(25));

        ctrl.pause().unwrap();
        assert!(!ctrl.is_media_playing().unwrap());
    }

    #[test]
    fn display_callbacks_and_opaque_context() {
        let display = Arc::new(MockDisplay {
            states: Mutex::new(Vec::new()),
        });
        let mut ctrl = PipController::new();
        ctrl.display_cbs = Some(display.clone());
        ctrl.set_display_opaque("vout_apple_ctx".to_string());

        ctrl.notify_state_changed(true).unwrap();
        ctrl.notify_state_changed(false).unwrap();

        assert_eq!(*display.states.lock().unwrap(), vec![true, false]);
        assert_eq!(
            ctrl.display_opaque_ref::<String>().map(String::as_str),
            Some("vout_apple_ctx")
        );
    }
}
