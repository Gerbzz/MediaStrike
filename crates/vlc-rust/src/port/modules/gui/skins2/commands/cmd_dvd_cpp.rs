//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_dvd.cpp`
//! (with command prototypes from `modules/gui/skins2/commands/cmd_dvd.hpp`).
//!
//! Copyright (C) 2003 the VideoLAN team
//! Upstream author: Olivier Teulière <ipkiss@via.ecp.fr>
//!
//! License: GPL-2.0-or-later (preserving upstream VideoLAN licensing).

use std::sync::{Arc, Mutex, MutexGuard};

use crate::prelude::{VlcError, VlcResult};

/// Command type string returned by `CmdDvdNextTitle::getType()`.
pub const CMD_DVD_NEXT_TITLE_TYPE: &str = "next title";
/// Command type string returned by `CmdDvdPreviousTitle::getType()`.
pub const CMD_DVD_PREVIOUS_TITLE_TYPE: &str = "previous title";
/// Command type string returned by `CmdDvdNextChapter::getType()`.
pub const CMD_DVD_NEXT_CHAPTER_TYPE: &str = "next chapter";
/// Command type string returned by `CmdDvdPreviousChapter::getType()`.
pub const CMD_DVD_PREVIOUS_CHAPTER_TYPE: &str = "previous chapter";
/// Command type string returned by `CmdDvdRootMenu::getType()`.
pub const CMD_DVD_ROOT_MENU_TYPE: &str = "root menu";

/// Menu (VCD/DVD/BD) and viewpoint navigation actions mirroring `enum vlc_player_nav`
/// in `include/vlc_player.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VlcPlayerNav {
    /// `VLC_PLAYER_NAV_ACTIVATE` — Activate the navigation item selected.
    Activate,
    /// `VLC_PLAYER_NAV_UP` — Select a navigation item above or move viewpoint up.
    Up,
    /// `VLC_PLAYER_NAV_DOWN` — Select a navigation item below or move viewpoint down.
    Down,
    /// `VLC_PLAYER_NAV_LEFT` — Select a navigation item on the left or move viewpoint left.
    Left,
    /// `VLC_PLAYER_NAV_RIGHT` — Select a navigation item on the right or move viewpoint right.
    Right,
    /// `VLC_PLAYER_NAV_POPUP` — Activate the popup menu (for BD).
    Popup,
    /// `VLC_PLAYER_NAV_MENU` — Activate disc root menu.
    Menu,
}

/// Player DVD/title/chapter/navigation interface mirroring the `vlc_player_*` API
/// invoked by `cmd_dvd.cpp`.
pub trait PlayerDvdControl {
    /// Select the next title (`vlc_player_SelectNextTitle`).
    fn select_next_title(&mut self) -> VlcResult<()>;
    /// Select the previous title (`vlc_player_SelectPrevTitle`).
    fn select_prev_title(&mut self) -> VlcResult<()>;
    /// Select the next chapter (`vlc_player_SelectNextChapter`).
    fn select_next_chapter(&mut self) -> VlcResult<()>;
    /// Select the previous chapter (`vlc_player_SelectPrevChapter`).
    fn select_prev_chapter(&mut self) -> VlcResult<()>;
    /// Navigate disc menu / viewpoint (`vlc_player_Navigate`).
    fn navigate(&mut self, nav: VlcPlayerNav) -> VlcResult<()>;
}

/// Base trait mirroring skins2 `CmdGeneric`.
pub trait SkinCommand {
    /// Execute the command against a locked player controller.
    fn execute(&mut self, player: &mut dyn PlayerDvdControl) -> VlcResult<()>;

    /// Return the skins2 command type identifier (`CmdGeneric::getType`).
    fn get_type(&self) -> &'static str;

    /// Queue-reduction hook mirroring `CmdGeneric::checkRemove`.
    fn check_remove(&self, _other: &dyn SkinCommand) -> bool {
        true
    }
}

/// Pure-Rust representation of `vlc_player_t` title/chapter/navigation state for DVD commands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DvdPlayerState {
    title_count: usize,
    current_title: usize,
    chapter_count: usize,
    current_chapter: usize,
    in_root_menu: bool,
    nav_history: Vec<VlcPlayerNav>,
}

impl Default for DvdPlayerState {
    fn default() -> Self {
        Self::new(0, 0)
    }
}

impl DvdPlayerState {
    /// Create a new DVD player state with the given title and chapter counts.
    pub fn new(title_count: usize, chapter_count: usize) -> Self {
        Self {
            title_count,
            current_title: 0,
            chapter_count,
            current_chapter: 0,
            in_root_menu: false,
            nav_history: Vec::new(),
        }
    }

    /// Total number of titles available on the media.
    pub const fn title_count(&self) -> usize {
        self.title_count
    }

    /// Currently selected 0-based title index.
    pub const fn current_title(&self) -> usize {
        self.current_title
    }

    /// Total number of chapters in the current title.
    pub const fn chapter_count(&self) -> usize {
        self.chapter_count
    }

    /// Currently selected 0-based chapter index.
    pub const fn current_chapter(&self) -> usize {
        self.current_chapter
    }

    /// Whether the disc root menu was most recently activated via `VlcPlayerNav::Menu`.
    pub const fn is_in_root_menu(&self) -> bool {
        self.in_root_menu
    }

    /// Recorded sequence of `VlcPlayerNav` commands dispatched to this player.
    pub fn nav_history(&self) -> &[VlcPlayerNav] {
        &self.nav_history
    }
}

impl PlayerDvdControl for DvdPlayerState {
    fn select_next_title(&mut self) -> VlcResult<()> {
        if self.title_count == 0 {
            return Err(VlcError::NotFound("no titles available".into()));
        }
        if self.current_title + 1 < self.title_count {
            self.current_title += 1;
            self.current_chapter = 0;
        }
        Ok(())
    }

    fn select_prev_title(&mut self) -> VlcResult<()> {
        if self.title_count == 0 {
            return Err(VlcError::NotFound("no titles available".into()));
        }
        if self.current_title > 0 {
            self.current_title -= 1;
            self.current_chapter = 0;
        }
        Ok(())
    }

    fn select_next_chapter(&mut self) -> VlcResult<()> {
        if self.chapter_count == 0 {
            return Err(VlcError::NotFound("no chapters available".into()));
        }
        if self.current_chapter + 1 < self.chapter_count {
            self.current_chapter += 1;
        }
        Ok(())
    }

    fn select_prev_chapter(&mut self) -> VlcResult<()> {
        if self.chapter_count == 0 {
            return Err(VlcError::NotFound("no chapters available".into()));
        }
        if self.current_chapter > 0 {
            self.current_chapter -= 1;
        }
        Ok(())
    }

    fn navigate(&mut self, nav: VlcPlayerNav) -> VlcResult<()> {
        self.in_root_menu = nav == VlcPlayerNav::Menu;
        self.nav_history.push(nav);
        Ok(())
    }
}

/// Playlist wrapper mirroring `vlc_playlist_Lock`, `vlc_playlist_GetPlayer`, and
/// `vlc_playlist_Unlock` around a `vlc_player_t` instance.
#[derive(Debug, Clone)]
pub struct VlcPlaylist<P = DvdPlayerState> {
    player: Arc<Mutex<P>>,
}

impl<P> VlcPlaylist<P> {
    /// Construct a playlist owning a synchronized player instance.
    pub fn new(player: P) -> Self {
        Self {
            player: Arc::new(Mutex::new(player)),
        }
    }

    /// Acquire the playlist lock (`vlc_playlist_Lock` + `vlc_playlist_GetPlayer`).
    /// Dropping the returned guard mirrors `vlc_playlist_Unlock`.
    pub fn lock_player(&self) -> VlcResult<MutexGuard<'_, P>> {
        self.player
            .lock()
            .map_err(|_| VlcError::Generic("vlc_playlist mutex poisoned".into()))
    }

    /// Execute an operation while holding the playlist lock, matching the
    /// `vlc_playlist_Lock` -> `vlc_playlist_GetPlayer` -> `vlc_playlist_Unlock` pattern.
    pub fn with_player_locked<F, R>(&self, op: F) -> VlcResult<R>
    where
        F: FnOnce(&mut P) -> VlcResult<R>,
    {
        let mut guard = self.lock_player()?;
        op(&mut *guard)
    }
}

impl<P: Default> Default for VlcPlaylist<P> {
    fn default() -> Self {
        Self::new(P::default())
    }
}

/// Mirrors `vlc_player_SelectNextTitle(player)`.
pub fn vlc_player_select_next_title(player: &mut dyn PlayerDvdControl) -> VlcResult<()> {
    player.select_next_title()
}

/// Mirrors `vlc_player_SelectPrevTitle(player)`.
pub fn vlc_player_select_prev_title(player: &mut dyn PlayerDvdControl) -> VlcResult<()> {
    player.select_prev_title()
}

/// Mirrors `vlc_player_SelectNextChapter(player)`.
pub fn vlc_player_select_next_chapter(player: &mut dyn PlayerDvdControl) -> VlcResult<()> {
    player.select_next_chapter()
}

/// Mirrors `vlc_player_SelectPrevChapter(player)`.
pub fn vlc_player_select_prev_chapter(player: &mut dyn PlayerDvdControl) -> VlcResult<()> {
    player.select_prev_chapter()
}

/// Mirrors `vlc_player_Navigate(player, nav)`.
pub fn vlc_player_navigate(player: &mut dyn PlayerDvdControl, nav: VlcPlayerNav) -> VlcResult<()> {
    player.navigate(nav)
}

fn vlc_player_navigate_menu(player: &mut dyn PlayerDvdControl) -> VlcResult<()> {
    vlc_player_navigate(player, VlcPlayerNav::Menu)
}

fn execute_on_locked_playlist<P, F>(playlist: &VlcPlaylist<P>, op: F) -> VlcResult<()>
where
    P: PlayerDvdControl,
    F: FnOnce(&mut dyn PlayerDvdControl) -> VlcResult<()>,
{
    playlist.with_player_locked(|player| op(player))
}

macro_rules! define_dvd_command {
    ($(#[$meta:meta])* $name:ident, $cmd_type:expr, $player_fn:expr) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
        pub struct $name {
            intf_id: usize,
        }

        impl $name {
            /// Construct a new command without an explicit interface handle.
            pub const fn new() -> Self {
                Self { intf_id: 0 }
            }

            /// Construct a new command bound to a skins2 `intf_thread_t` identifier.
            pub const fn with_intf(intf_id: usize) -> Self {
                Self { intf_id }
            }

            /// Return the associated interface identifier.
            pub const fn intf_id(&self) -> usize {
                self.intf_id
            }

            /// Return the skins2 command type string (`getType()`).
            pub const fn get_type(&self) -> &'static str {
                $cmd_type
            }

            /// Execute the command against a locked player instance.
            pub fn execute(&self, player: &mut dyn PlayerDvdControl) -> VlcResult<()> {
                ($player_fn)(player)
            }

            /// Lock the playlist, obtain its player, execute the command, and unlock.
            pub fn execute_on_playlist<P: PlayerDvdControl>(
                &self,
                playlist: &VlcPlaylist<P>,
            ) -> VlcResult<()> {
                execute_on_locked_playlist(playlist, $player_fn)
            }
        }

        impl SkinCommand for $name {
            fn execute(&mut self, player: &mut dyn PlayerDvdControl) -> VlcResult<()> {
                $name::execute(self, player)
            }

            fn get_type(&self) -> &'static str {
                $name::get_type(self)
            }
        }
    };
}

define_dvd_command!(
    /// Command to select the next DVD title (`CmdDvdNextTitle`, type `"next title"`).
    CmdDvdNextTitle,
    CMD_DVD_NEXT_TITLE_TYPE,
    vlc_player_select_next_title
);

define_dvd_command!(
    /// Command to select the previous DVD title (`CmdDvdPreviousTitle`, type `"previous title"`).
    CmdDvdPreviousTitle,
    CMD_DVD_PREVIOUS_TITLE_TYPE,
    vlc_player_select_prev_title
);

define_dvd_command!(
    /// Command to select the next DVD chapter (`CmdDvdNextChapter`, type `"next chapter"`).
    CmdDvdNextChapter,
    CMD_DVD_NEXT_CHAPTER_TYPE,
    vlc_player_select_next_chapter
);

define_dvd_command!(
    /// Command to select the previous DVD chapter (`CmdDvdPreviousChapter`, type `"previous chapter"`).
    CmdDvdPreviousChapter,
    CMD_DVD_PREVIOUS_CHAPTER_TYPE,
    vlc_player_select_prev_chapter
);

define_dvd_command!(
    /// Command to open the DVD root menu (`CmdDvdRootMenu`, type `"root menu"`).
    CmdDvdRootMenu,
    CMD_DVD_ROOT_MENU_TYPE,
    vlc_player_navigate_menu
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_types_and_intf_ids_match_upstream() {
        assert_eq!(CmdDvdNextTitle::new().get_type(), "next title");
        assert_eq!(CmdDvdPreviousTitle::new().get_type(), "previous title");
        assert_eq!(CmdDvdNextChapter::new().get_type(), "next chapter");
        assert_eq!(CmdDvdPreviousChapter::new().get_type(), "previous chapter");
        assert_eq!(CmdDvdRootMenu::new().get_type(), "root menu");

        let bound = CmdDvdRootMenu::with_intf(7);
        assert_eq!(bound.intf_id(), 7);
        assert_eq!(CmdDvdNextTitle::default().intf_id(), 0);
    }

    #[test]
    fn title_and_chapter_commands_update_player_state_and_clamp() {
        let mut player = DvdPlayerState::new(3, 4);

        CmdDvdNextChapter::new().execute(&mut player).unwrap();
        CmdDvdNextChapter::new().execute(&mut player).unwrap();
        assert_eq!(player.current_chapter(), 2);

        CmdDvdPreviousChapter::new().execute(&mut player).unwrap();
        assert_eq!(player.current_chapter(), 1);

        // Moving to next title resets chapter to 0.
        CmdDvdNextTitle::new().execute(&mut player).unwrap();
        assert_eq!(player.current_title(), 1);
        assert_eq!(player.current_chapter(), 0);

        // Advancing past bounds clamps safely at last title.
        CmdDvdNextTitle::new().execute(&mut player).unwrap();
        CmdDvdNextTitle::new().execute(&mut player).unwrap();
        assert_eq!(player.current_title(), 2);

        CmdDvdPreviousTitle::new().execute(&mut player).unwrap();
        assert_eq!(player.current_title(), 1);
        CmdDvdPreviousTitle::new().execute(&mut player).unwrap();
        CmdDvdPreviousTitle::new().execute(&mut player).unwrap();
        assert_eq!(player.current_title(), 0);
    }

    #[test]
    fn root_menu_and_playlist_locking_dispatch_correctly() {
        let playlist = VlcPlaylist::new(DvdPlayerState::new(2, 5));

        CmdDvdNextTitle::new().execute_on_playlist(&playlist).unwrap();
        CmdDvdNextChapter::new().execute_on_playlist(&playlist).unwrap();
        CmdDvdRootMenu::new().execute_on_playlist(&playlist).unwrap();

        let guard = playlist.lock_player().unwrap();
        assert_eq!(guard.current_title(), 1);
        assert_eq!(guard.current_chapter(), 1);
        assert!(guard.is_in_root_menu());
        assert_eq!(guard.nav_history(), &[VlcPlayerNav::Menu]);
    }

    #[test]
    fn empty_media_and_trait_object_dispatch() {
        let mut empty = DvdPlayerState::default();
        assert!(matches!(
            CmdDvdNextTitle::new().execute(&mut empty),
            Err(VlcError::NotFound(_))
        ));
        assert!(matches!(
            CmdDvdPreviousChapter::new().execute(&mut empty),
            Err(VlcError::NotFound(_))
        ));

        let mut player = DvdPlayerState::new(2, 2);
        let mut cmd = CmdDvdRootMenu::new();
        let other = CmdDvdNextTitle::new();
        let cmd_dyn: &mut dyn SkinCommand = &mut cmd;
        assert_eq!(cmd_dyn.get_type(), CMD_DVD_ROOT_MENU_TYPE);
        assert!(cmd_dyn.check_remove(&other));
        cmd_dyn.execute(&mut player).unwrap();
        assert!(player.is_in_root_menu());
    }
}
