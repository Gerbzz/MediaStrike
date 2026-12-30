//! Pure-Rust port of upstream `videolan/vlc` `modules/gui/skins2/os2/os2_dragdrop.cpp`.
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2003, 2013 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière, KO Myung-Hun
//! - Licensed under the GNU General Public License, version 2 or later
//!   (`GPL-2.0-or-later`).
//!
//! In upstream VLC, `os2_dragdrop.cpp` (guarded by `OS2_SKINS`) provides the
//! constructor for `OS2DragDrop`, inheriting from `SkinObject` and storing
//! `m_playOnDrop` and `m_pWin`.

#[allow(unused_imports)]
use crate::prelude::*;

/// Upstream preprocessor guard name gating the OS/2 skins2 drag-and-drop implementation.
pub const UPSTREAM_OS2_SKINS_GUARD: &str = "OS2_SKINS";

/// Safe handle representing upstream `intf_thread_t *pIntf` passed to `SkinObject`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct IntfThreadRef {
    pub id: usize,
}

impl IntfThreadRef {
    /// Creates an interface reference from a non-zero identifier.
    pub const fn new(id: usize) -> Self {
        Self { id }
    }
}

/// Safe handle representing upstream `GenericWindow *pWin`.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct GenericWindowHandle {
    pub id: usize,
    pub name: String,
}

impl GenericWindowHandle {
    /// Creates a window handle with an identifier and optional diagnostic name.
    pub fn new(id: usize, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

/// Base `SkinObject` state initialized by `OS2DragDrop::OS2DragDrop(intf_thread_t *, ...)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SkinObjectState {
    pub intf: Option<IntfThreadRef>,
}

impl SkinObjectState {
    /// Constructs a `SkinObjectState` bound to an optional interface reference.
    pub const fn new(intf: Option<IntfThreadRef>) -> Self {
        Self { intf }
    }
}

/// OS/2 skins2 drag-and-drop handler (`OS2DragDrop`).
///
/// Mirrors `OS2DragDrop::OS2DragDrop(intf_thread_t *pIntf, bool playOnDrop, GenericWindow *pWin)`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Os2DragDrop {
    skin_object: SkinObjectState,
    play_on_drop: bool,
    window: Option<GenericWindowHandle>,
}

/// Exact upstream C++ class name alias for `Os2DragDrop`.
#[allow(non_camel_case_types)]
pub type OS2DragDrop = Os2DragDrop;

impl Os2DragDrop {
    /// Constructs an `Os2DragDrop` instance, initializing its base `SkinObject`
    /// state, `m_playOnDrop`, and `m_pWin`.
    pub fn new(
        intf: Option<IntfThreadRef>,
        play_on_drop: bool,
        window: Option<GenericWindowHandle>,
    ) -> Self {
        Self {
            skin_object: SkinObjectState::new(intf),
            play_on_drop,
            window,
        }
    }

    /// Returns the underlying `SkinObject` state.
    pub const fn skin_object(&self) -> &SkinObjectState {
        &self.skin_object
    }

    /// Returns the interface reference passed to `SkinObject(pIntf)`.
    pub const fn intf(&self) -> Option<IntfThreadRef> {
        self.skin_object.intf
    }

    /// Returns whether dropped files should be played immediately (`m_playOnDrop`).
    pub const fn play_on_drop(&self) -> bool {
        self.play_on_drop
    }

    /// Updates whether dropped files should be played immediately (`m_playOnDrop`).
    pub fn set_play_on_drop(&mut self, play_on_drop: bool) {
        self.play_on_drop = play_on_drop;
    }

    /// Returns the associated `GenericWindow` handle (`m_pWin`), if any.
    pub const fn window(&self) -> Option<&GenericWindowHandle> {
        self.window.as_ref()
    }

    /// Returns `true` when a target `GenericWindow` is attached (`m_pWin != nullptr`).
    pub const fn has_window(&self) -> bool {
        self.window.is_some()
    }

    /// Validates that both the skins interface and target window handles are present.
    pub fn validate(&self) -> VlcResult<()> {
        if self.skin_object.intf.is_none() {
            return Err(VlcError::InvalidArg(
                "OS2DragDrop requires a valid SkinObject interface reference".to_owned(),
            ));
        }
        if self.window.is_none() {
            return Err(VlcError::InvalidArg(
                "OS2DragDrop requires a valid GenericWindow handle".to_owned(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_initializes_skin_object_and_fields() {
        let intf = IntfThreadRef::new(42);
        let win = GenericWindowHandle::new(7, "MainWindow");
        let dd = OS2DragDrop::new(Some(intf), true, Some(win.clone()));

        assert_eq!(dd.intf(), Some(intf));
        assert_eq!(dd.skin_object(), &SkinObjectState::new(Some(intf)));
        assert!(dd.play_on_drop());
        assert!(dd.has_window());
        assert_eq!(dd.window(), Some(&win));
        assert_eq!(UPSTREAM_OS2_SKINS_GUARD, "OS2_SKINS");
    }

    #[test]
    fn play_on_drop_flag_can_be_toggled() {
        let mut dd = Os2DragDrop::new(Some(IntfThreadRef::new(1)), false, None);
        assert!(!dd.play_on_drop());
        assert!(!dd.has_window());

        dd.set_play_on_drop(true);
        assert!(dd.play_on_drop());
    }

    #[test]
    fn validate_checks_required_handles() {
        let missing_intf = Os2DragDrop::new(
            None,
            false,
            Some(GenericWindowHandle::new(10, "SkinWin")),
        );
        assert!(matches!(missing_intf.validate(), Err(VlcError::InvalidArg(_))));

        let missing_win = Os2DragDrop::new(Some(IntfThreadRef::new(10)), true, None);
        assert!(matches!(missing_win.validate(), Err(VlcError::InvalidArg(_))));

        let valid = Os2DragDrop::new(
            Some(IntfThreadRef::new(10)),
            true,
            Some(GenericWindowHandle::new(20, "SkinWin")),
        );
        assert_eq!(valid.validate(), Ok(()));
    }
}
