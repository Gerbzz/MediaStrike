//! Pure-Rust port of `videolan/vlc` `modules/video_output/apple/VLCDrawable.h`.
//!
//! Upstream provenance:
//! - File: `modules/video_output/apple/VLCDrawable.h`
//! - Copyright (C) 2023-2024 VLC authors and VideoLAN
//! - Author: Maxime Chapelet <umxprime at videolabs dot io>
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! Defines the platform-independent drawable view traits and Picture-in-Picture
//! (PiP) media/window control contracts originally exposed as Objective-C
//! `@protocol` interfaces on macOS (`NSView`) and iOS/tvOS (`UIView`).

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Underlying Apple view toolkit selected at compile time, mirroring
/// `TARGET_OS_OSX` (`NSView` vs `UIView`) for `VLCView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcViewPlatform {
    /// macOS Cocoa `NSView`.
    NsView,
    /// iOS / tvOS / visionOS UIKit `UIView`.
    UiView,
}

impl VlcViewPlatform {
    /// Returns the view platform matching the current compilation target.
    pub const fn current() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self::NsView
        }
        #[cfg(not(target_os = "macos"))]
        {
            Self::UiView
        }
    }
}

impl Default for VlcViewPlatform {
    fn default() -> Self {
        Self::current()
    }
}

/// 2D point matching Apple CoreGraphics `CGPoint`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgPoint {
    pub x: f64,
    pub y: f64,
}

impl CgPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub const fn zero() -> Self {
        Self { x: 0.0, y: 0.0 }
    }
}

/// 2D extent matching Apple CoreGraphics `CGSize`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgSize {
    pub width: f64,
    pub height: f64,
}

impl CgSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    pub const fn zero() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
        }
    }

    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
}

/// 2D rectangle matching Apple CoreGraphics `CGRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct CgRect {
    pub origin: CgPoint,
    pub size: CgSize,
}

impl CgRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: CgPoint::new(x, y),
            size: CgSize::new(width, height),
        }
    }

    pub const fn from_origin_size(origin: CgPoint, size: CgSize) -> Self {
        Self { origin, size }
    }

    pub const fn zero() -> Self {
        Self {
            origin: CgPoint::zero(),
            size: CgSize::zero(),
        }
    }

    pub fn is_empty(self) -> bool {
        self.size.is_empty()
    }

    pub fn contains(self, point: CgPoint) -> bool {
        !self.is_empty()
            && point.x >= self.origin.x
            && point.x <= self.origin.x + self.size.width
            && point.y >= self.origin.y
            && point.y <= self.origin.y + self.size.height
    }
}

/// Pure-Rust representation of `VLCView` (`NSView` on macOS, `UIView` otherwise).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcView {
    pub id: u64,
    pub platform: VlcViewPlatform,
    pub bounds: CgRect,
    pub subviews: Vec<VlcView>,
}

impl VlcView {
    /// Creates a new `VlcView` for the current target platform.
    pub fn new(id: u64, bounds: CgRect) -> Self {
        Self {
            id,
            platform: VlcViewPlatform::current(),
            bounds,
            subviews: Vec::new(),
        }
    }

    /// Creates a new `VlcView` for an explicit Apple view platform.
    pub fn with_platform(id: u64, platform: VlcViewPlatform, bounds: CgRect) -> Self {
        Self {
            id,
            platform,
            bounds,
            subviews: Vec::new(),
        }
    }
}

/// Completion callback mirroring Objective-C `dispatch_block_t`.
pub type DispatchBlock = Box<dyn FnOnce() + Send>;

/// Event callback notified when Picture-in-Picture starts (`true`) or stops (`false`),
/// mirroring `void (^stateChangeEventHandler)(BOOL isStarted)`.
pub type StateChangeEventHandler = Box<dyn FnMut(bool) + Send>;

/// Shared reference to a `VLCPictureInPictureMediaControlling` implementation.
pub type VlcPipMediaControllerRef = Arc<Mutex<dyn VlcPictureInPictureMediaControlling + Send>>;

/// Shared reference to a `VLCPictureInPictureWindowControlling` implementation.
pub type VlcPipWindowControllerRef = Arc<Mutex<dyn VlcPictureInPictureWindowControlling + Send>>;

/// Callback invoked once Picture-in-Picture is ready to be used, mirroring
/// `void (^)(id<VLCPictureInPictureWindowControlling>)`.
pub type PictureInPictureReadyBlock = Box<dyn FnMut(VlcPipWindowControllerRef) + Send>;

/// Protocol used by Picture-in-Picture to control playback or gather media info.
///
/// Mirrors `@protocol VLCPictureInPictureMediaControlling`.
pub trait VlcPictureInPictureMediaControlling {
    /// Called by Picture-in-Picture to play/resume the media.
    fn play(&mut self);

    /// Called by Picture-in-Picture to pause the media.
    fn pause(&mut self);

    /// Called by Picture-in-Picture to seek by a relative offset in milliseconds.
    ///
    /// `completion` is invoked as soon as the seek is finished.
    fn seek_by(&mut self, offset_ms: i64, completion: Option<DispatchBlock>);

    /// Returns total media duration in milliseconds.
    fn media_length(&self) -> i64;

    /// Returns current media playback time in milliseconds.
    fn media_time(&self) -> i64;

    /// Returns `true` if the media is seekable, `false` otherwise.
    fn is_media_seekable(&self) -> bool;

    /// Returns `true` if the media is currently playing, `false` otherwise.
    fn is_media_playing(&self) -> bool;
}

/// Protocol used by the client to control Picture-in-Picture activation and
/// state updates.
///
/// Mirrors `@protocol VLCPictureInPictureWindowControlling`.
pub trait VlcPictureInPictureWindowControlling {
    /// Sets the event handler notified when Picture-in-Picture is started (`true`)
    /// or stopped (`false`).
    fn set_state_change_event_handler(&mut self, handler: Option<StateChangeEventHandler>);

    /// Presents the display in Picture-in-Picture mode.
    fn start_picture_in_picture(&mut self);

    /// Stops Picture-in-Picture mode.
    fn stop_picture_in_picture(&mut self);

    /// Must be called each time media info is updated or playback state changes.
    fn invalidate_playback_state(&mut self);
}

/// Protocol used by the client to conform an object to expected selectors for
/// a video output display.
///
/// Mirrors `@protocol VLCDrawable`.
pub trait VlcDrawable {
    /// Adds a display view (`NSView` or `UIView`) to the view hierarchy.
    fn add_subview(&mut self, view: VlcView);

    /// Returns the display view's parent frame bounds.
    fn bounds(&self) -> CgRect;
}

/// Protocol used by the client to enable Picture-in-Picture for the video
/// output display.
///
/// Mirrors `@protocol VLCPictureInPictureDrawable`.
pub trait VlcPictureInPictureDrawable {
    /// Returns the object that handles playback controls for Picture-in-Picture.
    fn media_controller(&self) -> Option<VlcPipMediaControllerRef>;

    /// Returns the callback invoked once Picture-in-Picture is ready to be used.
    fn picture_in_picture_ready(&mut self) -> Option<PictureInPictureReadyBlock>;

    /// Controls whether PiP can start automatically when video enters inline mode.
    ///
    /// Returns `true` to allow automatic PiP activation, `false` to disable it.
    /// Defaults to `true`, matching upstream Apple behavior when unimplemented.
    fn can_start_picture_in_picture_automatically_from_inline(&self) -> bool {
        true
    }
}

/// Concrete in-memory `VlcPictureInPictureMediaControlling` state tracking
/// playback status, seekability, and microsecond `VlcTick` timings converted
/// to/from millisecond PiP units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcPipMediaController {
    length_tick: VlcTick,
    time_tick: VlcTick,
    seekable: bool,
    playing: bool,
}

impl VlcPipMediaController {
    /// Creates a new media controller from millisecond duration and seekability.
    pub fn new(length_ms: i64, seekable: bool) -> VlcResult<Self> {
        if length_ms < 0 {
            return Err(VlcError::InvalidArg(format!(
                "media length cannot be negative: {length_ms} ms"
            )));
        }
        Ok(Self {
            length_tick: vlc_tick_from_ms(length_ms),
            time_tick: 0,
            seekable,
            playing: false,
        })
    }

    /// Sets the current playback position in milliseconds, clamped to `[0, media_length]`.
    pub fn set_media_time_ms(&mut self, time_ms: i64) {
        let clamped_ms = time_ms.clamp(0, self.media_length());
        self.time_tick = vlc_tick_from_ms(clamped_ms);
    }

    /// Updates total media duration in milliseconds and re-clamps current time.
    pub fn set_media_length_ms(&mut self, length_ms: i64) -> VlcResult<()> {
        if length_ms < 0 {
            return Err(VlcError::InvalidArg(format!(
                "media length cannot be negative: {length_ms} ms"
            )));
        }
        self.length_tick = vlc_tick_from_ms(length_ms);
        if self.time_tick > self.length_tick {
            self.time_tick = self.length_tick;
        }
        Ok(())
    }

    /// Sets whether the media stream is seekable.
    pub fn set_seekable(&mut self, seekable: bool) {
        self.seekable = seekable;
    }
}

impl VlcPictureInPictureMediaControlling for VlcPipMediaController {
    fn play(&mut self) {
        self.playing = true;
    }

    fn pause(&mut self) {
        self.playing = false;
    }

    fn seek_by(&mut self, offset_ms: i64, completion: Option<DispatchBlock>) {
        if self.seekable {
            let current_ms = ms_from_vlc_tick(self.time_tick);
            let target_ms = current_ms.saturating_add(offset_ms);
            self.set_media_time_ms(target_ms);
        }
        if let Some(done) = completion {
            done();
        }
    }

    fn media_length(&self) -> i64 {
        ms_from_vlc_tick(self.length_tick)
    }

    fn media_time(&self) -> i64 {
        ms_from_vlc_tick(self.time_tick)
    }

    fn is_media_seekable(&self) -> bool {
        self.seekable
    }

    fn is_media_playing(&self) -> bool {
        self.playing
    }
}

/// Concrete `VlcPictureInPictureWindowControlling` implementation tracking PiP
/// active state, playback state invalidation counter, and event callback.
pub struct VlcPipWindowController {
    is_started: bool,
    playback_state_invalidations: u64,
    state_change_event_handler: Option<StateChangeEventHandler>,
}

impl fmt::Debug for VlcPipWindowController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcPipWindowController")
            .field("is_started", &self.is_started)
            .field(
                "playback_state_invalidations",
                &self.playback_state_invalidations,
            )
            .field(
                "has_state_change_event_handler",
                &self.state_change_event_handler.is_some(),
            )
            .finish()
    }
}

impl Default for VlcPipWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcPipWindowController {
    pub fn new() -> Self {
        Self {
            is_started: false,
            playback_state_invalidations: 0,
            state_change_event_handler: None,
        }
    }

    pub fn is_started(&self) -> bool {
        self.is_started
    }

    pub fn playback_state_invalidations(&self) -> u64 {
        self.playback_state_invalidations
    }
}

impl VlcPictureInPictureWindowControlling for VlcPipWindowController {
    fn set_state_change_event_handler(&mut self, handler: Option<StateChangeEventHandler>) {
        self.state_change_event_handler = handler;
    }

    fn start_picture_in_picture(&mut self) {
        if !self.is_started {
            self.is_started = true;
            if let Some(handler) = self.state_change_event_handler.as_mut() {
                handler(true);
            }
        }
    }

    fn stop_picture_in_picture(&mut self) {
        if self.is_started {
            self.is_started = false;
            if let Some(handler) = self.state_change_event_handler.as_mut() {
                handler(false);
            }
        }
    }

    fn invalidate_playback_state(&mut self) {
        self.playback_state_invalidations = self.playback_state_invalidations.saturating_add(1);
    }
}

/// Concrete drawable view container implementing both `VlcDrawable` and
/// `VlcPictureInPictureDrawable`.
pub struct VlcDrawableHost {
    bounds: CgRect,
    subviews: Vec<VlcView>,
    media_controller: Option<VlcPipMediaControllerRef>,
    ready_block: Option<PictureInPictureReadyBlock>,
    auto_start_from_inline: bool,
}

impl fmt::Debug for VlcDrawableHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcDrawableHost")
            .field("bounds", &self.bounds)
            .field("subview_count", &self.subviews.len())
            .field("has_media_controller", &self.media_controller.is_some())
            .field("has_ready_block", &self.ready_block.is_some())
            .field("auto_start_from_inline", &self.auto_start_from_inline)
            .finish()
    }
}

impl VlcDrawableHost {
    /// Creates a new drawable host with the given parent frame bounds.
    pub fn new(bounds: CgRect) -> Self {
        Self {
            bounds,
            subviews: Vec::new(),
            media_controller: None,
            ready_block: None,
            auto_start_from_inline: true,
        }
    }

    /// Sets the `VLCPictureInPictureMediaControlling` provider.
    pub fn set_media_controller(&mut self, controller: Option<VlcPipMediaControllerRef>) {
        self.media_controller = controller;
    }

    /// Sets the `pictureInPictureReady` callback.
    pub fn set_picture_in_picture_ready(&mut self, block: Option<PictureInPictureReadyBlock>) {
        self.ready_block = block;
    }

    /// Sets whether Picture-in-Picture can start automatically from inline mode.
    pub fn set_can_start_picture_in_picture_automatically_from_inline(&mut self, allow: bool) {
        self.auto_start_from_inline = allow;
    }

    /// Returns the attached subviews.
    pub fn subviews(&self) -> &[VlcView] {
        &self.subviews
    }
}

impl VlcDrawable for VlcDrawableHost {
    fn add_subview(&mut self, view: VlcView) {
        self.subviews.push(view);
    }

    fn bounds(&self) -> CgRect {
        self.bounds
    }
}

impl VlcPictureInPictureDrawable for VlcDrawableHost {
    fn media_controller(&self) -> Option<VlcPipMediaControllerRef> {
        self.media_controller.clone()
    }

    fn picture_in_picture_ready(&mut self) -> Option<PictureInPictureReadyBlock> {
        self.ready_block.take()
    }

    fn can_start_picture_in_picture_automatically_from_inline(&self) -> bool {
        self.auto_start_from_inline
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    #[test]
    fn media_controller_play_pause_and_clamped_seek() {
        let mut ctrl = VlcPipMediaController::new(60_000, true).expect("valid duration");
        assert!(!ctrl.is_media_playing());
        assert!(ctrl.is_media_seekable());
        assert_eq!(ctrl.media_length(), 60_000);
        assert_eq!(ctrl.media_time(), 0);

        ctrl.play();
        assert!(ctrl.is_media_playing());

        let completed = Arc::new(AtomicBool::new(false));
        let completed_flag = Arc::clone(&completed);
        ctrl.seek_by(
            15_500,
            Some(Box::new(move || {
                completed_flag.store(true, Ordering::SeqCst);
            })),
        );
        assert!(completed.load(Ordering::SeqCst));
        assert_eq!(ctrl.media_time(), 15_500);

        // Seek past end clamps to media_length; seek before start clamps to 0.
        ctrl.seek_by(100_000, None);
        assert_eq!(ctrl.media_time(), 60_000);
        ctrl.seek_by(-90_000, None);
        assert_eq!(ctrl.media_time(), 0);

        ctrl.pause();
        assert!(!ctrl.is_media_playing());
    }

    #[test]
    fn non_seekable_media_ignores_seek_offset_but_runs_completion() {
        let mut ctrl = VlcPipMediaController::new(10_000, false).expect("valid duration");
        ctrl.set_media_time_ms(2_500);

        let completed = Arc::new(AtomicBool::new(false));
        let completed_flag = Arc::clone(&completed);
        ctrl.seek_by(
            5_000,
            Some(Box::new(move || {
                completed_flag.store(true, Ordering::SeqCst);
            })),
        );

        assert!(completed.load(Ordering::SeqCst));
        assert_eq!(ctrl.media_time(), 2_500);
        assert!(VlcPipMediaController::new(-1, true).is_err());
    }

    #[test]
    fn window_controller_state_transitions_and_invalidations() {
        let transitions = Arc::new(Mutex::new(Vec::<bool>::new()));
        let transitions_ref = Arc::clone(&transitions);

        let mut win = VlcPipWindowController::new();
        win.set_state_change_event_handler(Some(Box::new(move |started| {
            if let Ok(mut guard) = transitions_ref.lock() {
                guard.push(started);
            }
        })));

        // Duplicate start/stop calls should only emit on actual transitions.
        win.start_picture_in_picture();
        win.start_picture_in_picture();
        win.invalidate_playback_state();
        win.invalidate_playback_state();
        win.stop_picture_in_picture();
        win.stop_picture_in_picture();

        assert!(!win.is_started());
        assert_eq!(win.playback_state_invalidations(), 2);
        let recorded = transitions.lock().expect("lock transitions");
        assert_eq!(*recorded, vec![true, false]);
    }

    #[test]
    fn drawable_host_subviews_bounds_and_pip_ready_default() {
        struct DefaultPipDrawable;
        impl VlcPictureInPictureDrawable for DefaultPipDrawable {
            fn media_controller(&self) -> Option<VlcPipMediaControllerRef> {
                None
            }

            fn picture_in_picture_ready(&mut self) -> Option<PictureInPictureReadyBlock> {
                None
            }
        }

        let default_pip = DefaultPipDrawable;
        assert!(default_pip.can_start_picture_in_picture_automatically_from_inline());

        let bounds = CgRect::new(0.0, 0.0, 1920.0, 1080.0);
        let mut host = VlcDrawableHost::new(bounds);
        assert_eq!(host.bounds(), bounds);
        assert!(bounds.contains(CgPoint::new(960.0, 540.0)));
        assert!(!bounds.contains(CgPoint::new(2000.0, 10.0)));

        host.add_subview(VlcView::new(1, CgRect::new(0.0, 0.0, 1920.0, 1080.0)));
        assert_eq!(host.subviews().len(), 1);

        let ready_calls = Arc::new(AtomicUsize::new(0));
        let ready_calls_ref = Arc::clone(&ready_calls);
        host.set_picture_in_picture_ready(Some(Box::new(move |win_ref| {
            ready_calls_ref.fetch_add(1, Ordering::SeqCst);
            if let Ok(mut win) = win_ref.lock() {
                win.start_picture_in_picture();
            }
        })));

        let win_ctrl: VlcPipWindowControllerRef = Arc::new(Mutex::new(VlcPipWindowController::new()));
        if let Some(mut ready) = host.picture_in_picture_ready() {
            ready(Arc::clone(&win_ctrl));
        }
        assert_eq!(ready_calls.load(Ordering::SeqCst), 1);
    }
}
