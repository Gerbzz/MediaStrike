//! Pure-Rust port of `videolan/vlc` `src/input/resource.c` (and `src/input/resource.h`).
//!
//! Copyright (C) 2008 Laurent Aimar (upstream VLC `src/input/resource.c`)
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

static NEXT_OBJECT_ID: AtomicU64 = AtomicU64::new(1);

fn next_object_id() -> u64 {
    NEXT_OBJECT_ID.fetch_add(1, Ordering::Relaxed)
}

/// State transition reported by `InputResource::request_vout` and `InputResource::put_vout`
/// (`enum input_resource_vout_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputResourceVoutState {
    #[default]
    NotChanged,
    Started,
    Stopped,
}

/// Video output or SPU channel order (`enum vlc_vout_order`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcVoutOrder {
    #[default]
    None,
    /// Primary vout (first vout, typically embedded in the UI).
    Primary,
    /// Secondary vout using its own window.
    Secondary,
}

/// Spherical / 360-degree camera viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 80.0,
        }
    }
}

/// Minimal video format descriptor (`video_format_t`) needed by vout requests.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub sar: VlcRational,
    pub pose: VlcViewpoint,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            sar: VlcRational::default(),
            pose: VlcViewpoint::default(),
        }
    }
}

/// Video hardware/decoder context token (`vlc_video_context`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcVideoContext {
    pub id: u64,
    pub name: String,
}

impl VlcVideoContext {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            id: next_object_id(),
            name: name.into(),
        }
    }
}

/// Generic VLC object node (`vlc_object_t`) used as resource parent.
#[derive(Debug)]
pub struct VlcObject {
    id: u64,
    name: String,
    fail_vout_create: AtomicBool,
    fail_aout_create: AtomicBool,
    fail_sout_create: AtomicBool,
}

impl VlcObject {
    pub fn new(name: impl Into<String>) -> Arc<Self> {
        Arc::new(Self {
            id: next_object_id(),
            name: name.into(),
            fail_vout_create: AtomicBool::new(false),
            fail_aout_create: AtomicBool::new(false),
            fail_sout_create: AtomicBool::new(false),
        })
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// Configures whether creating a new vout under this parent fails (for testing/fault injection).
    pub fn set_fail_vout_create(&self, fail: bool) {
        self.fail_vout_create.store(fail, Ordering::Relaxed);
    }

    /// Configures whether creating a new aout under this parent fails.
    pub fn set_fail_aout_create(&self, fail: bool) {
        self.fail_aout_create.store(fail, Ordering::Relaxed);
    }

    /// Configures whether creating a new sout under this parent fails.
    pub fn set_fail_sout_create(&self, fail: bool) {
        self.fail_sout_create.store(fail, Ordering::Relaxed);
    }
}

/// Input control command pushed from resource management (`enum input_control_e`).
#[derive(Debug, Clone, PartialEq)]
pub enum InputControl {
    SetInitialViewpoint(VlcViewpoint),
}

/// Media item metadata snapshot (`input_item_t`).
#[derive(Debug, Clone, Default)]
pub struct InputItem {
    name: String,
    meta: VlcMeta,
}

impl InputItem {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            meta: VlcMeta::new(),
        }
    }

    pub fn with_meta(name: impl Into<String>, meta: VlcMeta) -> Self {
        Self {
            name: name.into(),
            meta,
        }
    }

    pub fn name(&self) -> Option<&str> {
        if self.name.is_empty() {
            None
        } else {
            Some(&self.name)
        }
    }

    pub fn now_playing_fb(&self) -> Option<&str> {
        self.meta.get("now_playing")
    }

    pub fn artist(&self) -> Option<&str> {
        self.meta.get("artist")
    }

    pub fn title(&self) -> Option<&str> {
        self.meta.get("title")
    }

    pub fn meta_mut(&mut self) -> &mut VlcMeta {
        &mut self.meta
    }
}

/// Input thread handle (`input_thread_t`) observed by `InputResource`.
#[derive(Debug)]
pub struct InputThread {
    id: u64,
    item: Mutex<InputItem>,
    controls: Mutex<Vec<InputControl>>,
}

impl InputThread {
    pub fn new(item: InputItem) -> Arc<Self> {
        Arc::new(Self {
            id: next_object_id(),
            item: Mutex::new(item),
            controls: Mutex::new(Vec::new()),
        })
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn item_snapshot(&self) -> InputItem {
        self.item.lock().expect("input item mutex poisoned").clone()
    }

    pub fn set_item(&self, item: InputItem) {
        *self.item.lock().expect("input item mutex poisoned") = item;
    }

    pub fn control_push(&self, control: InputControl) {
        self.controls
            .lock()
            .expect("input controls mutex poisoned")
            .push(control);
    }

    pub fn controls(&self) -> Vec<InputControl> {
        self.controls
            .lock()
            .expect("input controls mutex poisoned")
            .clone()
    }
}

/// Lifecycle state of a video output thread.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VoutLifecycle {
    Created,
    Started,
    DisplayStopped,
    Stopped,
    Closed,
}

#[derive(Debug)]
struct VoutInner {
    lifecycle: VoutLifecycle,
    displayed_titles: Vec<String>,
    last_format: Option<VideoFormat>,
    last_vctx: Option<VlcVideoContext>,
    fail_next_request: bool,
    stop_count: usize,
    stop_display_count: usize,
}

/// Video output thread (`vout_thread_t`).
#[derive(Debug)]
pub struct VoutThread {
    id: u64,
    parent_id: u64,
    is_dummy: bool,
    hold_count: AtomicUsize,
    inner: Mutex<VoutInner>,
}

impl VoutThread {
    /// `vout_Create(parent)` for a `VlcObject` parent.
    pub fn create(parent: &VlcObject) -> Option<Arc<Self>> {
        if parent.fail_vout_create.load(Ordering::Relaxed) {
            return None;
        }
        Some(Self::alloc(parent.id(), false))
    }

    /// `vout_Create(VLC_OBJECT(dummy))` when inheriting from the dummy vout.
    pub fn create_from_dummy(dummy: &VoutThread) -> Arc<Self> {
        Self::alloc(dummy.id(), false)
    }

    /// `vout_CreateDummy(parent)`
    pub fn create_dummy(parent: &VlcObject) -> Option<Arc<Self>> {
        if parent.fail_vout_create.load(Ordering::Relaxed) {
            return None;
        }
        Some(Self::alloc(parent.id(), true))
    }

    fn alloc(parent_id: u64, is_dummy: bool) -> Arc<Self> {
        Arc::new(Self {
            id: next_object_id(),
            parent_id,
            is_dummy,
            hold_count: AtomicUsize::new(1),
            inner: Mutex::new(VoutInner {
                lifecycle: VoutLifecycle::Created,
                displayed_titles: Vec::new(),
                last_format: None,
                last_vctx: None,
                fail_next_request: false,
                stop_count: 0,
                stop_display_count: 0,
            }),
        })
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn parent_id(&self) -> u64 {
        self.parent_id
    }

    pub fn is_dummy(&self) -> bool {
        self.is_dummy
    }

    pub fn lifecycle(&self) -> VoutLifecycle {
        self.inner.lock().expect("vout inner mutex poisoned").lifecycle
    }

    pub fn displayed_titles(&self) -> Vec<String> {
        self.inner
            .lock()
            .expect("vout inner mutex poisoned")
            .displayed_titles
            .clone()
    }

    pub fn last_format(&self) -> Option<VideoFormat> {
        self.inner
            .lock()
            .expect("vout inner mutex poisoned")
            .last_format
            .clone()
    }

    pub fn last_vctx(&self) -> Option<VlcVideoContext> {
        self.inner
            .lock()
            .expect("vout inner mutex poisoned")
            .last_vctx
            .clone()
    }

    pub fn stop_count(&self) -> usize {
        self.inner
            .lock()
            .expect("vout inner mutex poisoned")
            .stop_count
    }

    pub fn stop_display_count(&self) -> usize {
        self.inner
            .lock()
            .expect("vout inner mutex poisoned")
            .stop_display_count
    }

    pub fn set_fail_next_request(&self, fail: bool) {
        self.inner
            .lock()
            .expect("vout inner mutex poisoned")
            .fail_next_request = fail;
    }

    /// `vout_Hold(vout)`
    pub fn hold(self: &Arc<Self>) -> Arc<Self> {
        self.hold_count.fetch_add(1, Ordering::AcqRel);
        Arc::clone(self)
    }

    /// `vout_Release(vout)`
    pub fn release(&self) -> usize {
        self.hold_count
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |c| Some(c.saturating_sub(1)))
            .unwrap_or(0)
    }

    pub fn hold_count(&self) -> usize {
        self.hold_count.load(Ordering::Acquire)
    }

    fn display_title(&self, title: &str) {
        self.inner
            .lock()
            .expect("vout inner mutex poisoned")
            .displayed_titles
            .push(title.to_owned());
    }

    fn request(
        &self,
        fmt: &VideoFormat,
        vctx: Option<&VlcVideoContext>,
    ) -> VlcResult<()> {
        let mut inner = self.inner.lock().expect("vout inner mutex poisoned");
        if inner.fail_next_request {
            inner.fail_next_request = false;
            return Err(VlcError::Generic("vout_Request failed".to_owned()));
        }
        inner.last_format = Some(fmt.clone());
        inner.last_vctx = vctx.cloned();
        inner.lifecycle = VoutLifecycle::Started;
        Ok(())
    }

    fn stop_display(&self) {
        let mut inner = self.inner.lock().expect("vout inner mutex poisoned");
        inner.stop_display_count += 1;
        inner.lifecycle = VoutLifecycle::DisplayStopped;
    }

    fn stop(&self) {
        let mut inner = self.inner.lock().expect("vout inner mutex poisoned");
        inner.stop_count += 1;
        inner.lifecycle = VoutLifecycle::Stopped;
    }

    fn close(&self) {
        let mut inner = self.inner.lock().expect("vout inner mutex poisoned");
        inner.lifecycle = VoutLifecycle::Closed;
        self.release();
    }
}

/// Configuration for requesting a vout (`vout_configuration_t`).
#[derive(Debug, Clone, Default)]
pub struct VoutConfiguration {
    pub vout: Option<Arc<VoutThread>>,
    pub str_id: Option<String>,
    pub fmt: Option<VideoFormat>,
    pub fade_in: VlcTick,
}

/// Audio output instance (`audio_output_t`).
#[derive(Debug)]
pub struct AudioOutput {
    id: u64,
    parent_id: u64,
    hold_count: AtomicUsize,
    released: AtomicBool,
}

impl AudioOutput {
    /// `aout_New(parent)`
    pub fn new(parent: &VlcObject) -> Option<Arc<Self>> {
        if parent.fail_aout_create.load(Ordering::Relaxed) {
            return None;
        }
        Some(Arc::new(Self {
            id: next_object_id(),
            parent_id: parent.id(),
            hold_count: AtomicUsize::new(1),
            released: AtomicBool::new(false),
        }))
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn parent_id(&self) -> u64 {
        self.parent_id
    }

    /// `aout_Hold(aout)`
    pub fn hold(self: &Arc<Self>) -> Arc<Self> {
        self.hold_count.fetch_add(1, Ordering::AcqRel);
        Arc::clone(self)
    }

    /// `aout_Release(aout)`
    pub fn release(&self) {
        let prev = self
            .hold_count
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |c| Some(c.saturating_sub(1)))
            .unwrap_or(0);
        if prev <= 1 {
            self.released.store(true, Ordering::Release);
        }
    }

    pub fn is_released(&self) -> bool {
        self.released.load(Ordering::Acquire)
    }

    pub fn hold_count(&self) -> usize {
        self.hold_count.load(Ordering::Acquire)
    }
}

/// Stream output instance (`sout_stream_t`).
#[derive(Debug)]
pub struct SoutStream {
    id: u64,
    parent_id: u64,
    chain: String,
    deleted: AtomicBool,
}

impl SoutStream {
    /// `sout_NewInstance(parent, psz_sout)`
    pub fn new_instance(parent: &VlcObject, chain: &str) -> Option<Arc<Self>> {
        if parent.fail_sout_create.load(Ordering::Relaxed) {
            return None;
        }
        Some(Arc::new(Self {
            id: next_object_id(),
            parent_id: parent.id(),
            chain: chain.to_owned(),
            deleted: AtomicBool::new(false),
        }))
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn parent_id(&self) -> u64 {
        self.parent_id
    }

    pub fn chain(&self) -> &str {
        &self.chain
    }

    pub fn is_deleted(&self) -> bool {
        self.deleted.load(Ordering::Acquire)
    }

    fn delete_chain(&self) {
        self.deleted.store(true, Ordering::Release);
    }
}

/// Internal per-vout tracking entry (`struct vout_resource`).
#[derive(Debug)]
struct VoutResource {
    vout: Arc<VoutThread>,
    order: VlcVoutOrder,
    started: bool,
    prev_title: Option<String>,
}

impl VoutResource {
    fn create(vout: Arc<VoutThread>, order: VlcVoutOrder) -> Self {
        Self {
            vout,
            order,
            started: false,
            prev_title: None,
        }
    }
}

#[derive(Debug)]
struct ResourceInner {
    input: Option<Arc<InputThread>>,
    sout: Option<Arc<SoutStream>>,
    sout_chain: Option<String>,
    vout_rsc_free_id: Option<u64>,
}

#[derive(Debug)]
struct HoldState {
    vout_rscs: Vec<VoutResource>,
    aout_busy: bool,
    aout: Option<Arc<AudioOutput>>,
}

/// Manages shared input resources (vouts, dummy vout, aout, and stream output)
/// across playlist items (`input_resource_t`).
#[derive(Debug)]
pub struct InputResource {
    parent: Arc<VlcObject>,
    vout_dummy: Arc<VoutThread>,
    lock: Mutex<ResourceInner>,
    lock_hold: Mutex<HoldState>,
}

impl Drop for InputResource {
    fn drop(&mut self) {
        self.destroy_sout_inner();
        self.destroy_vout_inner();
        if let Some(aout) = self.lock_hold.get_mut().expect("hold mutex poisoned").aout.take() {
            aout.release();
        }
        self.vout_dummy.release();
    }
}

impl InputResource {
    /// Creates a new `InputResource` with a dummy parent vout (`input_resource_New`).
    pub fn new(parent: Arc<VlcObject>) -> VlcResult<Arc<Self>> {
        let vout_dummy = VoutThread::create_dummy(&parent)
            .ok_or_else(|| VlcError::Generic("failed to create dummy vout".to_owned()))?;

        Ok(Arc::new(Self {
            parent,
            vout_dummy,
            lock: Mutex::new(ResourceInner {
                input: None,
                sout: None,
                sout_chain: None,
                vout_rsc_free_id: None,
            }),
            lock_hold: Mutex::new(HoldState {
                vout_rscs: Vec::new(),
                aout_busy: false,
                aout: None,
            }),
        }))
    }

    /// Increments the reference count and returns a handle (`input_resource_Hold`).
    pub fn hold(self: &Arc<Self>) -> Arc<Self> {
        Arc::clone(self)
    }

    /// Drops one reference to the resource (`input_resource_Release`).
    pub fn release(resource: Arc<Self>) {
        drop(resource);
    }

    pub fn parent(&self) -> &Arc<VlcObject> {
        &self.parent
    }

    /// Returns a held reference to the dummy vout (`input_resource_HoldDummyVout`).
    pub fn hold_dummy_vout(&self) -> Arc<VoutThread> {
        self.vout_dummy.hold()
    }

    /// Associates or detaches the current `InputThread` (`input_resource_SetInput`).
    pub fn set_input(&self, input: Option<Arc<InputThread>>) {
        let mut inner = self.lock.lock().expect("resource lock poisoned");

        if inner.input.is_some() && input.is_none() {
            let hold = self.lock_hold.lock().expect("hold lock poisoned");
            assert!(
                hold.vout_rscs.is_empty()
                    || inner.vout_rsc_free_id == hold.vout_rscs.first().map(|r| r.vout.id())
            );
        }

        inner.input = input;
    }

    /// Returns or creates an audio output, marking it busy if it is the cached one
    /// (`input_resource_GetAout`).
    pub fn get_aout(&self) -> Option<Arc<AudioOutput>> {
        let mut hold = self.lock_hold.lock().expect("hold lock poisoned");
        let cached = hold.aout.clone();

        let aout = if cached.is_none() || hold.aout_busy {
            drop(hold);
            let created = AudioOutput::new(&self.parent)?;
            hold = self.lock_hold.lock().expect("hold lock poisoned");
            if hold.aout.is_none() {
                hold.aout = Some(Arc::clone(&created));
            }
            created
        } else {
            cached.expect("checked is_some")
        };

        if let Some(ref stored) = hold.aout {
            if Arc::ptr_eq(stored, &aout) {
                assert!(!hold.aout_busy);
                hold.aout_busy = true;
            }
        }

        Some(aout)
    }

    /// Returns an audio output after use, keeping the primary cached one or releasing extras
    /// (`input_resource_PutAout`).
    pub fn put_aout(&self, aout: Arc<AudioOutput>) {
        let mut hold = self.lock_hold.lock().expect("hold lock poisoned");
        let to_release = match hold.aout {
            Some(ref stored) if Arc::ptr_eq(stored, &aout) => {
                assert!(hold.aout_busy);
                hold.aout_busy = false;
                None
            }
            _ => Some(aout),
        };
        drop(hold);

        if let Some(extra) = to_release {
            extra.release();
        }
    }

    /// Returns a held reference to the current audio output if any (`input_resource_HoldAout`).
    pub fn hold_aout(&self) -> Option<Arc<AudioOutput>> {
        let hold = self.lock_hold.lock().expect("hold lock poisoned");
        hold.aout.as_ref().map(|a| a.hold())
    }

    /// Resets the cached audio output (`input_resource_ResetAout`).
    pub fn reset_aout(&self) {
        let mut hold = self.lock_hold.lock().expect("hold lock poisoned");
        let to_release = if !hold.aout_busy {
            hold.aout.take()
        } else {
            hold.aout = None;
            None
        };
        hold.aout_busy = false;
        drop(hold);

        if let Some(aout) = to_release {
            aout.release();
        }
    }

    /// Requests, creates, or reuses a video output (`input_resource_RequestVout`).
    pub fn request_vout(
        &self,
        vctx: Option<&VlcVideoContext>,
        cfg: &VoutConfiguration,
        order_out: Option<&mut VlcVoutOrder>,
        mut vout_state: Option<&mut InputResourceVoutState>,
    ) -> Option<Arc<VoutThread>> {
        let mut inner = self.lock.lock().expect("resource lock poisoned");

        if let Some(ref mut state) = vout_state {
            **state = InputResourceVoutState::NotChanged;
        }

        let (vout, order) = if let Some(ref requested_vout) = cfg.vout {
            let hold = self.lock_hold.lock().expect("hold lock poisoned");
            let rsc = hold
                .vout_rscs
                .iter()
                .find(|r| Arc::ptr_eq(&r.vout, requested_vout))
                .expect("vout not registered in input_resource");
            if inner.vout_rsc_free_id == Some(rsc.vout.id()) {
                inner.vout_rsc_free_id = None;
            }
            (Arc::clone(&rsc.vout), rsc.order)
        } else {
            self.request_vout_rsc_locked(&mut inner)?
        };

        if let Some(ord) = order_out {
            *ord = order;
        }

        let Some(ref fmt) = cfg.fmt else {
            // None fmt means only vout creation is requested; do not start with vout_Request().
            return Some(vout);
        };

        if vout.request(fmt, vctx).is_err() {
            let was_started = {
                let mut hold = self.lock_hold.lock().expect("hold lock poisoned");
                let rsc = hold
                    .vout_rscs
                    .iter_mut()
                    .find(|r| Arc::ptr_eq(&r.vout, &vout))
                    .expect("vout missing from vout_rscs");
                let prev = rsc.started;
                rsc.started = false;
                prev
            };

            if was_started {
                if let Some(ref mut state) = vout_state {
                    **state = InputResourceVoutState::Stopped;
                }
            }

            self.put_vout_locked(&mut inner, &vout, None);
            return None;
        }

        let (should_start, prev_title) = {
            let mut hold = self.lock_hold.lock().expect("hold lock poisoned");
            let rsc = hold
                .vout_rscs
                .iter_mut()
                .find(|r| Arc::ptr_eq(&r.vout, &vout))
                .expect("vout missing from vout_rscs");
            if !rsc.started {
                rsc.started = true;
                (true, rsc.prev_title.clone())
            } else {
                (false, None)
            }
        };

        if should_start {
            if let Some(ref mut state) = vout_state {
                **state = InputResourceVoutState::Started;
            }

            let new_prev_title = Self::display_vout_title(
                inner.input.as_deref(),
                &vout,
                prev_title,
            );
            {
                let mut hold = self.lock_hold.lock().expect("hold lock poisoned");
                if let Some(rsc) = hold
                    .vout_rscs
                    .iter_mut()
                    .find(|r| Arc::ptr_eq(&r.vout, &vout))
                {
                    rsc.prev_title = new_prev_title;
                }
            }

            if let Some(ref input) = inner.input {
                input.control_push(InputControl::SetInitialViewpoint(fmt.pose));
            }
        }

        Some(vout)
    }

    /// Releases or parks a vout after playback (`input_resource_PutVout`).
    pub fn put_vout(
        &self,
        vout: &Arc<VoutThread>,
        vout_state: Option<&mut InputResourceVoutState>,
    ) {
        let mut inner = self.lock.lock().expect("resource lock poisoned");
        self.put_vout_locked(&mut inner, vout, vout_state);
    }

    /// Returns a held reference to the primary/first active vout (`input_resource_HoldVout`).
    pub fn hold_vout(&self) -> Option<Arc<VoutThread>> {
        let hold = self.lock_hold.lock().expect("hold lock poisoned");
        hold.vout_rscs.first().map(|r| r.vout.hold())
    }

    /// Returns held references to all current vouts (`input_resource_HoldVouts`).
    pub fn hold_vouts(&self) -> Vec<Arc<VoutThread>> {
        let hold = self.lock_hold.lock().expect("hold lock poisoned");
        hold.vout_rscs.iter().map(|r| r.vout.hold()).collect()
    }

    /// Stops the parked free vout if one is saved (`input_resource_StopFreeVout`).
    pub fn stop_free_vout(&self) {
        let inner = self.lock.lock().expect("resource lock poisoned");
        if let Some(free_id) = inner.vout_rsc_free_id {
            let free_vout = {
                let hold = self.lock_hold.lock().expect("hold lock poisoned");
                hold.vout_rscs
                    .iter()
                    .find(|r| r.vout.id() == free_id)
                    .map(|r| Arc::clone(&r.vout))
            };
            if let Some(vout) = free_vout {
                vout.stop();
            }
        }
    }

    /// Requests or reuses a stream output matching `sout_chain` (`input_resource_RequestSout`).
    pub fn request_sout(&self, sout_chain: &str) -> Option<Arc<SoutStream>> {
        let mut inner = self.lock.lock().expect("resource lock poisoned");

        if inner.sout.is_some() && inner.sout_chain.as_deref() != Some(sout_chain) {
            Self::destroy_sout_locked(&mut inner);
        }

        if let Some(existing) = inner.sout.take() {
            return Some(existing);
        }

        inner.sout_chain = Some(sout_chain.to_owned());
        let created = SoutStream::new_instance(&self.parent, sout_chain);
        if created.is_none() {
            inner.sout_chain = None;
        }
        created
    }

    /// Returns a stream output for later reuse, or terminates it if `None` (`input_resource_PutSout`).
    pub fn put_sout(&self, sout: Option<Arc<SoutStream>>) {
        let Some(sout) = sout else {
            self.terminate_sout();
            return;
        };

        let mut inner = self.lock.lock().expect("resource lock poisoned");
        assert!(inner.sout.is_none());
        inner.sout = Some(sout);
    }

    /// Terminates and frees any cached stream output (`input_resource_TerminateSout`).
    pub fn terminate_sout(&self) {
        let mut inner = self.lock.lock().expect("resource lock poisoned");
        Self::destroy_sout_locked(&mut inner);
    }

    fn request_vout_rsc_locked(
        &self,
        inner: &mut ResourceInner,
    ) -> Option<(Arc<VoutThread>, VlcVoutOrder)> {
        if let Some(free_id) = inner.vout_rsc_free_id.take() {
            let hold = self.lock_hold.lock().expect("hold lock poisoned");
            let rsc = hold
                .vout_rscs
                .iter()
                .find(|r| r.vout.id() == free_id)
                .expect("free vout id must exist in vout_rscs");
            return Some((Arc::clone(&rsc.vout), rsc.order));
        }

        let is_first = {
            let hold = self.lock_hold.lock().expect("hold lock poisoned");
            hold.vout_rscs.is_empty()
        };

        let vout = if is_first {
            // Use the dummy vout as parent of the primary vout so it inherits
            // parameters pre-configured on `vout_dummy`.
            VoutThread::create_from_dummy(&self.vout_dummy)
        } else {
            VoutThread::create(&self.parent)?
        };

        let order = if is_first {
            VlcVoutOrder::Primary
        } else {
            VlcVoutOrder::Secondary
        };

        let rsc = VoutResource::create(Arc::clone(&vout), order);
        let mut hold = self.lock_hold.lock().expect("hold lock poisoned");
        hold.vout_rscs.push(rsc);
        Some((vout, order))
    }

    fn put_vout_locked(
        &self,
        inner: &mut ResourceInner,
        vout: &Arc<VoutThread>,
        vout_state: Option<&mut InputResourceVoutState>,
    ) {
        let (was_started, is_first) = {
            let mut hold = self.lock_hold.lock().expect("hold lock poisoned");
            let idx = hold
                .vout_rscs
                .iter()
                .position(|r| Arc::ptr_eq(&r.vout, vout))
                .expect("vout not registered in input_resource");
            let started = hold.vout_rscs[idx].started;
            if started {
                hold.vout_rscs[idx].started = false;
            }
            (started, idx == 0)
        };

        if let Some(state) = vout_state {
            *state = if was_started {
                InputResourceVoutState::Stopped
            } else {
                InputResourceVoutState::NotChanged
            };
        }

        if was_started {
            vout.stop_display();
        }

        if is_first {
            assert!(
                inner.vout_rsc_free_id.is_none()
                    || inner.vout_rsc_free_id == Some(vout.id())
            );
            inner.vout_rsc_free_id = Some(vout.id());
        } else {
            let removed = {
                let mut hold = self.lock_hold.lock().expect("hold lock poisoned");
                let idx = hold
                    .vout_rscs
                    .iter()
                    .position(|r| Arc::ptr_eq(&r.vout, vout))
                    .expect("vout vanished from vout_rscs");
                hold.vout_rscs.remove(idx).vout
            };
            removed.stop();
            removed.close();
        }
    }

    fn destroy_sout_locked(inner: &mut ResourceInner) {
        if let Some(sout) = inner.sout.take() {
            sout.delete_chain();
            inner.sout_chain = None;
        }
    }

    fn destroy_sout_inner(&self) {
        let mut inner = self.lock.lock().expect("resource lock poisoned");
        Self::destroy_sout_locked(&mut inner);
    }

    fn destroy_vout_inner(&self) {
        let mut inner = self.lock.lock().expect("resource lock poisoned");
        let free_vout = {
            let mut hold = self.lock_hold.lock().expect("hold lock poisoned");
            assert!(
                hold.vout_rscs.is_empty()
                    || inner.vout_rsc_free_id == hold.vout_rscs.first().map(|r| r.vout.id())
            );

            if let Some(free_id) = inner.vout_rsc_free_id {
                let idx = hold
                    .vout_rscs
                    .iter()
                    .position(|r| r.vout.id() == free_id)
                    .expect("free vout id missing from vout_rscs");
                Some(hold.vout_rscs.remove(idx).vout)
            } else {
                None
            }
        };

        if let Some(vout) = free_vout {
            vout.close();
            inner.vout_rsc_free_id = None;
        }
    }

    fn set_and_deduplicate_title(
        vout: &VoutThread,
        title: String,
        prev_title: Option<String>,
    ) -> Option<String> {
        if prev_title.as_deref() != Some(title.as_str()) {
            vout.display_title(&title);
            Some(title)
        } else {
            prev_title
        }
    }

    fn display_vout_title(
        input: Option<&InputThread>,
        vout: &VoutThread,
        prev_title: Option<String>,
    ) -> Option<String> {
        let Some(input) = input else {
            return prev_title;
        };

        let item = input.item_snapshot();
        if let Some(now_playing) = item.now_playing_fb().filter(|s| !s.is_empty()) {
            return Self::set_and_deduplicate_title(
                vout,
                now_playing.to_owned(),
                prev_title,
            );
        }

        let name = match item.title() {
            Some(t) if !t.is_empty() => Some(t.to_owned()),
            _ => item.name().map(str::to_owned),
        };

        if let Some(artist) = item.artist().filter(|s| !s.is_empty()) {
            let formatted = format!("{} - {artist}", name.as_deref().unwrap_or(""));
            return Self::set_and_deduplicate_title(vout, formatted, prev_title);
        }

        if let Some(name) = name {
            return Self::set_and_deduplicate_title(vout, name, prev_title);
        }

        prev_title
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vout_lifecycle_reuse_and_secondary_destruction() {
        let parent = VlcObject::new("player");
        let res = InputResource::new(Arc::clone(&parent)).expect("resource creation");

        let mut item = InputItem::new("fallback.mkv");
        item.meta_mut().set("title", "Symphony");
        item.meta_mut().set("artist", "Orchestra");
        let input = InputThread::new(item);
        res.set_input(Some(Arc::clone(&input)));

        // Request primary vout without format (creation only).
        let mut order = VlcVoutOrder::None;
        let mut state = InputResourceVoutState::Started;
        let cfg_create = VoutConfiguration::default();
        let v1 = res
            .request_vout(None, &cfg_create, Some(&mut order), Some(&mut state))
            .expect("primary vout created");
        assert_eq!(order, VlcVoutOrder::Primary);
        assert_eq!(state, InputResourceVoutState::NotChanged);
        assert_eq!(v1.lifecycle(), VoutLifecycle::Created);
        assert_eq!(v1.parent_id(), res.hold_dummy_vout().id());

        // Start primary vout with a format.
        let mut cfg_start = VoutConfiguration {
            vout: Some(Arc::clone(&v1)),
            fmt: Some(VideoFormat {
                width: 1920,
                height: 1080,
                pose: VlcViewpoint {
                    yaw: 15.0,
                    pitch: -5.0,
                    roll: 0.0,
                    fov: 90.0,
                },
                ..Default::default()
            }),
            ..Default::default()
        };
        let v1_started = res
            .request_vout(None, &cfg_start, Some(&mut order), Some(&mut state))
            .expect("primary vout started");
        assert!(Arc::ptr_eq(&v1, &v1_started));
        assert_eq!(state, InputResourceVoutState::Started);
        assert_eq!(v1.displayed_titles(), vec!["Symphony - Orchestra".to_owned()]);
        assert_eq!(
            input.controls(),
            vec![InputControl::SetInitialViewpoint(cfg_start.fmt.as_ref().unwrap().pose)]
        );

        // Request a secondary vout while primary is active.
        let cfg_second = VoutConfiguration {
            fmt: Some(VideoFormat::default()),
            ..Default::default()
        };
        let v2 = res
            .request_vout(None, &cfg_second, Some(&mut order), Some(&mut state))
            .expect("secondary vout");
        assert_eq!(order, VlcVoutOrder::Secondary);
        assert_eq!(state, InputResourceVoutState::Started);
        assert_eq!(res.hold_vouts().len(), 2);

        // Put secondary vout: should be stopped and closed immediately.
        res.put_vout(&v2, Some(&mut state));
        assert_eq!(state, InputResourceVoutState::Stopped);
        assert_eq!(v2.lifecycle(), VoutLifecycle::Closed);
        assert_eq!(res.hold_vouts().len(), 1);

        // Put primary vout: should stop display and stay saved as free vout.
        res.put_vout(&v1, Some(&mut state));
        assert_eq!(state, InputResourceVoutState::Stopped);
        assert_eq!(v1.lifecycle(), VoutLifecycle::DisplayStopped);

        // StopFreeVout stops the parked primary vout.
        res.stop_free_vout();
        assert_eq!(v1.lifecycle(), VoutLifecycle::Stopped);

        // Reusing the free vout returns the same primary vout and deduplicates the title.
        cfg_start.vout = None;
        let v1_reused = res
            .request_vout(None, &cfg_start, Some(&mut order), Some(&mut state))
            .expect("reused primary vout");
        assert!(Arc::ptr_eq(&v1, &v1_reused));
        assert_eq!(order, VlcVoutOrder::Primary);
        assert_eq!(state, InputResourceVoutState::Started);
        // Same title must not be displayed a second time.
        assert_eq!(v1.displayed_titles().len(), 1);

        // Park primary vout before detaching input.
        res.put_vout(&v1, None);
        res.set_input(None);
        drop(v1);
        drop(v1_started);
        drop(v1_reused);
        drop(v2);
        InputResource::release(res);
    }

    #[test]
    fn aout_reuse_extra_and_reset() {
        let parent = VlcObject::new("audio-player");
        let res = InputResource::new(parent).expect("resource creation");

        let a1 = res.get_aout().expect("first aout");
        let held = res.hold_aout().expect("held aout");
        assert!(Arc::ptr_eq(&a1, &held));
        assert_eq!(a1.hold_count(), 2);
        held.release();

        // While a1 is busy, requesting another creates an extra aout.
        let a2 = res.get_aout().expect("extra aout");
        assert!(!Arc::ptr_eq(&a1, &a2));

        // Returning the extra aout releases it immediately.
        res.put_aout(Arc::clone(&a2));
        assert!(a2.is_released());

        // Returning the cached aout keeps it for reuse.
        res.put_aout(Arc::clone(&a1));
        assert!(!a1.is_released());

        let a1_again = res.get_aout().expect("reused aout");
        assert!(Arc::ptr_eq(&a1, &a1_again));
        res.put_aout(Arc::clone(&a1_again));

        // Reset releases the idle cached aout.
        res.reset_aout();
        assert!(a1.is_released());
        assert!(res.hold_aout().is_none());
    }

    #[test]
    fn sout_reuse_mismatch_and_termination() {
        let parent = VlcObject::new("sout-player");
        let res = InputResource::new(parent).expect("resource creation");

        let s1 = res
            .request_sout("#standard{access=file,mux=mp4}")
            .expect("first sout");
        res.put_sout(Some(Arc::clone(&s1)));
        assert!(!s1.is_deleted());

        // Matching chain reuses the same SoutStream.
        let s1_reused = res
            .request_sout("#standard{access=file,mux=mp4}")
            .expect("reused sout");
        assert!(Arc::ptr_eq(&s1, &s1_reused));
        res.put_sout(Some(Arc::clone(&s1_reused)));

        // Different chain destroys the cached SoutStream and creates a new one.
        let s2 = res
            .request_sout("#transcode{vcodec=h264}")
            .expect("replaced sout");
        assert!(!Arc::ptr_eq(&s1, &s2));
        assert!(s1.is_deleted());

        // PutSout(None) terminates any cached sout.
        res.put_sout(Some(Arc::clone(&s2)));
        res.put_sout(None);
        assert!(s2.is_deleted());
    }

    #[test]
    fn vout_request_failure_parks_vout_and_updates_state() {
        let parent = VlcObject::new("fail-player");
        let res = InputResource::new(parent).expect("resource creation");

        let v1 = res
            .request_vout(None, &VoutConfiguration::default(), None, None)
            .expect("vout created");
        v1.set_fail_next_request(true);

        let mut state = InputResourceVoutState::Started;
        let cfg = VoutConfiguration {
            vout: Some(Arc::clone(&v1)),
            fmt: Some(VideoFormat::default()),
            ..Default::default()
        };
        assert!(res.request_vout(None, &cfg, None, Some(&mut state)).is_none());
        assert_eq!(state, InputResourceVoutState::NotChanged);
        // Primary vout was parked as free vout without stop_display since it never started.
        assert_eq!(v1.stop_display_count(), 0);
        assert_eq!(res.hold_vouts().len(), 1);
    }
}
