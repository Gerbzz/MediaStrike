//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/macosx/macosx_dragdrop.mm`
//! (and its paired interface `modules/gui/skins2/macosx/macosx_dragdrop.hpp`).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/gui/skins2/macosx/macosx_dragdrop.mm`
//! - Copyright (C) 2026 the VideoLAN team
//! - Authors: Fletcher Holt <fletcherholt649@gmail.com>,
//!            Felix Paul Kühne <fkuehne@videolan.org>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later distribution)
//!
//! Provides the macOS Cocoa `VLCDropView` drag-and-drop view adapter and
//! `MacOSXDragDrop` handler for the `skins2` interface: registers supported
//! pasteboard types, accepts drag operations with `DragOperation::Copy`,
//! converts dropped local paths to `file://` URIs (preserving existing URIs),
//! and enqueues `CmdAddItem` commands onto the `skins2` `AsyncQueue`.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Cocoa pasteboard UTIs registered by `VLCDropView::initWithFrame:handler:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PasteboardType {
    /// `NSPasteboardTypeFileURL` (`"public.file-url"`).
    FileUrl,
    /// `NSPasteboardTypeURL` (`"public.url"`).
    Url,
    /// `NSPasteboardTypeString` (`"public.utf8-plain-text"`).
    String,
}

impl PasteboardType {
    /// Returns the macOS Uniform Type Identifier (UTI) string for this pasteboard type.
    pub const fn uti(self) -> &'static str {
        match self {
            Self::FileUrl => "public.file-url",
            Self::Url => "public.url",
            Self::String => "public.utf8-plain-text",
        }
    }
}

/// Default dragged types registered by `VLCDropView`.
pub const DEFAULT_DRAGGED_TYPES: [PasteboardType; 3] = [
    PasteboardType::FileUrl,
    PasteboardType::Url,
    PasteboardType::String,
];

/// AppKit `NSDragOperation` constants relevant to `VLCDropView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum DragOperation {
    /// `NSDragOperationNone` (`0`).
    #[default]
    None = 0,
    /// `NSDragOperationCopy` (`1`).
    Copy = 1,
}

/// AppKit `NSAutoresizingMaskOptions` flags used when attaching `VLCDropView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct AutoresizingMask(pub u32);

impl AutoresizingMask {
    /// `NSViewNotSizable` (`0`).
    pub const NONE: Self = Self(0);
    /// `NSViewWidthSizable` (`1 << 1`).
    pub const WIDTH_SIZABLE: Self = Self(1 << 1);
    /// `NSViewHeightSizable` (`1 << 4`).
    pub const HEIGHT_SIZABLE: Self = Self(1 << 4);

    /// Combines two autoresizing bitmasks.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Checks whether all bits of `other` are set.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// AppKit `NSWindowOrderingMode` used when adding `VLCDropView` as a subview.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowOrderingMode {
    /// `NSWindowAbove`.
    Above,
    /// `NSWindowBelow`.
    Below,
    /// `NSWindowOut`.
    Out,
}

/// 2D rectangle mirroring AppKit `NSRect`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct DropRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl DropRect {
    /// Creates a new rectangle from origin and dimensions.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

/// Representation of a URL item read from an `NSPasteboard`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PasteboardUrl {
    /// Whether the entry satisfies `NSPasteboardURLReadingFileURLsOnlyKey`.
    pub is_file_url: bool,
    /// POSIX file path returned by `[NSURL path]` when `is_file_url` is true.
    pub path: Option<String>,
    /// Full URL string returned by `[NSURL absoluteString]`.
    pub absolute_string: String,
}

impl PasteboardUrl {
    /// Constructs a local file URL pasteboard item.
    pub fn file_url(path: impl Into<String>, absolute_string: impl Into<String>) -> Self {
        Self {
            is_file_url: true,
            path: Some(path.into()),
            absolute_string: absolute_string.into(),
        }
    }

    /// Constructs a generic (non-file or remote) URL pasteboard item.
    pub fn generic_url(absolute_string: impl Into<String>) -> Self {
        Self {
            is_file_url: false,
            path: None,
            absolute_string: absolute_string.into(),
        }
    }
}

/// Dragging pasteboard payload passed via `id<NSDraggingInfo>`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DraggingPasteboard {
    /// URL objects present on the pasteboard.
    pub urls: Vec<PasteboardUrl>,
    /// Plain string entries present on the pasteboard.
    pub strings: Vec<String>,
}

impl DraggingPasteboard {
    /// Creates an empty pasteboard.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `[pasteboard readObjectsForClasses:@[[NSURL class]] options:@{NSPasteboardURLReadingFileURLsOnlyKey: @YES}]`
    /// followed by collecting `[url path]`.
    pub fn read_file_paths(&self) -> Vec<&str> {
        self.urls
            .iter()
            .filter(|u| u.is_file_url)
            .filter_map(|u| u.path.as_deref())
            .collect()
    }

    /// Mirrors `[pasteboard readObjectsForClasses:@[[NSURL class]] options:nil]`
    /// followed by collecting `[url absoluteString]`.
    pub fn read_url_strings(&self) -> Vec<&str> {
        self.urls
            .iter()
            .map(|u| u.absolute_string.as_str())
            .collect()
    }
}

/// Port of `CmdAddItem` (`modules/gui/skins2/commands/cmd_add_item.hpp`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CmdAddItem {
    /// Owning interface thread identifier (`intf_thread_t *`).
    pub intf_id: usize,
    /// Item URI to enqueue.
    pub uri: String,
    /// Whether the item should begin playing immediately (`playNow`).
    pub play_now: bool,
}

impl CmdAddItem {
    /// Returns the command type identifier (`CmdAddItem::getType()`).
    pub const fn command_type(&self) -> &'static str {
        "add item"
    }
}

/// Thread-safe handle to the `skins2` `AsyncQueue` for `CmdAddItem` commands.
#[derive(Debug, Clone, Default)]
pub struct AsyncQueueHandle {
    inner: Arc<Mutex<VecDeque<CmdAddItem>>>,
}

impl AsyncQueueHandle {
    /// Creates a new empty queue handle.
    pub fn new() -> Self {
        Self::default()
    }

    /// Pushes a `CmdAddItem` onto the back of the queue.
    pub fn push(&self, cmd: CmdAddItem) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("async queue mutex poisoned".to_string()))?;
        guard.push_back(cmd);
        Ok(())
    }

    /// Drains all currently queued commands in FIFO order.
    pub fn drain_all(&self) -> VlcResult<Vec<CmdAddItem>> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("async queue mutex poisoned".to_string()))?;
        Ok(guard.drain(..).collect())
    }

    /// Returns the number of queued commands.
    pub fn len(&self) -> usize {
        self.inner.lock().map(|g| g.len()).unwrap_or(0)
    }

    /// Returns `true` if no commands are queued.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// Minimal representation of a Cocoa `NSWindow` hosting a `VLCDropView`.
#[derive(Debug, Clone, PartialEq)]
pub struct MacOsxWindow {
    /// Unique window identifier.
    pub window_id: usize,
    /// Bounds of `[m_pWindow contentView]`.
    pub content_bounds: DropRect,
    /// Active drop-view IDs attached to the content view.
    attached_drop_views: Vec<usize>,
}

impl MacOsxWindow {
    /// Creates a window descriptor with the given content view bounds.
    pub fn new(window_id: usize, content_bounds: DropRect) -> Self {
        Self {
            window_id,
            content_bounds,
            attached_drop_views: Vec::new(),
        }
    }

    /// Returns `true` if the given drop-view ID is currently a subview of the content view.
    pub fn has_subview(&self, view_id: usize) -> bool {
        self.attached_drop_views.contains(&view_id)
    }

    /// Returns the number of attached drop subviews.
    pub fn subview_count(&self) -> usize {
        self.attached_drop_views.len()
    }

    fn add_subview(&mut self, view_id: usize, ordering: WindowOrderingMode) {
        if self.attached_drop_views.contains(&view_id) {
            return;
        }
        match ordering {
            WindowOrderingMode::Above => self.attached_drop_views.push(view_id),
            WindowOrderingMode::Below => self.attached_drop_views.insert(0, view_id),
            WindowOrderingMode::Out => {}
        }
    }

    fn remove_subview(&mut self, view_id: usize) {
        self.attached_drop_views.retain(|&id| id != view_id);
    }
}

/// Shared handle to a `MacOsxWindow`.
pub type MacOsxWindowHandle = Arc<Mutex<MacOsxWindow>>;

/// Pure-Rust port of Cocoa `VLCDropView : NSView`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcDropView {
    /// Synthetic view identity for window subview tracking.
    pub view_id: usize,
    /// Frame rect passed to `initWithFrame:handler:`.
    pub frame: DropRect,
    /// Registered drag pasteboard types.
    pub registered_types: Vec<PasteboardType>,
    /// Autoresizing mask configured when added to the window's content view.
    pub autoresizing_mask: AutoresizingMask,
    /// Z-ordering relative to sibling views.
    pub ordering_mode: Option<WindowOrderingMode>,
    /// Mirrors `m_pHandler != nil`.
    pub handler_active: bool,
}

impl VlcDropView {
    /// Mirrors `-[VLCDropView initWithFrame:handler:]`.
    pub fn new(view_id: usize, frame: DropRect, handler_active: bool) -> Self {
        Self {
            view_id,
            frame,
            registered_types: DEFAULT_DRAGGED_TYPES.to_vec(),
            autoresizing_mask: AutoresizingMask::NONE,
            ordering_mode: None,
            handler_active,
        }
    }

    /// Mirrors `-[VLCDropView draggingEntered:]`.
    pub fn dragging_entered(&self, _pasteboard: &DraggingPasteboard) -> DragOperation {
        DragOperation::Copy
    }

    /// Mirrors `-[VLCDropView performDragOperation:]`.
    ///
    /// First attempts to read file URLs (`NSPasteboardURLReadingFileURLsOnlyKey: @YES`).
    /// If none are present, falls back to generic URLs. Returns `true` when any
    /// items were found and dispatched (if a handler is attached), or `false` otherwise.
    pub fn perform_drag_operation(
        &self,
        pasteboard: &DraggingPasteboard,
        handler: Option<&mut MacOsxDragDrop>,
    ) -> bool {
        let file_paths = pasteboard.read_file_paths();
        if !file_paths.is_empty() {
            if self.handler_active {
                if let Some(h) = handler {
                    h.handle_drop(&file_paths);
                }
            }
            return true;
        }

        let urls = pasteboard.read_url_strings();
        if !urls.is_empty() {
            if self.handler_active {
                if let Some(h) = handler {
                    h.handle_drop(&urls);
                }
            }
            return true;
        }

        false
    }
}

/// Pure-Rust port of `MacOSXDragDrop` (`modules/gui/skins2/macosx/macosx_dragdrop.hpp`
/// and `modules/gui/skins2/macosx/macosx_dragdrop.mm`).
#[derive(Debug)]
pub struct MacOsxDragDrop {
    /// Interface thread identifier (`intf_thread_t *pIntf`).
    intf_id: usize,
    /// Optional Cocoa window (`NSWindow *m_pWindow`).
    window: Option<MacOsxWindowHandle>,
    /// Owned drop view (`VLCDropView *m_pDropView`).
    drop_view: Option<VlcDropView>,
    /// Whether the first dropped item should start playing immediately (`m_playOnDrop`).
    play_on_drop: bool,
    /// Associated `GenericWindow *m_pWin` identifier.
    generic_window_id: Option<usize>,
    /// Destination `AsyncQueue` for `CmdAddItem` commands.
    queue: AsyncQueueHandle,
}

impl MacOsxDragDrop {
    /// Mirrors `MacOSXDragDrop::MacOSXDragDrop( intf_thread_t*, NSWindow*, bool, GenericWindow* )`.
    ///
    /// When `window` is `Some`, creates a `VlcDropView` sized to `content_bounds`,
    /// sets `NSViewWidthSizable | NSViewHeightSizable`, and adds it positioned `Above`.
    pub fn new(
        intf_id: usize,
        window: Option<MacOsxWindowHandle>,
        play_on_drop: bool,
        generic_window_id: Option<usize>,
        queue: AsyncQueueHandle,
    ) -> Self {
        let drop_view = window.as_ref().and_then(|win_handle| {
            let mut win = win_handle.lock().ok()?;
            let frame = win.content_bounds;
            let view_id = win.window_id.wrapping_mul(31).wrapping_add(1);
            let mut view = VlcDropView::new(view_id, frame, true);
            view.autoresizing_mask =
                AutoresizingMask::WIDTH_SIZABLE.union(AutoresizingMask::HEIGHT_SIZABLE);
            view.ordering_mode = Some(WindowOrderingMode::Above);
            win.add_subview(view.view_id, WindowOrderingMode::Above);
            Some(view)
        });

        Self {
            intf_id,
            window,
            drop_view,
            play_on_drop,
            generic_window_id,
            queue,
        }
    }

    /// Returns `true` if dropped files should play immediately (`getPlayOnDrop()`).
    pub const fn play_on_drop(&self) -> bool {
        self.play_on_drop
    }

    /// Returns the associated `GenericWindow` identifier (`getWindow()`).
    pub const fn generic_window_id(&self) -> Option<usize> {
        self.generic_window_id
    }

    /// Returns the owning interface thread identifier (`getIntf()`).
    pub const fn intf_id(&self) -> usize {
        self.intf_id
    }

    /// Returns a reference to the active `VlcDropView`, if attached.
    pub const fn drop_view(&self) -> Option<&VlcDropView> {
        self.drop_view.as_ref()
    }

    /// Returns a reference to the underlying `AsyncQueueHandle`.
    pub const fn queue(&self) -> &AsyncQueueHandle {
        &self.queue
    }

    /// Mirrors `MacOSXDragDrop::handleDrop( const char **files, int count )`.
    ///
    /// Converts each dropped path to a URI via [`vlc_path2uri`] (falling back to
    /// the raw string if it is already a URI), and pushes a [`CmdAddItem`] onto
    /// the [`AsyncQueueHandle`] with `play_now = self.play_on_drop && (i == 0)`.
    pub fn handle_drop<S: AsRef<str>>(&mut self, files: &[S]) {
        for (i, file) in files.iter().enumerate() {
            let raw = file.as_ref();
            let uri = resolve_drop_uri(raw);
            let play_now = self.play_on_drop && (i == 0);
            let cmd = CmdAddItem {
                intf_id: self.intf_id,
                uri,
                play_now,
            };
            let _ = self.queue.push(cmd);
        }
    }

    /// Executes `VLCDropView::performDragOperation:` against this handler.
    pub fn perform_drop(&mut self, pasteboard: &DraggingPasteboard) -> VlcResult<bool> {
        let view = self
            .drop_view
            .clone()
            .ok_or_else(|| VlcError::NoObj)?;
        Ok(view.perform_drag_operation(pasteboard, Some(self)))
    }
}

impl Drop for MacOsxDragDrop {
    /// Mirrors `MacOSXDragDrop::~MacOSXDragDrop()`:
    /// clears `m_pDropView->m_pHandler`, removes the view from its superview,
    /// and releases `m_pDropView`.
    fn drop(&mut self) {
        if let Some(mut view) = self.drop_view.take() {
            view.handler_active = false;
            if let Some(win_handle) = &self.window {
                if let Ok(mut win) = win_handle.lock() {
                    win.remove_subview(view.view_id);
                }
            }
        }
    }
}

/// Checks whether a byte is an RFC 3986 §2.3 unreserved character (`isurisafe` in `src/text/url.c`).
const fn is_uri_safe(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'-' | b'.' | b'_' | b'~')
}

/// Percent-encodes UTF-8 bytes into URI form (uppercase hex `%XX`, space as `%20`).
pub fn encode_uri_bytes(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if is_uri_safe(b) {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0f) as usize] as char);
        }
    }
    out
}

/// Checks whether `s` begins with a `scheme://` prefix per RFC 3986 §3.1.
fn has_uri_scheme(s: &str) -> bool {
    let Some(pos) = s.find("://") else {
        return false;
    };
    let scheme = &s[..pos];
    let mut bytes = scheme.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    first.is_ascii_alphabetic()
        && bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

/// Pure-Rust port of `vlc_path2uri( const char *path, const char *scheme )` for POSIX paths.
///
/// Returns `None` if `path` is empty, already has a `scheme://` prefix, or cannot
/// be resolved from a relative path.
pub fn vlc_path2uri(path: &str, scheme: Option<&str>) -> Option<String> {
    if path.is_empty() {
        return None;
    }
    if scheme.is_none() && path == "-" {
        return Some("fd://0".to_string());
    }
    if has_uri_scheme(path) {
        return None;
    }

    let scheme_str = scheme.unwrap_or("file");

    if let Some(rest) = path.strip_prefix('/') {
        let mut buf = format!("{scheme_str}://");
        for component in rest.split('/') {
            buf.push('/');
            buf.push_str(&encode_uri_bytes(component));
        }
        return Some(buf);
    }

    // Relative path: resolve against current working directory, matching `vlc_getcwd()`.
    let cwd = std::env::current_dir().ok()?;
    let joined = cwd.join(path);
    let joined_str = joined.to_str()?;
    if joined_str.starts_with('/') {
        vlc_path2uri(joined_str, scheme)
    } else {
        // Windows or non-POSIX CWD fallback: normalize backslashes for file:// URI.
        let normalized = joined_str.replace('\\', "/");
        let trimmed = normalized.trim_start_matches('/');
        let mut buf = format!("{scheme_str}://");
        for component in trimmed.split('/') {
            buf.push('/');
            buf.push_str(&encode_uri_bytes(component));
        }
        Some(buf)
    }
}

/// Resolves a dropped file path or URI string into a media URI, mirroring lines 172–178 of
/// `macosx_dragdrop.mm`.
pub fn resolve_drop_uri(file: &str) -> String {
    vlc_path2uri(file, None).unwrap_or_else(|| file.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_drop_view_registers_types_and_attaches_to_window() {
        let win = Arc::new(Mutex::new(MacOsxWindow::new(
            7,
            DropRect::new(0.0, 0.0, 640.0, 480.0),
        )));
        let queue = AsyncQueueHandle::new();

        let view_id = {
            let handler = MacOsxDragDrop::new(1, Some(Arc::clone(&win)), true, Some(42), queue);
            assert!(handler.play_on_drop());
            assert_eq!(handler.generic_window_id(), Some(42));

            let view = handler.drop_view().expect("drop view must be attached");
            assert_eq!(view.registered_types, DEFAULT_DRAGGED_TYPES);
            assert_eq!(view.frame, DropRect::new(0.0, 0.0, 640.0, 480.0));
            assert!(view
                .autoresizing_mask
                .contains(AutoresizingMask::WIDTH_SIZABLE));
            assert!(view
                .autoresizing_mask
                .contains(AutoresizingMask::HEIGHT_SIZABLE));
            assert_eq!(view.ordering_mode, Some(WindowOrderingMode::Above));
            assert_eq!(
                view.dragging_entered(&DraggingPasteboard::new()),
                DragOperation::Copy
            );
            assert!(win.lock().unwrap().has_subview(view.view_id));
            view.view_id
        };

        // Dropping MacOsxDragDrop must remove the subview from the window.
        let win_guard = win.lock().unwrap();
        assert!(!win_guard.has_subview(view_id));
        assert_eq!(win_guard.subview_count(), 0);
    }

    #[test]
    fn test_handle_drop_play_on_drop_first_item_only() {
        let queue = AsyncQueueHandle::new();
        let mut handler = MacOsxDragDrop::new(9, None, true, None, queue.clone());

        handler.handle_drop(&["/Users/alice/My Video.mp4", "/Users/alice/next.mkv"]);

        let cmds = queue.drain_all().unwrap();
        assert_eq!(cmds.len(), 2);
        assert_eq!(cmds[0].intf_id, 9);
        assert_eq!(cmds[0].uri, "file:///Users/alice/My%20Video.mp4");
        assert!(cmds[0].play_now);
        assert_eq!(cmds[0].command_type(), "add item");

        assert_eq!(cmds[1].uri, "file:///Users/alice/next.mkv");
        assert!(!cmds[1].play_now);
    }

    #[test]
    fn test_handle_drop_preserves_existing_uris_and_respects_play_on_drop_false() {
        let queue = AsyncQueueHandle::new();
        let mut handler = MacOsxDragDrop::new(3, None, false, None, queue.clone());

        handler.handle_drop(&["https://example.com/live.m3u8", "rtsp://cam.local/stream"]);

        let cmds = queue.drain_all().unwrap();
        assert_eq!(cmds.len(), 2);
        assert_eq!(cmds[0].uri, "https://example.com/live.m3u8");
        assert!(!cmds[0].play_now);
        assert_eq!(cmds[1].uri, "rtsp://cam.local/stream");
        assert!(!cmds[1].play_now);
    }

    #[test]
    fn test_perform_drag_operation_precedence_and_empty_pasteboard() {
        let win = Arc::new(Mutex::new(MacOsxWindow::new(
            1,
            DropRect::new(0.0, 0.0, 320.0, 240.0),
        )));
        let queue = AsyncQueueHandle::new();
        let mut handler = MacOsxDragDrop::new(5, Some(win), true, None, queue.clone());

        // Empty pasteboard returns false.
        let empty = DraggingPasteboard::new();
        assert!(!handler.perform_drop(&empty).unwrap());
        assert!(queue.is_empty());

        // Pasteboard with both file URL and generic URL prioritizes file URLs.
        let mixed = DraggingPasteboard {
            urls: vec![
                PasteboardUrl::generic_url("https://example.com/fallback.mp4"),
                PasteboardUrl::file_url("/tmp/clip 1.mov", "file:///tmp/clip%201.mov"),
            ],
            strings: Vec::new(),
        };
        assert!(handler.perform_drop(&mixed).unwrap());
        let cmds = queue.drain_all().unwrap();
        assert_eq!(cmds.len(), 1);
        assert_eq!(cmds[0].uri, "file:///tmp/clip%201.mov");
        assert!(cmds[0].play_now);

        // Pasteboard with only generic URLs uses absoluteString.
        let remote_only = DraggingPasteboard {
            urls: vec![PasteboardUrl::generic_url("https://example.com/stream.ogg")],
            strings: Vec::new(),
        };
        assert!(handler.perform_drop(&remote_only).unwrap());
        let cmds = queue.drain_all().unwrap();
        assert_eq!(cmds.len(), 1);
        assert_eq!(cmds[0].uri, "https://example.com/stream.ogg");
    }

    #[test]
    fn test_vlc_path2uri_edge_cases() {
        assert_eq!(vlc_path2uri("", None), None);
        assert_eq!(vlc_path2uri("-", None), Some("fd://0".to_string()));
        assert_eq!(vlc_path2uri("/", None), Some("file:///".to_string()));
        assert_eq!(
            vlc_path2uri("/media/100% pure+mix.flac", None),
            Some("file:///media/100%25%20pure%2Bmix.flac".to_string())
        );
        assert_eq!(vlc_path2uri("http://example.com/a", None), None);
        assert_eq!(
            resolve_drop_uri("http://example.com/a"),
            "http://example.com/a"
        );
    }
}
