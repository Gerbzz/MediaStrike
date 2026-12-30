//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/os2/os2_dragdrop.hpp`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/skins2/os2/os2_dragdrop.hpp`
//! - Copyright (C) 2003, 2013 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>,
//!   Olivier Teulière <ipkiss@via.ecp.fr>,
//!   KO Myung-Hun <komh@chollian.net>
//! - License: GPL-2.0-or-later (compatible with MediaStrike LGPL-2.1-or-later / GPL-2.0-or-later crate provenance)
//!
//! Provides the OS/2 skins2 drag-and-drop handler (`OS2DragDrop`), inheriting
//! `SkinObject` ownership (`SkinIntf`), the `playOnDrop` flag (`m_playOnDrop`),
//! and the associated `GenericWindow` reference (`m_pWin`) in 100% safe pure Rust.

use crate::prelude::*;

/// Window type mirroring `GenericWindow::WindowType_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum GenericWindowType {
    #[default]
    TopWindow,
    VoutWindow,
    FullscreenWindow,
    FscWindow,
}

/// Minimal interface context mirroring `intf_thread_t` / `SkinObject` ownership.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SkinIntf {
    pub id: u64,
    pub name: String,
}

impl SkinIntf {
    /// Creates a new `SkinIntf` descriptor.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

impl Default for SkinIntf {
    fn default() -> Self {
        Self {
            id: 0,
            name: "skins2".to_string(),
        }
    }
}

/// Pure-Rust representation of an associated `GenericWindow` (`m_pWin`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct GenericWindowRef {
    pub id: u64,
    pub window_type: GenericWindowType,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub drag_drop: bool,
    pub play_on_drop: bool,
    pub visible: bool,
}

impl GenericWindowRef {
    /// Creates a new `GenericWindowRef` with default geometry at origin.
    pub fn new(id: u64, window_type: GenericWindowType, drag_drop: bool, play_on_drop: bool) -> Self {
        Self {
            id,
            window_type,
            left: 0,
            top: 0,
            width: 0,
            height: 0,
            drag_drop,
            play_on_drop,
            visible: false,
        }
    }
}

/// A normalized dropped item prepared for playlist enqueueing (`CmdAddItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DroppedItem {
    pub path: String,
    pub play_now: bool,
}

/// OS/2 drag-and-drop handler (`OS2DragDrop : public SkinObject`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct OS2DragDrop {
    /// Base `SkinObject` interface context (`m_pIntf`).
    intf: SkinIntf,
    /// Indicates whether the file(s) must be played immediately (`m_playOnDrop`).
    m_play_on_drop: bool,
    /// Associated target window (`m_pWin`).
    m_p_win: Option<GenericWindowRef>,
}

/// Idiomatic Rust casing alias for [`OS2DragDrop`].
pub type Os2DragDrop = OS2DragDrop;

impl OS2DragDrop {
    /// Constructs an `OS2DragDrop` handler mirroring
    /// `OS2DragDrop( intf_thread_t *pIntf, bool playOnDrop, GenericWindow* pWin )`.
    pub fn new(intf: SkinIntf, play_on_drop: bool, win: Option<GenericWindowRef>) -> Self {
        Self {
            intf,
            m_play_on_drop: play_on_drop,
            m_p_win: win,
        }
    }

    /// Returns the `SkinObject` interface context (`getIntf()`).
    pub fn get_intf(&self) -> &SkinIntf {
        &self.intf
    }

    /// Returns whether dropped file(s) must be played immediately (`m_playOnDrop`).
    pub fn play_on_drop(&self) -> bool {
        self.m_play_on_drop
    }

    /// Updates whether dropped file(s) must be played immediately (`m_playOnDrop`).
    pub fn set_play_on_drop(&mut self, play_on_drop: bool) {
        self.m_play_on_drop = play_on_drop;
    }

    /// Returns the associated `GenericWindow` (`m_pWin`), if present.
    pub fn window(&self) -> Option<&GenericWindowRef> {
        self.m_p_win.as_ref()
    }

    /// Returns a mutable reference to the associated `GenericWindow` (`m_pWin`), if present.
    pub fn window_mut(&mut self) -> Option<&mut GenericWindowRef> {
        self.m_p_win.as_mut()
    }

    /// Validates whether the associated `GenericWindow` accepts drag-and-drop.
    pub fn validate_target(&self) -> VlcResult<&GenericWindowRef> {
        let win = self
            .m_p_win
            .as_ref()
            .ok_or_else(|| VlcError::InvalidArg("OS2DragDrop has no associated GenericWindow".into()))?;
        if !win.drag_drop {
            return Err(VlcError::Unsupported(format!(
                "GenericWindow {} has drag_drop disabled",
                win.id
            )));
        }
        Ok(win)
    }

    /// Prepares dropped file paths into playlist items respecting `m_playOnDrop`.
    ///
    /// Only the first dropped item receives `play_now = true` when `m_playOnDrop`
    /// is enabled; empty paths are rejected with [`VlcError::InvalidArg`].
    pub fn prepare_dropped_items(&self, files: &[&str]) -> VlcResult<Vec<DroppedItem>> {
        let mut items = Vec::with_capacity(files.len());
        for (idx, &raw) in files.iter().enumerate() {
            if raw.is_empty() {
                return Err(VlcError::InvalidArg(format!(
                    "dropped file entry at index {idx} is empty"
                )));
            }
            items.push(DroppedItem {
                path: raw.to_string(),
                play_now: self.m_play_on_drop && idx == 0,
            });
        }
        Ok(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_preserves_intf_play_on_drop_and_window() {
        let intf = SkinIntf::new(101, "os2_skins2");
        let win = GenericWindowRef::new(7, GenericWindowType::TopWindow, true, true);

        let handler = OS2DragDrop::new(intf.clone(), true, Some(win.clone()));

        assert_eq!(handler.get_intf(), &intf);
        assert!(handler.play_on_drop());
        assert_eq!(handler.window(), Some(&win));
    }

    #[test]
    fn validate_target_checks_window_presence_and_drag_drop_flag() {
        let no_win = OS2DragDrop::new(SkinIntf::default(), false, None);
        assert!(matches!(no_win.validate_target(), Err(VlcError::InvalidArg(_))));

        let disabled_win = GenericWindowRef::new(2, GenericWindowType::VoutWindow, false, false);
        let disabled = Os2DragDrop::new(SkinIntf::default(), false, Some(disabled_win));
        assert!(matches!(
            disabled.validate_target(),
            Err(VlcError::Unsupported(_))
        ));

        let enabled_win = GenericWindowRef::new(3, GenericWindowType::TopWindow, true, true);
        let enabled = OS2DragDrop::new(SkinIntf::default(), true, Some(enabled_win));
        assert_eq!(enabled.validate_target().map(|w| w.id), Ok(3));
    }

    #[test]
    fn prepare_dropped_items_sets_play_now_and_rejects_empty_paths() {
        let mut handler = OS2DragDrop::new(SkinIntf::default(), true, None);
        let items = handler
            .prepare_dropped_items(&["C:\\media\\first.mp4", "C:\\media\\second.flac"])
            .expect("non-empty paths should succeed");
        assert_eq!(items.len(), 2);
        assert!(items[0].play_now);
        assert!(!items[1].play_now);

        handler.set_play_on_drop(false);
        let queued = handler
            .prepare_dropped_items(&["C:\\media\\queued.ogg"])
            .expect("single path should succeed");
        assert!(!queued[0].play_now);

        let err = handler
            .prepare_dropped_items(&["C:\\media\\ok.mp3", ""])
            .expect_err("empty entry must return InvalidArg");
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
