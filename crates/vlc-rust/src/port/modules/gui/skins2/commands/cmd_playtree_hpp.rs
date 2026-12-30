//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/commands/cmd_playtree.hpp`.
//!
//! Upstream source: `modules/gui/skins2/commands/cmd_playtree.hpp` (~53 LOC),
//! along with command-base contracts from `cmd_generic.hpp` and execution
//! behavior from `cmd_playtree.cpp`.
//!
//! Copyright (C) 2005 the VideoLAN team
//! Authors: Antoine Cellerier <dionoea@videolan.org>
//!          Clément Stenac <zorglub@videolan.org>
//!
//! Upstream license: GPL-2.0-or-later (compatible with VLC skins2 module
//! provenance; MediaStrike pure-Rust port).

use std::cmp::Ordering;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Command type string for [`CmdPlaytreeDel`].
pub const CMD_PLAYTREE_DEL_TYPE: &str = "playtree del";

/// Command type string for [`CmdPlaytreeReset`].
pub const CMD_PLAYTREE_RESET_TYPE: &str = "playtree reset";

/// Command type string for [`CmdPlaytreeSort`].
pub const CMD_PLAYTREE_SORT_TYPE: &str = "playtree sort";

/// Base trait for skins2 commands (mirrors `CmdGeneric` in `cmd_generic.hpp`).
pub trait CmdGeneric {
    /// Execute the command.
    fn execute(&mut self);

    /// Return the string identifier of the command type.
    fn get_type(&self) -> &str {
        ""
    }

    /// Check during queue reduction whether this command should be removed
    /// when another command is present.
    fn check_remove(&self, _other: &dyn CmdGeneric) -> bool {
        true
    }
}

/// Typed enumeration of playtree command variants declared in `cmd_playtree.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PlaytreeCommandKind {
    Del,
    Reset,
    Sort,
}

impl PlaytreeCommandKind {
    /// Return the upstream skins2 command type string.
    pub const fn as_type_str(self) -> &'static str {
        match self {
            Self::Del => CMD_PLAYTREE_DEL_TYPE,
            Self::Reset => CMD_PLAYTREE_RESET_TYPE,
            Self::Sort => CMD_PLAYTREE_SORT_TYPE,
        }
    }
}

impl TryFrom<&str> for PlaytreeCommandKind {
    type Error = VlcError;

    fn try_from(value: &str) -> VlcResult<Self> {
        match value {
            CMD_PLAYTREE_DEL_TYPE => Ok(Self::Del),
            CMD_PLAYTREE_RESET_TYPE => Ok(Self::Reset),
            CMD_PLAYTREE_SORT_TYPE => Ok(Self::Sort),
            other => Err(VlcError::InvalidArg(format!(
                "unknown playtree command type: {other}"
            ))),
        }
    }
}

/// Sort key matching `vlc_playlist_sort_key` used by `CmdPlaytreeSort`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaytreeSortKey {
    #[default]
    Title,
    Artist,
    Album,
    TrackNumber,
    Duration,
    Url,
}

/// Sort order matching `vlc_playlist_sort_order` used by `CmdPlaytreeSort`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PlaytreeSortOrder {
    #[default]
    Ascending,
    Descending,
}

/// Sort criterion (`vlc_playlist_sort_criterion`) applied by [`CmdPlaytreeSort`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PlaytreeSortCriterion {
    pub key: PlaytreeSortKey,
    pub order: PlaytreeSortOrder,
}

impl PlaytreeSortCriterion {
    pub const fn new(key: PlaytreeSortKey, order: PlaytreeSortOrder) -> Self {
        Self { key, order }
    }
}

/// Node in a skins2 `VarTree` representing a playtree entry or folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarTree {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub url: String,
    pub track_number: u32,
    pub duration: VlcTick,
    pub selected: bool,
    pub playing: bool,
    pub expanded: bool,
    pub readonly: bool,
    pub flat: bool,
    pub revision: u64,
    pub children: Vec<VarTree>,
}

impl Default for VarTree {
    fn default() -> Self {
        Self {
            title: String::new(),
            artist: String::new(),
            album: String::new(),
            url: String::new(),
            track_number: 0,
            duration: VLC_TICK_INVALID,
            selected: false,
            playing: false,
            expanded: false,
            readonly: false,
            flat: false,
            revision: 0,
            children: Vec::new(),
        }
    }
}

impl VarTree {
    /// Create a root `VarTree` container.
    pub fn new_root() -> Self {
        Self {
            expanded: true,
            ..Self::default()
        }
    }

    /// Create a child item node.
    pub fn new_item(
        title: impl Into<String>,
        selected: bool,
        playing: bool,
        expanded: bool,
        readonly: bool,
    ) -> Self {
        Self {
            title: title.into(),
            selected,
            playing,
            expanded,
            readonly,
            ..Self::default()
        }
    }

    /// Return the number of direct children (`VarTree::size()`).
    pub fn size(&self) -> usize {
        self.children.len()
    }

    /// Add a child node at the end or at `pos` (when `Some(idx)` within bounds).
    pub fn add(&mut self, child: VarTree, pos: Option<usize>) -> usize {
        let insert_at = match pos {
            Some(idx) if idx <= self.children.len() => idx,
            _ => self.children.len(),
        };
        self.children.insert(insert_at, child);
        self.on_change();
        insert_at
    }

    /// Remove all selected, non-readonly items recursively (`VarTree::delSelected()`).
    ///
    /// Returns the total number of removed nodes.
    pub fn del_selected(&mut self) -> usize {
        let removed = self.del_selected_inner();
        if removed > 0 {
            self.on_change();
        }
        removed
    }

    fn del_selected_inner(&mut self) -> usize {
        let mut removed = 0usize;
        let mut kept = Vec::with_capacity(self.children.len());

        for mut child in self.children.drain(..) {
            if child.selected && !child.readonly {
                removed += 1 + child.count_descendants();
            } else {
                removed += child.del_selected_inner();
                kept.push(child);
            }
        }

        self.children = kept;
        removed
    }

    fn count_descendants(&self) -> usize {
        self.children
            .iter()
            .map(|c| 1 + c.count_descendants())
            .sum()
    }

    /// Remove all children (`VarTree::clear()`).
    pub fn clear(&mut self) {
        if !self.children.is_empty() {
            self.children.clear();
            self.on_change();
        }
    }

    /// Sort children recursively using `criterion` and bump `revision`.
    pub fn sort(&mut self, criterion: PlaytreeSortCriterion) {
        self.sort_inner(criterion);
        self.on_change();
    }

    fn sort_inner(&mut self, criterion: PlaytreeSortCriterion) {
        for child in &mut self.children {
            if !child.children.is_empty() {
                child.sort_inner(criterion);
            }
        }

        self.children.sort_by(|a, b| {
            let ord = match criterion.key {
                PlaytreeSortKey::Title => cmp_ignore_ascii_case(&a.title, &b.title),
                PlaytreeSortKey::Artist => cmp_ignore_ascii_case(&a.artist, &b.artist),
                PlaytreeSortKey::Album => cmp_ignore_ascii_case(&a.album, &b.album),
                PlaytreeSortKey::TrackNumber => a.track_number.cmp(&b.track_number),
                PlaytreeSortKey::Duration => a.duration.cmp(&b.duration),
                PlaytreeSortKey::Url => cmp_ignore_ascii_case(&a.url, &b.url),
            };

            match criterion.order {
                PlaytreeSortOrder::Ascending => ord,
                PlaytreeSortOrder::Descending => ord.reverse(),
            }
        });
    }

    /// Signal an observable change on the tree variable (`onChange()`).
    pub fn on_change(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }
}

fn cmp_ignore_ascii_case(a: &str, b: &str) -> Ordering {
    a.to_ascii_lowercase()
        .cmp(&b.to_ascii_lowercase())
        .then_with(|| a.cmp(b))
}

/// Shared reference handle to a [`VarTree`] (safe replacement for C++ `VarTree &`).
pub type SharedVarTree = Arc<Mutex<VarTree>>;

/// Create a new [`SharedVarTree`] root handle.
pub fn new_shared_var_tree() -> SharedVarTree {
    Arc::new(Mutex::new(VarTree::new_root()))
}

/// Interface context handle mirroring `intf_thread_t *pIntf` + `VlcProc::getPlaytreeVar()`.
#[derive(Debug, Clone)]
pub struct SkinIntfContext {
    playtree: SharedVarTree,
    last_sort: Arc<Mutex<Option<PlaytreeSortCriterion>>>,
}

impl Default for SkinIntfContext {
    fn default() -> Self {
        Self::new(new_shared_var_tree())
    }
}

impl SkinIntfContext {
    /// Construct a skins2 interface context bound to a playtree variable.
    pub fn new(playtree: SharedVarTree) -> Self {
        Self {
            playtree,
            last_sort: Arc::new(Mutex::new(None)),
        }
    }

    /// Access the underlying playtree `VarTree` handle.
    pub fn playtree_var(&self) -> &SharedVarTree {
        &self.playtree
    }

    /// Return the last sort criterion applied via [`CmdPlaytreeSort`], if any.
    pub fn last_sort_criterion(&self) -> VlcResult<Option<PlaytreeSortCriterion>> {
        let guard = self
            .last_sort
            .lock()
            .map_err(|_| VlcError::Generic("playtree sort state lock poisoned".to_string()))?;
        Ok(*guard)
    }

    /// Notify observers of a playtree reset (`VlcProc::getPlaytreeVar().onChange()`).
    pub fn reset_playtree(&self) -> VlcResult<u64> {
        let mut tree = self
            .playtree
            .lock()
            .map_err(|_| VlcError::Generic("playtree lock poisoned".to_string()))?;
        tree.on_change();
        Ok(tree.revision)
    }

    /// Sort the playtree under lock (`vlc_playlist_Lock` / `vlc_playlist_Sort` / `vlc_playlist_Unlock`).
    pub fn sort_playtree(&self, criterion: PlaytreeSortCriterion) -> VlcResult<u64> {
        let revision = {
            let mut tree = self
                .playtree
                .lock()
                .map_err(|_| VlcError::Generic("playtree lock poisoned".to_string()))?;
            tree.sort(criterion);
            tree.revision
        };
        let mut last = self
            .last_sort
            .lock()
            .map_err(|_| VlcError::Generic("playtree sort state lock poisoned".to_string()))?;
        *last = Some(criterion);
        Ok(revision)
    }
}

/// Command to delete the selected items from a tree (`CmdPlaytreeDel`).
#[derive(Debug, Clone)]
pub struct CmdPlaytreeDel {
    intf: SkinIntfContext,
    tree: SharedVarTree,
    last_deleted_count: usize,
}

impl CmdPlaytreeDel {
    /// Construct a `CmdPlaytreeDel` bound to `intf` and `tree`.
    pub fn new(intf: SkinIntfContext, tree: SharedVarTree) -> Self {
        Self {
            intf,
            tree,
            last_deleted_count: 0,
        }
    }

    /// Return the interface context associated with this command.
    pub fn intf(&self) -> &SkinIntfContext {
        &self.intf
    }

    /// Return the target `VarTree` handle.
    pub fn tree(&self) -> &SharedVarTree {
        &self.tree
    }

    /// Return the number of nodes deleted during the most recent execution.
    pub fn last_deleted_count(&self) -> usize {
        self.last_deleted_count
    }

    /// Execute `del_selected()` on the target `VarTree`, returning the number of removed nodes.
    pub fn try_execute(&mut self) -> VlcResult<usize> {
        let mut tree = self
            .tree
            .lock()
            .map_err(|_| VlcError::Generic("var_tree lock poisoned".to_string()))?;
        let removed = tree.del_selected();
        self.last_deleted_count = removed;
        Ok(removed)
    }
}

impl CmdGeneric for CmdPlaytreeDel {
    fn execute(&mut self) {
        let _ = self.try_execute();
    }

    fn get_type(&self) -> &str {
        CMD_PLAYTREE_DEL_TYPE
    }
}

/// Command to reset the playtree (`CmdPlaytreeReset` via `DEFINE_COMMAND( PlaytreeReset, "playtree reset" )`).
#[derive(Debug, Clone)]
pub struct CmdPlaytreeReset {
    intf: SkinIntfContext,
    last_revision: u64,
}

impl CmdPlaytreeReset {
    /// Construct a `CmdPlaytreeReset` bound to `intf`.
    pub fn new(intf: SkinIntfContext) -> Self {
        Self {
            intf,
            last_revision: 0,
        }
    }

    /// Return the interface context associated with this command.
    pub fn intf(&self) -> &SkinIntfContext {
        &self.intf
    }

    /// Return the tree revision observed on the most recent reset execution.
    pub fn last_revision(&self) -> u64 {
        self.last_revision
    }

    /// Trigger a playtree change notification (`getPlaytreeVar().onChange()`).
    pub fn try_execute(&mut self) -> VlcResult<u64> {
        let rev = self.intf.reset_playtree()?;
        self.last_revision = rev;
        Ok(rev)
    }
}

impl CmdGeneric for CmdPlaytreeReset {
    fn execute(&mut self) {
        let _ = self.try_execute();
    }

    fn get_type(&self) -> &str {
        CMD_PLAYTREE_RESET_TYPE
    }
}

/// Command to sort the playtree (`CmdPlaytreeSort` via `DEFINE_COMMAND( PlaytreeSort, "playtree sort" )`).
#[derive(Debug, Clone)]
pub struct CmdPlaytreeSort {
    intf: SkinIntfContext,
    criterion: PlaytreeSortCriterion,
    last_revision: u64,
}

impl CmdPlaytreeSort {
    /// Construct a `CmdPlaytreeSort` with upstream default criterion (`Title`, `Ascending`).
    pub fn new(intf: SkinIntfContext) -> Self {
        Self {
            intf,
            criterion: PlaytreeSortCriterion::default(),
            last_revision: 0,
        }
    }

    /// Construct a `CmdPlaytreeSort` with an explicit sort criterion.
    pub fn with_criterion(intf: SkinIntfContext, criterion: PlaytreeSortCriterion) -> Self {
        Self {
            intf,
            criterion,
            last_revision: 0,
        }
    }

    /// Return the interface context associated with this command.
    pub fn intf(&self) -> &SkinIntfContext {
        &self.intf
    }

    /// Return the configured sort criterion.
    pub fn criterion(&self) -> PlaytreeSortCriterion {
        self.criterion
    }

    /// Return the tree revision observed on the most recent sort execution.
    pub fn last_revision(&self) -> u64 {
        self.last_revision
    }

    /// Sort the playtree under lock and return the resulting tree revision.
    pub fn try_execute(&mut self) -> VlcResult<u64> {
        let rev = self.intf.sort_playtree(self.criterion)?;
        self.last_revision = rev;
        Ok(rev)
    }
}

impl CmdGeneric for CmdPlaytreeSort {
    fn execute(&mut self) {
        let _ = self.try_execute();
    }

    fn get_type(&self) -> &str {
        CMD_PLAYTREE_SORT_TYPE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_types_and_kind_parsing_match_upstream() {
        let ctx = SkinIntfContext::default();
        let del = CmdPlaytreeDel::new(ctx.clone(), ctx.playtree_var().clone());
        let reset = CmdPlaytreeReset::new(ctx.clone());
        let sort = CmdPlaytreeSort::new(ctx);

        assert_eq!(del.get_type(), "playtree del");
        assert_eq!(reset.get_type(), "playtree reset");
        assert_eq!(sort.get_type(), "playtree sort");
        assert!(del.check_remove(&reset));

        assert_eq!(
            PlaytreeCommandKind::try_from("playtree del").unwrap(),
            PlaytreeCommandKind::Del
        );
        assert_eq!(
            PlaytreeCommandKind::try_from("playtree reset").unwrap(),
            PlaytreeCommandKind::Reset
        );
        assert_eq!(
            PlaytreeCommandKind::try_from("playtree sort").unwrap(),
            PlaytreeCommandKind::Sort
        );
        assert!(PlaytreeCommandKind::try_from("playtree unknown").is_err());
    }

    #[test]
    fn cmd_playtree_del_removes_only_selected_non_readonly_items() {
        let tree = new_shared_var_tree();
        {
            let mut root = tree.lock().unwrap();
            root.add(VarTree::new_item("Track A", true, false, false, false), None);
            root.add(VarTree::new_item("Track B", false, false, false, false), None);
            root.add(VarTree::new_item("Locked Selected", true, false, false, true), None);

            let mut folder = VarTree::new_item("Folder", false, false, true, false);
            folder.add(VarTree::new_item("Nested Selected", true, false, false, false), None);
            folder.add(VarTree::new_item("Nested Kept", false, false, false, false), None);
            root.add(folder, None);
        }

        let ctx = SkinIntfContext::new(tree.clone());
        let mut cmd = CmdPlaytreeDel::new(ctx, tree.clone());
        cmd.execute();

        assert_eq!(cmd.last_deleted_count(), 2);
        let root = tree.lock().unwrap();
        let remaining_titles: Vec<&str> = root.children.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(remaining_titles, vec!["Track B", "Locked Selected", "Folder"]);
        assert_eq!(root.children[2].children.len(), 1);
        assert_eq!(root.children[2].children[0].title, "Nested Kept");
    }

    #[test]
    fn cmd_playtree_sort_orders_ascending_by_title_by_default() {
        let tree = new_shared_var_tree();
        {
            let mut root = tree.lock().unwrap();
            root.add(VarTree::new_item("zeta.flac", false, false, false, false), None);
            root.add(VarTree::new_item("Alpha.mp3", false, false, false, false), None);
            root.add(VarTree::new_item("beta.ogg", false, false, false, false), None);
        }

        let ctx = SkinIntfContext::new(tree.clone());
        let mut cmd = CmdPlaytreeSort::new(ctx.clone());
        cmd.execute();

        let root = tree.lock().unwrap();
        let titles: Vec<&str> = root.children.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, vec!["Alpha.mp3", "beta.ogg", "zeta.flac"]);
        drop(root);

        assert_eq!(
            ctx.last_sort_criterion().unwrap(),
            Some(PlaytreeSortCriterion::new(
                PlaytreeSortKey::Title,
                PlaytreeSortOrder::Ascending,
            ))
        );
    }

    #[test]
    fn cmd_playtree_reset_bumps_revision() {
        let tree = new_shared_var_tree();
        let initial_rev = tree.lock().unwrap().revision;
        let ctx = SkinIntfContext::new(tree.clone());
        let mut cmd = CmdPlaytreeReset::new(ctx);
        cmd.execute();

        assert_eq!(cmd.last_revision(), initial_rev + 1);
        assert_eq!(tree.lock().unwrap().revision, initial_rev + 1);
    }
}
