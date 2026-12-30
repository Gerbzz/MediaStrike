//! Pure-Rust port of `videolan/vlc` header `modules/gui/macosx/windows/video/VLCVoutView.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/windows/video/VLCVoutView.h` (Copyright (C) 2002-2013 VLC authors and VideoLAN)
//! - License: GPL-2.0-or-later (and compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later core headers)
//!
//! Declares the `VLCVoutView` interface (inheriting `VLCFileDragRecognisingView` and
//! conforming to `VLCDragDropTarget`), exposing thread-safe `voutWindow` (`vlc_window_t *`)
//! and reference-counted `voutThread` (`vout_thread_t *`) properties along with
//! `releaseVoutThread`.

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Pure-Rust representation of a video output thread handle (`vout_thread_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoutThreadHandle {
    /// Numeric identifier for this video output instance.
    pub id: u64,
    /// Optional human-readable video output module name.
    pub name: String,
    /// Mirrors the `"viewpoint-changeable"` boolean variable on `vout_thread_t`.
    pub viewpoint_changeable: bool,
    /// Creation timestamp in VLC ticks.
    pub created_at: VlcTick,
}

impl Default for VoutThreadHandle {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::from("macosx"),
            viewpoint_changeable: false,
            created_at: VLC_TICK_INVALID,
        }
    }
}

impl VoutThreadHandle {
    /// Creates a new `vout_thread_t` handle with the given identifier and name.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            viewpoint_changeable: false,
            created_at: VLC_TICK_0,
        }
    }
}

/// Pure-Rust representation of a VLC video window handle (`vlc_window_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcWindowHandle {
    /// Numeric identifier for this window instance.
    pub id: u64,
    /// Reported backing pixel width.
    pub width: u32,
    /// Reported backing pixel height.
    pub height: u32,
    /// Whether the window is currently in fullscreen mode.
    pub fullscreen: bool,
}

impl Default for VlcWindowHandle {
    fn default() -> Self {
        Self {
            id: 0,
            width: 0,
            height: 0,
            fullscreen: false,
        }
    }
}

impl VlcWindowHandle {
    /// Creates a new `vlc_window_t` handle with initial dimensions.
    pub fn new(id: u64, width: u32, height: u32) -> Self {
        Self {
            id,
            width,
            height,
            fullscreen: false,
        }
    }
}

/// Pure-Rust abstraction of an AppKit `NSPasteboard` passed during a drag-and-drop session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DragPasteboard {
    /// File paths or media URLs carried by the drag session.
    pub items: Vec<String>,
}

impl DragPasteboard {
    /// Creates an empty pasteboard.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a pasteboard populated with the provided paths or URLs.
    pub fn with_items<I, S>(items: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            items: items.into_iter().map(Into::into).collect(),
        }
    }

    /// Returns `true` when the pasteboard contains at least one non-empty item.
    pub fn has_playable_items(&self) -> bool {
        self.items.iter().any(|item| !item.trim().is_empty())
    }
}

/// Port of Objective-C `@protocol VLCDragDropTarget`.
pub trait VlcDragDropTarget {
    /// Handles a pasteboard dropped onto the target view (`- (BOOL)handlePasteBoardFromDragSession:`).
    fn handle_pasteboard_from_drag_session(&mut self, pasteboard: &DragPasteboard) -> bool;
}

/// Port of `@interface VLCVoutView : VLCFileDragRecognisingView<VLCDragDropTarget>`.
///
/// Manages the association between the macOS video view, a reference-counted
/// `vout_thread_t` (`vout_thread`), and a mutex-guarded `vlc_window_t` (`vout_window`).
#[derive(Debug)]
pub struct VlcVoutView {
    /// Reference-counted `vout_thread_t *` property (`voutThread`).
    vout_thread: Option<Arc<VoutThreadHandle>>,
    /// Mutex-protected `vlc_window_t *` property (`voutWindow`).
    vout_window: Mutex<Option<Arc<VlcWindowHandle>>>,
    /// Inherited `VLCFileDragRecognisingView` state tracking whether drag recognition is set up.
    drag_recognition_enabled: bool,
    /// Recorded items accepted via drag-and-drop play-queue handoff.
    accepted_drag_items: Vec<String>,
}

impl Default for VlcVoutView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcVoutView {
    /// Creates a new `VlcVoutView` with drag recognition initialized (`initWithFrame:` / `setup`).
    pub fn new() -> Self {
        let mut view = Self {
            vout_thread: None,
            vout_window: Mutex::new(None),
            drag_recognition_enabled: false,
            accepted_drag_items: Vec::new(),
        };
        view.setup_drag_recognition();
        view
    }

    /// Inherited `VLCFileDragRecognisingView` setup (`- (void)setupDragRecognition`).
    pub fn setup_drag_recognition(&mut self) {
        self.drag_recognition_enabled = true;
    }

    /// Returns whether drag recognition has been configured on this view.
    pub fn is_drag_recognition_enabled(&self) -> bool {
        self.drag_recognition_enabled
    }

    /// Returns the items accepted from the most recent handled drag session.
    pub fn accepted_drag_items(&self) -> &[String] {
        &self.accepted_drag_items
    }

    /// Sets `voutThread` (`- (void)setVoutThread:(vout_thread_t *)p_vout_thread`),
    /// retaining an `Arc` reference (`vout_Hold`).
    ///
    /// Upstream requires `p_vout == NULL` before assigning a new thread; this safe Rust
    /// port returns `Err(VlcError::InvalidArg(...))` if a thread is already attached.
    pub fn set_vout_thread(&mut self, thread: Arc<VoutThreadHandle>) -> VlcResult<()> {
        if self.vout_thread.is_some() {
            return Err(VlcError::InvalidArg(String::from(
                "voutThread is already set; call release_vout_thread first",
            )));
        }
        self.vout_thread = Some(thread);
        Ok(())
    }

    /// Returns a retained handle to `voutThread` (`- (vout_thread_t *)voutThread`),
    /// incrementing the `Arc` reference count (`vout_Hold`) if present.
    pub fn vout_thread(&self) -> Option<Arc<VoutThreadHandle>> {
        self.vout_thread.as_ref().map(Arc::clone)
    }

    /// Releases the held `voutThread` (`- (void)releaseVoutThread`),
    /// dropping the `Arc` reference (`vout_Release`) and clearing the property.
    ///
    /// Returns `true` if a `voutThread` was attached and released, or `false` if already `None`.
    pub fn release_vout_thread(&mut self) -> bool {
        self.vout_thread.take().is_some()
    }

    /// Atomically sets `voutWindow` (`- (void)setVoutWindow:(vlc_window_t *)p_wnd`)
    /// under the internal window mutex.
    pub fn set_vout_window(&self, window: Option<Arc<VlcWindowHandle>>) -> VlcResult<()> {
        let mut guard = self
            .vout_window
            .lock()
            .map_err(|_| VlcError::Generic(String::from("vout_window mutex poisoned")))?;
        *guard = window;
        Ok(())
    }

    /// Atomically retrieves `voutWindow` (`- (vlc_window_t *)voutWindow`)
    /// under the internal window mutex.
    pub fn vout_window(&self) -> VlcResult<Option<Arc<VlcWindowHandle>>> {
        let guard = self
            .vout_window
            .lock()
            .map_err(|_| VlcError::Generic(String::from("vout_window mutex poisoned")))?;
        Ok(guard.as_ref().map(Arc::clone))
    }

    /// Mirrors `- (BOOL)mouseDownCanMoveWindow`: allows dragging the window by its
    /// video surface unless the attached `voutThread` has `viewpoint_changeable` enabled.
    pub fn mouse_down_can_move_window(&self) -> bool {
        match &self.vout_thread {
            Some(vout) => !vout.viewpoint_changeable,
            None => true,
        }
    }

    /// Mirrors `+ (BOOL)handlePasteboardFromDragSessionAsPlayQueueItems:`.
    pub fn handle_pasteboard_from_drag_session_as_play_queue_items(
        pasteboard: &DragPasteboard,
    ) -> bool {
        pasteboard.has_playable_items()
    }
}

impl VlcDragDropTarget for VlcVoutView {
    fn handle_pasteboard_from_drag_session(&mut self, pasteboard: &DragPasteboard) -> bool {
        if !Self::handle_pasteboard_from_drag_session_as_play_queue_items(pasteboard) {
            return false;
        }
        self.accepted_drag_items = pasteboard
            .items
            .iter()
            .filter(|item| !item.trim().is_empty())
            .cloned()
            .collect();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vout_thread_hold_and_release_lifecycle() {
        let mut view = VlcVoutView::new();
        assert!(view.vout_thread().is_none());
        assert!(!view.release_vout_thread());

        let vout = Arc::new(VoutThreadHandle::new(42, "caopengllayer"));
        assert_eq!(Arc::strong_count(&vout), 1);

        view.set_vout_thread(Arc::clone(&vout))
            .expect("initial set_vout_thread should succeed");
        assert_eq!(Arc::strong_count(&vout), 2);

        let held = view.vout_thread().expect("vout_thread should be retained");
        assert_eq!(held.id, 42);
        assert_eq!(Arc::strong_count(&vout), 3);
        drop(held);

        let duplicate = view.set_vout_thread(Arc::clone(&vout));
        assert!(matches!(duplicate, Err(VlcError::InvalidArg(_))));

        assert!(view.release_vout_thread());
        assert!(view.vout_thread().is_none());
        assert_eq!(Arc::strong_count(&vout), 1);
    }

    #[test]
    fn vout_window_get_and_set() {
        let view = VlcVoutView::new();
        assert!(view.vout_window().expect("lock succeeds").is_none());

        let wnd = Arc::new(VlcWindowHandle::new(7, 1920, 1080));
        view.set_vout_window(Some(Arc::clone(&wnd)))
            .expect("set_vout_window should succeed");

        let current = view
            .vout_window()
            .expect("vout_window should succeed")
            .expect("window should be present");
        assert_eq!(current.id, 7);
        assert_eq!(current.width, 1920);
        assert_eq!(current.height, 1080);

        view.set_vout_window(None).expect("clearing window succeeds");
        assert!(view.vout_window().expect("lock succeeds").is_none());
    }

    #[test]
    fn drag_drop_and_window_move_policy() {
        let mut view = VlcVoutView::new();
        assert!(view.is_drag_recognition_enabled());
        assert!(view.mouse_down_can_move_window());

        let empty = DragPasteboard::with_items(["", "   "]);
        assert!(!view.handle_pasteboard_from_drag_session(&empty));
        assert!(view.accepted_drag_items().is_empty());

        let media = DragPasteboard::with_items(["file:///tmp/sample.mkv", " "]);
        assert!(view.handle_pasteboard_from_drag_session(&media));
        assert_eq!(view.accepted_drag_items(), &["file:///tmp/sample.mkv"]);

        let mut vr_vout = VoutThreadHandle::new(9, "vr");
        vr_vout.viewpoint_changeable = true;
        view.set_vout_thread(Arc::new(vr_vout))
            .expect("set_vout_thread should succeed");
        assert!(!view.mouse_down_can_move_window());
    }
}
