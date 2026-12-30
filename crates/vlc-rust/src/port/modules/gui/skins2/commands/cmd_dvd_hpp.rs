//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_dvd.hpp`.
//!
//! Upstream source: `modules/gui/skins2/commands/cmd_dvd.hpp`
//! Copyright (C) 2003 the VideoLAN team
//! Authors: Olivier Teulière <ipkiss@via.ecp.fr>
//! Upstream license: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//! ported under project provenance (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Upstream header guard mirror (`#ifndef CMD_DVD_HPP`).
pub const CMD_DVD_HPP: bool = true;

/// Command type string returned by `CmdDvdNextTitle::get_type()`.
pub const CMD_DVD_NEXT_TITLE_TYPE: &str = "next title";

/// Command type string returned by `CmdDvdPreviousTitle::get_type()`.
pub const CMD_DVD_PREVIOUS_TITLE_TYPE: &str = "previous title";

/// Command type string returned by `CmdDvdNextChapter::get_type()`.
pub const CMD_DVD_NEXT_CHAPTER_TYPE: &str = "next chapter";

/// Command type string returned by `CmdDvdPreviousChapter::get_type()`.
pub const CMD_DVD_PREVIOUS_CHAPTER_TYPE: &str = "previous chapter";

/// Command type string returned by `CmdDvdRootMenu::get_type()`.
pub const CMD_DVD_ROOT_MENU_TYPE: &str = "root menu";

/// DVD/menu navigation action (`enum vlc_player_nav` in `vlc_player.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcPlayerNav {
    /// Activate the currently highlighted menu item (`VLC_PLAYER_NAV_ACTIVATE`).
    Activate,
    /// Move menu selection up (`VLC_PLAYER_NAV_UP`).
    Up,
    /// Move menu selection down (`VLC_PLAYER_NAV_DOWN`).
    Down,
    /// Move menu selection left (`VLC_PLAYER_NAV_LEFT`).
    Left,
    /// Move menu selection right (`VLC_PLAYER_NAV_RIGHT`).
    Right,
    /// Jump to the DVD root menu (`VLC_PLAYER_NAV_MENU`).
    Menu,
}

/// Lightweight pure-Rust representation of `intf_thread_t` / attached player
/// DVD navigation state used by skins2 DVD commands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IntfThread {
    /// Total number of available titles on the active media.
    pub title_count: usize,
    /// Zero-based index of the currently selected title.
    pub current_title: usize,
    /// Total number of available chapters in the active title.
    pub chapter_count: usize,
    /// Zero-based index of the currently selected chapter.
    pub current_chapter: usize,
    /// Whether playback is currently positioned in the DVD root menu.
    pub in_root_menu: bool,
    /// Number of times root menu navigation has been invoked.
    pub menu_activations: usize,
    /// Most recent `vlc_player_Navigate` action dispatched.
    pub last_nav: Option<VlcPlayerNav>,
}

impl IntfThread {
    /// Creates a new interface thread state with no titles or chapters loaded.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an interface thread state pre-populated with title and chapter counts.
    pub fn with_dvd_layout(title_count: usize, chapter_count: usize) -> Self {
        Self {
            title_count,
            current_title: 0,
            chapter_count,
            current_chapter: 0,
            in_root_menu: false,
            menu_activations: 0,
            last_nav: None,
        }
    }

    /// Advances to the next title (`vlc_player_SelectNextTitle`).
    ///
    /// Resets the current chapter index to `0` and leaves the root menu on change.
    pub fn select_next_title(&mut self) -> bool {
        if self.current_title.saturating_add(1) < self.title_count {
            self.current_title += 1;
            self.current_chapter = 0;
            self.in_root_menu = false;
            true
        } else {
            false
        }
    }

    /// Returns to the previous title (`vlc_player_SelectPrevTitle`).
    ///
    /// Resets the current chapter index to `0` and leaves the root menu on change.
    pub fn select_prev_title(&mut self) -> bool {
        if self.title_count > 0 && self.current_title > 0 {
            self.current_title -= 1;
            self.current_chapter = 0;
            self.in_root_menu = false;
            true
        } else {
            false
        }
    }

    /// Advances to the next chapter (`vlc_player_SelectNextChapter`).
    pub fn select_next_chapter(&mut self) -> bool {
        if self.current_chapter.saturating_add(1) < self.chapter_count {
            self.current_chapter += 1;
            self.in_root_menu = false;
            true
        } else {
            false
        }
    }

    /// Returns to the previous chapter (`vlc_player_SelectPrevChapter`).
    pub fn select_prev_chapter(&mut self) -> bool {
        if self.chapter_count > 0 && self.current_chapter > 0 {
            self.current_chapter -= 1;
            self.in_root_menu = false;
            true
        } else {
            false
        }
    }

    /// Dispatches a player navigation command (`vlc_player_Navigate`).
    pub fn navigate(&mut self, nav: VlcPlayerNav) {
        self.last_nav = Some(nav);
        if nav == VlcPlayerNav::Menu {
            self.in_root_menu = true;
            self.menu_activations = self.menu_activations.saturating_add(1);
        }
    }
}

/// Shared handle to an `IntfThread` (`intf_thread_t *`).
pub type IntfThreadHandle = Arc<Mutex<IntfThread>>;

/// Base interface for skins2 commands (`CmdGeneric` in `cmd_generic.hpp`).
pub trait CmdGeneric {
    /// Performs the command action (`virtual void execute() = 0`).
    fn execute(&mut self);

    /// Returns the command type identifier (`virtual std::string getType() const`).
    fn get_type(&self) -> String {
        String::new()
    }

    /// Checks whether this command should be removed during queue reduction
    /// (`virtual bool checkRemove(CmdGeneric *) const`).
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Executes a closure against an optional `IntfThreadHandle`, returning
/// `VlcError::NoObj` when no interface is attached.
fn with_locked_intf<F>(intf: Option<&IntfThreadHandle>, action: F) -> VlcResult<()>
where
    F: FnOnce(&mut IntfThread),
{
    let handle = intf.ok_or(VlcError::NoObj)?;
    let mut guard = handle
        .lock()
        .map_err(|_| VlcError::Generic("intf_thread_t mutex poisoned".to_owned()))?;
    action(&mut guard);
    Ok(())
}

/// Mirrors `DEFINE_COMMAND(name, type)` from `cmd_generic.hpp` for DVD input commands.
macro_rules! define_dvd_command {
    (
        $(#[$meta:meta])*
        $struct_name:ident,
        $type_const:ident,
        |$state:ident| $action:expr
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone)]
        pub struct $struct_name {
            /// Interface thread target (`intf_thread_t *pIntf`).
            intf: Option<IntfThreadHandle>,
        }

        impl $struct_name {
            /// Constructs a new command bound to `pIntf` (`Cmd*(intf_thread_t *pIntf)`).
            pub fn new(intf: Option<IntfThreadHandle>) -> Self {
                Self { intf }
            }

            /// Returns the bound interface thread handle, if any.
            pub fn intf(&self) -> Option<&IntfThreadHandle> {
                self.intf.as_ref()
            }

            /// Returns the static command type identifier.
            pub const fn command_type() -> &'static str {
                $type_const
            }

            /// Executes the command and returns `VlcResult<()>` indicating whether
            /// an attached interface thread handled the DVD operation.
            pub fn try_execute(&mut self) -> VlcResult<()> {
                with_locked_intf(self.intf.as_ref(), |$state| {
                    $action;
                })
            }
        }

        impl CmdGeneric for $struct_name {
            fn execute(&mut self) {
                let _ = self.try_execute();
            }

            fn get_type(&self) -> String {
                $type_const.to_owned()
            }
        }
    };
}

define_dvd_command!(
    /// Command to select the next DVD title (`DEFINE_COMMAND( DvdNextTitle, "next title" )`).
    CmdDvdNextTitle,
    CMD_DVD_NEXT_TITLE_TYPE,
    |intf| intf.select_next_title()
);

define_dvd_command!(
    /// Command to select the previous DVD title (`DEFINE_COMMAND( DvdPreviousTitle, "previous title" )`).
    CmdDvdPreviousTitle,
    CMD_DVD_PREVIOUS_TITLE_TYPE,
    |intf| intf.select_prev_title()
);

define_dvd_command!(
    /// Command to select the next DVD chapter (`DEFINE_COMMAND( DvdNextChapter, "next chapter" )`).
    CmdDvdNextChapter,
    CMD_DVD_NEXT_CHAPTER_TYPE,
    |intf| intf.select_next_chapter()
);

define_dvd_command!(
    /// Command to select the previous DVD chapter (`DEFINE_COMMAND( DvdPreviousChapter, "previous chapter" )`).
    CmdDvdPreviousChapter,
    CMD_DVD_PREVIOUS_CHAPTER_TYPE,
    |intf| intf.select_prev_chapter()
);

define_dvd_command!(
    /// Command to open the DVD root menu (`DEFINE_COMMAND( DvdRootMenu, "root menu" )`).
    CmdDvdRootMenu,
    CMD_DVD_ROOT_MENU_TYPE,
    |intf| intf.navigate(VlcPlayerNav::Menu)
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_types_and_header_guard_match_upstream() {
        assert!(CMD_DVD_HPP);
        assert_eq!(CmdDvdNextTitle::command_type(), "next title");
        assert_eq!(CmdDvdPreviousTitle::command_type(), "previous title");
        assert_eq!(CmdDvdNextChapter::command_type(), "next chapter");
        assert_eq!(CmdDvdPreviousChapter::command_type(), "previous chapter");
        assert_eq!(CmdDvdRootMenu::command_type(), "root menu");

        let next_title = CmdDvdNextTitle::new(None);
        let prev_title = CmdDvdPreviousTitle::new(None);
        let next_chapter = CmdDvdNextChapter::new(None);
        let prev_chapter = CmdDvdPreviousChapter::new(None);
        let root_menu = CmdDvdRootMenu::new(None);

        assert_eq!(next_title.get_type(), "next title");
        assert_eq!(prev_title.get_type(), "previous title");
        assert_eq!(next_chapter.get_type(), "next chapter");
        assert_eq!(prev_chapter.get_type(), "previous chapter");
        assert_eq!(root_menu.get_type(), "root menu");
        assert!(next_title.intf().is_none());
        assert!(next_title.check_remove(&prev_title));
    }

    #[test]
    fn title_and_chapter_commands_respect_bounds() {
        let intf = Arc::new(Mutex::new(IntfThread::with_dvd_layout(3, 4)));
        let mut next_title = CmdDvdNextTitle::new(Some(Arc::clone(&intf)));
        let mut prev_title = CmdDvdPreviousTitle::new(Some(Arc::clone(&intf)));
        let mut next_chapter = CmdDvdNextChapter::new(Some(Arc::clone(&intf)));
        let mut prev_chapter = CmdDvdPreviousChapter::new(Some(Arc::clone(&intf)));

        assert!(next_chapter.try_execute().is_ok());
        assert!(next_chapter.try_execute().is_ok());
        assert_eq!(intf.lock().unwrap().current_chapter, 2);

        // Moving to the next title resets chapter index to 0.
        assert!(next_title.try_execute().is_ok());
        {
            let guard = intf.lock().unwrap();
            assert_eq!(guard.current_title, 1);
            assert_eq!(guard.current_chapter, 0);
        }

        // Clamped at lower bounds.
        assert!(prev_chapter.try_execute().is_ok());
        assert_eq!(intf.lock().unwrap().current_chapter, 0);
        assert!(prev_title.try_execute().is_ok());
        assert!(prev_title.try_execute().is_ok());
        assert_eq!(intf.lock().unwrap().current_title, 0);

        // Clamped at upper bounds.
        for _ in 0..5 {
            CmdGeneric::execute(&mut next_title);
            CmdGeneric::execute(&mut next_chapter);
        }
        let guard = intf.lock().unwrap();
        assert_eq!(guard.current_title, 2);
        assert_eq!(guard.current_chapter, 3);
    }

    #[test]
    fn root_menu_command_navigates_to_menu_and_clears_on_title_change() {
        let intf = Arc::new(Mutex::new(IntfThread::with_dvd_layout(2, 2)));
        let mut root_menu = CmdDvdRootMenu::new(Some(Arc::clone(&intf)));
        let mut next_title = CmdDvdNextTitle::new(Some(Arc::clone(&intf)));

        assert!(root_menu.try_execute().is_ok());
        {
            let guard = intf.lock().unwrap();
            assert!(guard.in_root_menu);
            assert_eq!(guard.menu_activations, 1);
            assert_eq!(guard.last_nav, Some(VlcPlayerNav::Menu));
        }

        CmdGeneric::execute(&mut next_title);
        assert!(!intf.lock().unwrap().in_root_menu);
    }

    #[test]
    fn try_execute_without_intf_returns_no_obj() {
        assert_eq!(CmdDvdNextTitle::new(None).try_execute(), Err(VlcError::NoObj));
        assert_eq!(
            CmdDvdPreviousTitle::new(None).try_execute(),
            Err(VlcError::NoObj)
        );
        assert_eq!(
            CmdDvdNextChapter::new(None).try_execute(),
            Err(VlcError::NoObj)
        );
        assert_eq!(
            CmdDvdPreviousChapter::new(None).try_execute(),
            Err(VlcError::NoObj)
        );
        assert_eq!(CmdDvdRootMenu::new(None).try_execute(), Err(VlcError::NoObj));
    }
}
