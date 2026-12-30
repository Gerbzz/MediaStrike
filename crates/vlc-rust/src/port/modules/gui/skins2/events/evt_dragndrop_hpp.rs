//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/events/evt_dragndrop.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/events/evt_dragndrop.hpp`
//! - Copyright (C) 2011 the VideoLAN team
//! - Author: Erwan Tulou <erwan10 At videolan Dot org>
//! - License: GPL-2.0-or-later (GNU General Public License v2.0 or later)
//!
//! Defines the skins2 drag-and-drop OS event types (`EvtDrag`, `EvtDragEnter`,
//! `EvtDragLeave`, `EvtDragOver`, `EvtDragDrop`) and their string event identifiers,
//! cursor coordinates, and dropped file lists.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Interface thread handle identifier corresponding to `intf_thread_t *pIntf`
/// passed to `EvtGeneric` / `SkinObject` constructors in upstream `skins2`.
pub type IntfThreadRef = Option<usize>;

/// Common interface matching `EvtGeneric::getAsString()` from `evt_generic.hpp`.
pub trait SkinEvent {
    /// Returns the static event identifier string (mirrors `getAsString()`).
    fn as_event_str(&self) -> &'static str;

    /// Returns an owned string representation of the event type (mirrors `getAsString()`).
    fn get_as_string(&self) -> String {
        self.as_event_str().to_owned()
    }
}

/// Drag'n'Drop generic event (`EvtDrag : public EvtGeneric`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtDrag {
    intf: IntfThreadRef,
}

impl EvtDrag {
    /// Canonical event string returned by `EvtDrag::getAsString()`.
    pub const EVENT_NAME: &'static str = "drag";

    /// Constructs a generic drag event for the given interface thread handle.
    pub const fn new(intf: IntfThreadRef) -> Self {
        Self { intf }
    }

    /// Returns the associated interface thread reference.
    pub const fn intf(&self) -> IntfThreadRef {
        self.intf
    }

    /// Returns `"drag"`.
    pub const fn get_as_string(&self) -> &'static str {
        Self::EVENT_NAME
    }
}

impl SkinEvent for EvtDrag {
    fn as_event_str(&self) -> &'static str {
        Self::EVENT_NAME
    }
}

impl fmt::Display for EvtDrag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Self::EVENT_NAME)
    }
}

/// Drag-enter event (`EvtDragEnter : public EvtDrag`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtDragEnter {
    base: EvtDrag,
}

impl EvtDragEnter {
    /// Canonical event string returned by `EvtDragEnter::getAsString()`.
    pub const EVENT_NAME: &'static str = "drag:enter";

    /// Constructs a drag-enter event for the given interface thread handle.
    pub const fn new(intf: IntfThreadRef) -> Self {
        Self {
            base: EvtDrag::new(intf),
        }
    }

    /// Returns the underlying base [`EvtDrag`].
    pub const fn as_drag(&self) -> &EvtDrag {
        &self.base
    }

    /// Returns the associated interface thread reference.
    pub const fn intf(&self) -> IntfThreadRef {
        self.base.intf()
    }

    /// Returns `"drag:enter"`.
    pub const fn get_as_string(&self) -> &'static str {
        Self::EVENT_NAME
    }
}

impl SkinEvent for EvtDragEnter {
    fn as_event_str(&self) -> &'static str {
        Self::EVENT_NAME
    }
}

impl fmt::Display for EvtDragEnter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Self::EVENT_NAME)
    }
}

/// Drag-leave event (`EvtDragLeave : public EvtDrag`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtDragLeave {
    base: EvtDrag,
}

impl EvtDragLeave {
    /// Canonical event string returned by `EvtDragLeave::getAsString()`.
    pub const EVENT_NAME: &'static str = "drag:leave";

    /// Constructs a drag-leave event for the given interface thread handle.
    pub const fn new(intf: IntfThreadRef) -> Self {
        Self {
            base: EvtDrag::new(intf),
        }
    }

    /// Returns the underlying base [`EvtDrag`].
    pub const fn as_drag(&self) -> &EvtDrag {
        &self.base
    }

    /// Returns the associated interface thread reference.
    pub const fn intf(&self) -> IntfThreadRef {
        self.base.intf()
    }

    /// Returns `"drag:leave"`.
    pub const fn get_as_string(&self) -> &'static str {
        Self::EVENT_NAME
    }
}

impl SkinEvent for EvtDragLeave {
    fn as_event_str(&self) -> &'static str {
        Self::EVENT_NAME
    }
}

impl fmt::Display for EvtDragLeave {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(Self::EVENT_NAME)
    }
}

/// Drag-over event carrying cursor coordinates (`EvtDragOver : public EvtDrag`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EvtDragOver {
    base: EvtDrag,
    x_pos: i32,
    y_pos: i32,
}

impl EvtDragOver {
    /// Canonical event string returned by `EvtDragOver::getAsString()`.
    pub const EVENT_NAME: &'static str = "drag:over";

    /// Constructs a drag-over event at position `(x, y)`.
    pub const fn new(intf: IntfThreadRef, x: i32, y: i32) -> Self {
        Self {
            base: EvtDrag::new(intf),
            x_pos: x,
            y_pos: y,
        }
    }

    /// Returns the underlying base [`EvtDrag`].
    pub const fn as_drag(&self) -> &EvtDrag {
        &self.base
    }

    /// Returns the associated interface thread reference.
    pub const fn intf(&self) -> IntfThreadRef {
        self.base.intf()
    }

    /// Returns `"drag:over"`.
    pub const fn get_as_string(&self) -> &'static str {
        Self::EVENT_NAME
    }

    /// Returns the X coordinate of the event (`getXPos()`).
    pub const fn get_x_pos(&self) -> i32 {
        self.x_pos
    }

    /// Returns the Y coordinate of the event (`getYPos()`).
    pub const fn get_y_pos(&self) -> i32 {
        self.y_pos
    }

    /// Returns the event coordinates as `(x, y)`.
    pub const fn coords(&self) -> (i32, i32) {
        (self.x_pos, self.y_pos)
    }

    /// Converts the event coordinates to a [`VlcValue::Coords`].
    pub const fn coords_value(&self) -> VlcValue {
        VlcValue::Coords {
            x: self.x_pos,
            y: self.y_pos,
        }
    }
}

impl SkinEvent for EvtDragOver {
    fn as_event_str(&self) -> &'static str {
        Self::EVENT_NAME
    }
}

impl fmt::Display for EvtDragOver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}({},{})", Self::EVENT_NAME, self.x_pos, self.y_pos)
    }
}

/// Drag-drop event carrying cursor coordinates and dropped file paths/URIs
/// (`EvtDragDrop : public EvtDrag`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EvtDragDrop {
    base: EvtDrag,
    files: Vec<String>,
    x_pos: i32,
    y_pos: i32,
}

impl EvtDragDrop {
    /// Canonical event string returned by `EvtDragDrop::getAsString()`.
    pub const EVENT_NAME: &'static str = "drag:drop";

    /// Constructs a drag-drop event at position `(x, y)` with the given `files` list.
    pub fn new(intf: IntfThreadRef, x: i32, y: i32, files: Vec<String>) -> Self {
        Self {
            base: EvtDrag::new(intf),
            files,
            x_pos: x,
            y_pos: y,
        }
    }

    /// Constructs a drag-drop event from any iterator of string-like file entries.
    pub fn from_iter<I, S>(intf: IntfThreadRef, x: i32, y: i32, files: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self::new(intf, x, y, files.into_iter().map(Into::into).collect())
    }

    /// Returns the underlying base [`EvtDrag`].
    pub const fn as_drag(&self) -> &EvtDrag {
        &self.base
    }

    /// Returns the associated interface thread reference.
    pub const fn intf(&self) -> IntfThreadRef {
        self.base.intf()
    }

    /// Returns `"drag:drop"`.
    pub const fn get_as_string(&self) -> &'static str {
        Self::EVENT_NAME
    }

    /// Returns the X coordinate of the event (`getXPos()`).
    pub const fn get_x_pos(&self) -> i32 {
        self.x_pos
    }

    /// Returns the Y coordinate of the event (`getYPos()`).
    pub const fn get_y_pos(&self) -> i32 {
        self.y_pos
    }

    /// Returns the event coordinates as `(x, y)`.
    pub const fn coords(&self) -> (i32, i32) {
        (self.x_pos, self.y_pos)
    }

    /// Converts the event coordinates to a [`VlcValue::Coords`].
    pub const fn coords_value(&self) -> VlcValue {
        VlcValue::Coords {
            x: self.x_pos,
            y: self.y_pos,
        }
    }

    /// Returns the dropped file paths/URIs (`getFiles()`).
    pub fn get_files(&self) -> &[String] {
        &self.files
    }

    /// Consumes the event and returns the owned list of dropped files.
    pub fn into_files(self) -> Vec<String> {
        self.files
    }
}

impl SkinEvent for EvtDragDrop {
    fn as_event_str(&self) -> &'static str {
        Self::EVENT_NAME
    }
}

impl fmt::Display for EvtDragDrop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}({},{},files={})",
            Self::EVENT_NAME,
            self.x_pos,
            self.y_pos,
            self.files.len()
        )
    }
}

/// Unified polymorphic representation of the `EvtDrag` class hierarchy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DragEvent {
    Drag(EvtDrag),
    Enter(EvtDragEnter),
    Leave(EvtDragLeave),
    Over(EvtDragOver),
    Drop(EvtDragDrop),
}

impl DragEvent {
    /// Returns the canonical event string matching C++ virtual `getAsString()`.
    pub fn get_as_string(&self) -> &'static str {
        match self {
            Self::Drag(e) => e.get_as_string(),
            Self::Enter(e) => e.get_as_string(),
            Self::Leave(e) => e.get_as_string(),
            Self::Over(e) => e.get_as_string(),
            Self::Drop(e) => e.get_as_string(),
        }
    }

    /// Returns the associated interface thread reference.
    pub fn intf(&self) -> IntfThreadRef {
        match self {
            Self::Drag(e) => e.intf(),
            Self::Enter(e) => e.intf(),
            Self::Leave(e) => e.intf(),
            Self::Over(e) => e.intf(),
            Self::Drop(e) => e.intf(),
        }
    }

    /// Returns `(x, y)` coordinates for positional drag events (`Over` and `Drop`).
    pub fn coords(&self) -> Option<(i32, i32)> {
        match self {
            Self::Over(e) => Some(e.coords()),
            Self::Drop(e) => Some(e.coords()),
            Self::Drag(_) | Self::Enter(_) | Self::Leave(_) => None,
        }
    }

    /// Returns dropped files for [`DragEvent::Drop`], or `None` for other variants.
    pub fn files(&self) -> Option<&[String]> {
        match self {
            Self::Drop(e) => Some(e.get_files()),
            _ => None,
        }
    }
}

impl SkinEvent for DragEvent {
    fn as_event_str(&self) -> &'static str {
        self.get_as_string()
    }
}

impl fmt::Display for DragEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Drag(e) => e.fmt(f),
            Self::Enter(e) => e.fmt(f),
            Self::Leave(e) => e.fmt(f),
            Self::Over(e) => e.fmt(f),
            Self::Drop(e) => e.fmt(f),
        }
    }
}

impl From<EvtDrag> for DragEvent {
    fn from(e: EvtDrag) -> Self {
        Self::Drag(e)
    }
}

impl From<EvtDragEnter> for DragEvent {
    fn from(e: EvtDragEnter) -> Self {
        Self::Enter(e)
    }
}

impl From<EvtDragLeave> for DragEvent {
    fn from(e: EvtDragLeave) -> Self {
        Self::Leave(e)
    }
}

impl From<EvtDragOver> for DragEvent {
    fn from(e: EvtDragOver) -> Self {
        Self::Over(e)
    }
}

impl From<EvtDragDrop> for DragEvent {
    fn from(e: EvtDragDrop) -> Self {
        Self::Drop(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_strings_match_upstream() {
        let drag = EvtDrag::new(Some(1));
        let enter = EvtDragEnter::new(Some(1));
        let leave = EvtDragLeave::new(Some(1));
        let over = EvtDragOver::new(Some(1), 10, 20);
        let drop_evt = EvtDragDrop::new(Some(1), 30, 40, vec!["file:///a.mp4".to_string()]);

        assert_eq!(drag.get_as_string(), "drag");
        assert_eq!(enter.get_as_string(), "drag:enter");
        assert_eq!(leave.get_as_string(), "drag:leave");
        assert_eq!(over.get_as_string(), "drag:over");
        assert_eq!(drop_evt.get_as_string(), "drag:drop");

        assert_eq!(SkinEvent::get_as_string(&drag), "drag");
        assert_eq!(SkinEvent::get_as_string(&enter), "drag:enter");
        assert_eq!(SkinEvent::get_as_string(&leave), "drag:leave");
        assert_eq!(SkinEvent::get_as_string(&over), "drag:over");
        assert_eq!(SkinEvent::get_as_string(&drop_evt), "drag:drop");
    }

    #[test]
    fn drag_over_preserves_coordinates_and_intf() {
        let over = EvtDragOver::new(Some(42), -15, 320);
        assert_eq!(over.intf(), Some(42));
        assert_eq!(over.as_drag().intf(), Some(42));
        assert_eq!(over.get_x_pos(), -15);
        assert_eq!(over.get_y_pos(), 320);
        assert_eq!(over.coords(), (-15, 320));
        assert_eq!(over.coords_value(), VlcValue::Coords { x: -15, y: 320 });
    }

    #[test]
    fn drag_drop_preserves_files_and_coordinates() {
        let inputs = ["file:///media/song.flac", "/tmp/video.mkv"];
        let drop_evt = EvtDragDrop::from_iter(None, 128, 256, inputs);

        assert_eq!(drop_evt.intf(), None);
        assert_eq!(drop_evt.get_x_pos(), 128);
        assert_eq!(drop_evt.get_y_pos(), 256);
        assert_eq!(drop_evt.coords(), (128, 256));
        assert_eq!(
            drop_evt.get_files(),
            &["file:///media/song.flac".to_string(), "/tmp/video.mkv".to_string()]
        );
        assert_eq!(
            drop_evt.clone().into_files(),
            vec!["file:///media/song.flac".to_string(), "/tmp/video.mkv".to_string()]
        );
    }

    #[test]
    fn polymorphic_drag_event_dispatch() {
        let events: Vec<DragEvent> = vec![
            EvtDrag::new(Some(7)).into(),
            EvtDragEnter::new(Some(7)).into(),
            EvtDragLeave::new(Some(7)).into(),
            EvtDragOver::new(Some(7), 5, 6).into(),
            EvtDragDrop::from_iter(Some(7), 8, 9, ["clip.mp4"]).into(),
        ];

        let names: Vec<&str> = events.iter().map(DragEvent::get_as_string).collect();
        assert_eq!(
            names,
            vec!["drag", "drag:enter", "drag:leave", "drag:over", "drag:drop"]
        );

        assert_eq!(events[0].coords(), None);
        assert_eq!(events[1].coords(), None);
        assert_eq!(events[2].coords(), None);
        assert_eq!(events[3].coords(), Some((5, 6)));
        assert_eq!(events[4].coords(), Some((8, 9)));
        assert_eq!(events[3].files(), None);
        assert_eq!(events[4].files(), Some(&["clip.mp4".to_string()][..]));
        for ev in &events {
            assert_eq!(ev.intf(), Some(7));
        }
    }
}
