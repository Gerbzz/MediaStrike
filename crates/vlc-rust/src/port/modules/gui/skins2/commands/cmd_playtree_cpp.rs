//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_playtree.cpp`
//! (with command definitions from `modules/gui/skins2/commands/cmd_playtree.hpp`).
//!
//! Copyright (C) 2005 the VideoLAN team
//! Upstream authors: Antoine Cellerier <dionoea@videolan.org>,
//!                   Clément Stenac <zorglub@videolan.org>
//!
//! Upstream license: GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`), as published by the Free Software Foundation.

use crate::prelude::*;

/// Command type string for `CmdPlaytreeDel` (`"playtree del"`).
pub const CMD_PLAYTREE_DEL_TYPE: &str = "playtree del";

/// Command type string for `CmdPlaytreeReset` (`"playtree reset"`).
pub const CMD_PLAYTREE_RESET_TYPE: &str = "playtree reset";

/// Command type string for `CmdPlaytreeSort` (`"playtree sort"`).
pub const CMD_PLAYTREE_SORT_TYPE: &str = "playtree sort";

/// Playlist sort key (`enum vlc_playlist_sort_key` from `include/vlc_playlist.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistSortKey {
    #[default]
    Title,
    Duration,
    Artist,
    Album,
    AlbumArtist,
    Genre,
    Date,
    TrackNumber,
    DiscNumber,
    Url,
    Rating,
    FileSize,
    FileModified,
}

/// Playlist sort order (`enum vlc_playlist_sort_order` from `include/vlc_playlist.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaylistSortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Criterion passed to `vlc_playlist_Sort` (`struct vlc_playlist_sort_criterion`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PlaylistSortCriterion {
    pub key: PlaylistSortKey,
    pub order: PlaylistSortOrder,
}

impl Default for PlaylistSortCriterion {
    fn default() -> Self {
        DEFAULT_PLAYTREE_SORT_CRITERION
    }
}

/// Default sort option used by `CmdPlaytreeSort::execute`:
/// `{ .key = VLC_PLAYLIST_SORT_KEY_TITLE, .order = VLC_PLAYLIST_SORT_ORDER_ASCENDING }`.
pub const DEFAULT_PLAYTREE_SORT_CRITERION: PlaylistSortCriterion = PlaylistSortCriterion {
    key: PlaylistSortKey::Title,
    order: PlaylistSortOrder::Ascending,
};

/// Base interface for skins2 commands (`CmdGeneric` in `cmd_generic.hpp`).
pub trait CmdGeneric {
    /// Executes the command's action.
    fn execute(&mut self);

    /// Returns the command type identifier string.
    fn get_type(&self) -> &str {
        ""
    }

    /// Checks whether this command should be removed during queue reduction.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Abstraction over `VarTree` operations used by `CmdPlaytreeDel`.
pub trait VarTreeActions {
    /// Removes the currently selected items from the tree (`VarTree::delSelected`).
    fn del_selected(&mut self);
}

/// Abstraction over `Playtree` change notifications used by `CmdPlaytreeReset`.
pub trait PlaytreeVar {
    /// Notifies listeners that the playtree variable changed (`Playtree::onChange`).
    fn on_change(&mut self);
}

/// Abstraction over `vlc_playlist_t` lock/sort/unlock operations used by `CmdPlaytreeSort`.
pub trait PlaylistSortTarget {
    /// Acquires the playlist lock (`vlc_playlist_Lock`).
    fn lock(&mut self);

    /// Sorts the playlist using the given slice of sort criteria (`vlc_playlist_Sort`).
    fn sort(&mut self, criteria: &[PlaylistSortCriterion]) -> VlcResult<()>;

    /// Releases the playlist lock (`vlc_playlist_Unlock`).
    fn unlock(&mut self);
}

/// Abstraction over `VlcProc::instance(getIntf())` for `CmdPlaytreeReset`.
pub trait VlcProcProvider {
    type Playtree: PlaytreeVar;

    /// Returns the active `Playtree` variable if `VlcProc` is initialized.
    fn playtree_var_mut(&mut self) -> Option<&mut Self::Playtree>;
}

/// RAII guard ensuring `vlc_playlist_Unlock` is always invoked after `vlc_playlist_Lock`.
struct PlaylistLockGuard<'a, P: PlaylistSortTarget + ?Sized> {
    playlist: &'a mut P,
}

impl<'a, P: PlaylistSortTarget + ?Sized> PlaylistLockGuard<'a, P> {
    fn acquire(playlist: &'a mut P) -> Self {
        playlist.lock();
        Self { playlist }
    }

    fn sort(&mut self, criteria: &[PlaylistSortCriterion]) -> VlcResult<()> {
        self.playlist.sort(criteria)
    }
}

impl<P: PlaylistSortTarget + ?Sized> Drop for PlaylistLockGuard<'_, P> {
    fn drop(&mut self) {
        self.playlist.unlock();
    }
}

/// Command to delete the selected items from a `VarTree` (`CmdPlaytreeDel`).
pub struct CmdPlaytreeDel<'a, T: VarTreeActions> {
    tree: &'a mut T,
}

impl<'a, T: VarTreeActions> CmdPlaytreeDel<'a, T> {
    /// Creates a new `CmdPlaytreeDel` targeting `tree`.
    pub fn new(tree: &'a mut T) -> Self {
        Self { tree }
    }
}

impl<T: VarTreeActions> CmdGeneric for CmdPlaytreeDel<'_, T> {
    fn execute(&mut self) {
        self.tree.del_selected();
    }

    fn get_type(&self) -> &str {
        CMD_PLAYTREE_DEL_TYPE
    }
}

/// Command to sort the playlist (`CmdPlaytreeSort`).
pub struct CmdPlaytreeSort<'a, P: PlaylistSortTarget> {
    playlist: &'a mut P,
    last_result: VlcResult<()>,
}

impl<'a, P: PlaylistSortTarget> CmdPlaytreeSort<'a, P> {
    /// Creates a new `CmdPlaytreeSort` targeting `playlist`.
    pub fn new(playlist: &'a mut P) -> Self {
        Self {
            playlist,
            last_result: Ok(()),
        }
    }

    /// Returns the result of the most recent `execute` call.
    pub fn last_result(&self) -> &VlcResult<()> {
        &self.last_result
    }
}

impl<P: PlaylistSortTarget> CmdGeneric for CmdPlaytreeSort<'_, P> {
    fn execute(&mut self) {
        let option = [DEFAULT_PLAYTREE_SORT_CRITERION];
        let mut guard = PlaylistLockGuard::acquire(self.playlist);
        self.last_result = guard.sort(&option);
    }

    fn get_type(&self) -> &str {
        CMD_PLAYTREE_SORT_TYPE
    }
}

/// Command to reset the playtree (`CmdPlaytreeReset`).
pub struct CmdPlaytreeReset<'a, V: VlcProcProvider> {
    proc: &'a mut V,
}

impl<'a, V: VlcProcProvider> CmdPlaytreeReset<'a, V> {
    /// Creates a new `CmdPlaytreeReset` targeting `proc`.
    pub fn new(proc: &'a mut V) -> Self {
        Self { proc }
    }

    /// Executes the reset and returns `Err(VlcError::NoObj)` if `VlcProc` is unavailable.
    pub fn try_execute(&mut self) -> VlcResult<()> {
        let playtree = self.proc.playtree_var_mut().ok_or(VlcError::NoObj)?;
        playtree.on_change();
        Ok(())
    }
}

impl<V: VlcProcProvider> CmdGeneric for CmdPlaytreeReset<'_, V> {
    fn execute(&mut self) {
        if let Some(playtree) = self.proc.playtree_var_mut() {
            playtree.on_change();
        }
    }

    fn get_type(&self) -> &str {
        CMD_PLAYTREE_RESET_TYPE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockTree {
        items: Vec<(&'static str, bool)>,
    }

    impl VarTreeActions for MockTree {
        fn del_selected(&mut self) {
            self.items.retain(|&(_, selected)| !selected);
        }
    }

    struct MockPlaylist {
        items: Vec<String>,
        events: Vec<&'static str>,
        fail_sort: bool,
    }

    impl PlaylistSortTarget for MockPlaylist {
        fn lock(&mut self) {
            self.events.push("lock");
        }

        fn sort(&mut self, criteria: &[PlaylistSortCriterion]) -> VlcResult<()> {
            self.events.push("sort");
            if self.fail_sort {
                return Err(VlcError::Generic("sort failed".to_string()));
            }
            if let Some(first) = criteria.first() {
                if first.key == PlaylistSortKey::Title {
                    self.items.sort();
                    if first.order == PlaylistSortOrder::Descending {
                        self.items.reverse();
                    }
                }
            }
            Ok(())
        }

        fn unlock(&mut self) {
            self.events.push("unlock");
        }
    }

    #[derive(Default)]
    struct MockPlaytree {
        change_count: usize,
    }

    impl PlaytreeVar for MockPlaytree {
        fn on_change(&mut self) {
            self.change_count += 1;
        }
    }

    struct MockVlcProc {
        playtree: Option<MockPlaytree>,
    }

    impl VlcProcProvider for MockVlcProc {
        type Playtree = MockPlaytree;

        fn playtree_var_mut(&mut self) -> Option<&mut Self::Playtree> {
            self.playtree.as_mut()
        }
    }

    #[test]
    fn del_command_removes_selected_items_and_reports_type() {
        let mut tree = MockTree {
            items: vec![("Track A", false), ("Track B", true), ("Track C", true)],
        };
        let mut cmd = CmdPlaytreeDel::new(&mut tree);
        assert_eq!(cmd.get_type(), "playtree del");
        cmd.execute();
        assert_eq!(tree.items, vec![("Track A", false)]);
    }

    #[test]
    fn sort_command_locks_sorts_by_title_ascending_and_unlocks() {
        let mut playlist = MockPlaylist {
            items: vec!["Zebra".to_string(), "Alpha".to_string(), "Mango".to_string()],
            events: Vec::new(),
            fail_sort: false,
        };
        let mut cmd = CmdPlaytreeSort::new(&mut playlist);
        assert_eq!(cmd.get_type(), "playtree sort");
        cmd.execute();
        assert_eq!(cmd.last_result(), &Ok(()));
        assert_eq!(playlist.events, vec!["lock", "sort", "unlock"]);
        assert_eq!(playlist.items, vec!["Alpha", "Mango", "Zebra"]);
    }

    #[test]
    fn sort_command_unlocks_even_when_sort_errors() {
        let mut playlist = MockPlaylist {
            items: vec!["B".to_string(), "A".to_string()],
            events: Vec::new(),
            fail_sort: true,
        };
        let mut cmd = CmdPlaytreeSort::new(&mut playlist);
        cmd.execute();
        assert!(matches!(cmd.last_result(), Err(VlcError::Generic(_))));
        assert_eq!(playlist.events, vec!["lock", "sort", "unlock"]);
    }

    #[test]
    fn reset_command_notifies_playtree_and_handles_missing_proc() {
        let mut proc = MockVlcProc {
            playtree: Some(MockPlaytree::default()),
        };
        {
            let mut cmd = CmdPlaytreeReset::new(&mut proc);
            assert_eq!(cmd.get_type(), "playtree reset");
            cmd.execute();
            assert_eq!(cmd.try_execute(), Ok(()));
        }
        assert_eq!(proc.playtree.as_ref().map(|p| p.change_count), Some(2));

        let mut empty_proc = MockVlcProc { playtree: None };
        let mut cmd = CmdPlaytreeReset::new(&mut empty_proc);
        assert_eq!(cmd.try_execute(), Err(VlcError::NoObj));
    }
}
