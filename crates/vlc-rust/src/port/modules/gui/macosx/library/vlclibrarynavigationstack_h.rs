//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryNavigationStack.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/VLCLibraryNavigationStack.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later);
//!   compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later provenance.
//!
//! This module models `VLCLibraryNavigationStack` alongside the Cocoa/AppKit
//! view-hierarchy primitives (`NSView`, `NSViewController`, `NSWindow`),
//! `VLCLibraryPage`, and `VLCLibraryNavigationEntry` contracts required to
//! manage root/overlay pages, drill-down controller stacks, focus restoration,
//! and overlay-aware view insertion in pure safe Rust.

use std::collections::{HashMap, HashSet};

use crate::prelude::*;

/// Opaque identifier for a Cocoa `NSView` inside [`VlcViewTree`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VlcViewId(pub u64);

/// Opaque identifier for a Cocoa `NSWindow` inside [`VlcViewTree`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct VlcWindowId(pub u64);

/// Pure-Rust state of an `NSView` node managed by [`VlcViewTree`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcViewState {
    pub id: VlcViewId,
    pub label: String,
    pub superview: Option<VlcViewId>,
    pub subviews: Vec<VlcViewId>,
    pub window: Option<VlcWindowId>,
    pub hidden: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub constraints_fill_superview: bool,
}

/// Pure-Rust state of an `NSWindow` managed by [`VlcViewTree`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcWindowState {
    pub id: VlcWindowId,
    pub title: String,
    pub first_responder: Option<VlcViewId>,
}

/// Deterministic pure-Rust Cocoa/AppKit view and window hierarchy.
///
/// Tracks superview/subview ordering (`NSWindowBelow` relative insertion),
/// hidden state, Auto Layout constraint flags, window attachment propagation,
/// and first-responder focus restoration.
#[derive(Debug, Clone, Default)]
pub struct VlcViewTree {
    next_view_id: u64,
    next_window_id: u64,
    views: HashMap<VlcViewId, VlcViewState>,
    windows: HashMap<VlcWindowId, VlcWindowState>,
}

impl VlcViewTree {
    /// Creates an empty view and window hierarchy.
    pub fn new() -> Self {
        Self::default()
    }

    /// Allocates a new `NSView` node with the given debug label.
    pub fn create_view(&mut self, label: impl Into<String>) -> VlcViewId {
        self.next_view_id = self.next_view_id.saturating_add(1);
        let id = VlcViewId(self.next_view_id);
        self.views.insert(
            id,
            VlcViewState {
                id,
                label: label.into(),
                superview: None,
                subviews: Vec::new(),
                window: None,
                hidden: false,
                translates_autoresizing_mask_into_constraints: true,
                constraints_fill_superview: false,
            },
        );
        id
    }

    /// Allocates a new `NSWindow` with the given title.
    pub fn create_window(&mut self, title: impl Into<String>) -> VlcWindowId {
        self.next_window_id = self.next_window_id.saturating_add(1);
        let id = VlcWindowId(self.next_window_id);
        self.windows.insert(
            id,
            VlcWindowState {
                id,
                title: title.into(),
                first_responder: None,
            },
        );
        id
    }

    /// Attaches a root view (and its entire subtree) to a window, or detaches it when `None`.
    pub fn set_view_window(
        &mut self,
        view: VlcViewId,
        window: Option<VlcWindowId>,
    ) -> VlcResult<()> {
        if !self.views.contains_key(&view) {
            return Err(VlcError::NotFound(format!("view {:?}", view)));
        }
        if let Some(win_id) = window {
            if !self.windows.contains_key(&win_id) {
                return Err(VlcError::NotFound(format!("window {:?}", win_id)));
            }
        }
        self.propagate_window(view, window);
        Ok(())
    }

    /// Adds `child` as the top-most subview of `parent`.
    pub fn add_subview(&mut self, parent: VlcViewId, child: VlcViewId) -> VlcResult<()> {
        self.validate_reparent(parent, child)?;
        let _ = self.remove_from_superview(child);
        let parent_window = self.views.get(&parent).and_then(|v| v.window);
        if let Some(p) = self.views.get_mut(&parent) {
            p.subviews.push(child);
        }
        if let Some(c) = self.views.get_mut(&child) {
            c.superview = Some(parent);
        }
        self.propagate_window(child, parent_window);
        Ok(())
    }

    /// Inserts `child` as a subview of `parent` positioned immediately below `relative_to`
    /// (`NSWindowBelow` ordering). Falls back to top-most append if `relative_to` is not
    /// currently a subview of `parent`.
    pub fn add_subview_below(
        &mut self,
        parent: VlcViewId,
        child: VlcViewId,
        relative_to: VlcViewId,
    ) -> VlcResult<()> {
        self.validate_reparent(parent, child)?;
        let _ = self.remove_from_superview(child);
        let parent_window = self.views.get(&parent).and_then(|v| v.window);
        if let Some(p) = self.views.get_mut(&parent) {
            if let Some(pos) = p.subviews.iter().position(|&id| id == relative_to) {
                p.subviews.insert(pos, child);
            } else {
                p.subviews.push(child);
            }
        }
        if let Some(c) = self.views.get_mut(&child) {
            c.superview = Some(parent);
        }
        self.propagate_window(child, parent_window);
        Ok(())
    }

    /// Detaches `view` from its current superview, clearing its window attachment.
    pub fn remove_from_superview(&mut self, view: VlcViewId) -> VlcResult<()> {
        let superview = self
            .views
            .get(&view)
            .ok_or_else(|| VlcError::NotFound(format!("view {:?}", view)))?
            .superview;
        if let Some(parent_id) = superview {
            if let Some(parent) = self.views.get_mut(&parent_id) {
                parent.subviews.retain(|&id| id != view);
            }
            if let Some(v) = self.views.get_mut(&view) {
                v.superview = None;
            }
            self.propagate_window(view, None);
        }
        Ok(())
    }

    /// Mirrors `-[NSView isDescendantOf:]`: returns `true` if `view == ancestor` or
    /// `ancestor` appears in `view`'s superview chain.
    pub fn is_descendant_of(&self, view: VlcViewId, ancestor: VlcViewId) -> bool {
        let mut cursor = Some(view);
        let mut visited = HashSet::new();
        while let Some(current) = cursor {
            if current == ancestor {
                return self.views.contains_key(&current);
            }
            if !visited.insert(current) {
                break;
            }
            cursor = self.views.get(&current).and_then(|v| v.superview);
        }
        false
    }

    /// Returns the superview of `view`, if attached.
    pub fn superview(&self, view: VlcViewId) -> Option<VlcViewId> {
        self.views.get(&view).and_then(|v| v.superview)
    }

    /// Returns the window of `view`, if attached.
    pub fn window_of(&self, view: VlcViewId) -> Option<VlcWindowId> {
        self.views.get(&view).and_then(|v| v.window)
    }

    /// Updates `view.hidden`.
    pub fn set_hidden(&mut self, view: VlcViewId, hidden: bool) -> VlcResult<()> {
        let state = self
            .views
            .get_mut(&view)
            .ok_or_else(|| VlcError::NotFound(format!("view {:?}", view)))?;
        state.hidden = hidden;
        Ok(())
    }

    /// Queries `view.hidden`.
    pub fn is_hidden(&self, view: VlcViewId) -> Option<bool> {
        self.views.get(&view).map(|v| v.hidden)
    }

    /// Sets `view.translatesAutoresizingMaskIntoConstraints`.
    pub fn set_translates_autoresizing_mask_into_constraints(
        &mut self,
        view: VlcViewId,
        translates: bool,
    ) -> VlcResult<()> {
        let state = self
            .views
            .get_mut(&view)
            .ok_or_else(|| VlcError::NotFound(format!("view {:?}", view)))?;
        state.translates_autoresizing_mask_into_constraints = translates;
        Ok(())
    }

    /// Mirrors `-[NSView applyConstraintsToFillSuperview]`.
    pub fn apply_constraints_to_fill_superview(&mut self, view: VlcViewId) -> VlcResult<()> {
        let state = self
            .views
            .get_mut(&view)
            .ok_or_else(|| VlcError::NotFound(format!("view {:?}", view)))?;
        state.constraints_fill_superview = state.superview.is_some();
        Ok(())
    }

    /// Mirrors `-[NSWindow makeFirstResponder:]`.
    pub fn make_first_responder(
        &mut self,
        window: VlcWindowId,
        responder: Option<VlcViewId>,
    ) -> VlcResult<()> {
        if let Some(view) = responder {
            if self.window_of(view) != Some(window) {
                return Err(VlcError::InvalidArg(format!(
                    "view {:?} is not in window {:?}",
                    view, window
                )));
            }
        }
        let win = self
            .windows
            .get_mut(&window)
            .ok_or_else(|| VlcError::NotFound(format!("window {:?}", window)))?;
        win.first_responder = responder;
        Ok(())
    }

    /// Returns the current first responder of `window`.
    pub fn first_responder(&self, window: VlcWindowId) -> Option<VlcViewId> {
        self.windows.get(&window).and_then(|w| w.first_responder)
    }

    /// Returns an immutable reference to a view's state.
    pub fn view(&self, id: VlcViewId) -> Option<&VlcViewState> {
        self.views.get(&id)
    }

    /// Returns an immutable reference to a window's state.
    pub fn window(&self, id: VlcWindowId) -> Option<&VlcWindowState> {
        self.windows.get(&id)
    }

    fn validate_reparent(&self, parent: VlcViewId, child: VlcViewId) -> VlcResult<()> {
        if !self.views.contains_key(&parent) {
            return Err(VlcError::NotFound(format!("parent view {:?}", parent)));
        }
        if !self.views.contains_key(&child) {
            return Err(VlcError::NotFound(format!("child view {:?}", child)));
        }
        if parent == child || self.is_descendant_of(parent, child) {
            return Err(VlcError::InvalidArg(
                "cannot add an ancestor view as its own descendant".to_string(),
            ));
        }
        Ok(())
    }

    fn propagate_window(&mut self, root: VlcViewId, window: Option<VlcWindowId>) {
        let mut stack = vec![root];
        let mut visited = HashSet::new();
        while let Some(id) = stack.pop() {
            if !visited.insert(id) {
                continue;
            }
            if let Some(node) = self.views.get_mut(&id) {
                node.window = window;
                stack.extend(node.subviews.iter().copied());
            }
        }
    }
}

/// Pure-Rust representation of `VLCLibraryPage` (`VLCLibraryPage.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryPage {
    pub view: VlcViewId,
    pub shows_page_title: bool,
}

impl VlcLibraryPage {
    /// Mirrors `-[VLCLibraryPage initWithView:showsPageTitle:]`.
    pub const fn new(view: VlcViewId, shows_page_title: bool) -> Self {
        Self {
            view,
            shows_page_title,
        }
    }
}

/// Pure-Rust representation of an `NSViewController` pushed onto [`VlcLibraryNavigationStack`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcViewController {
    pub id: u64,
    pub title: String,
    pub view: VlcViewId,
    pub meta: VlcMeta,
}

impl VlcViewController {
    /// Creates a view controller bound to `view`.
    pub fn new(id: u64, title: impl Into<String>, view: VlcViewId) -> Self {
        Self {
            id,
            title: title.into(),
            view,
            meta: VlcMeta::new(),
        }
    }
}

/// Pure-Rust representation of `VLCLibraryNavigationEntry` (`VLCLibraryNavigationEntry.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryNavigationEntry {
    pub page: VlcLibraryPage,
    pub overlay: bool,
    pub controller: Option<VlcViewController>,
    pub focus_view: Option<VlcViewId>,
}

impl VlcLibraryNavigationEntry {
    fn root(page: VlcLibraryPage) -> Self {
        Self {
            page,
            overlay: false,
            controller: None,
            focus_view: None,
        }
    }

    fn overlay(page: VlcLibraryPage) -> Self {
        Self {
            page,
            overlay: true,
            controller: None,
            focus_view: None,
        }
    }

    fn detail(controller: VlcViewController, shows_page_title: bool) -> Self {
        let page = VlcLibraryPage::new(controller.view, shows_page_title);
        Self {
            page,
            overlay: false,
            controller: Some(controller),
            focus_view: None,
        }
    }
}

/// Pure-Rust port of `VLCLibraryNavigationStack` (`modules/gui/macosx/library/VLCLibraryNavigationStack.h`).
///
/// Manages a stack of library pages and pushed detail view controllers inside a
/// target container view, supporting overlay pages, focus preservation/restoration,
/// and insertion below an optional loading overlay view.
#[derive(Debug, Clone, Default)]
pub struct VlcLibraryNavigationStack {
    target_view: Option<VlcViewId>,
    loading_overlay_view: Option<VlcViewId>,
    entries: Vec<VlcLibraryNavigationEntry>,
}

impl VlcLibraryNavigationStack {
    /// Mirrors `-[VLCLibraryNavigationStack initWithTargetView:loadingOverlayView:]`.
    pub fn new(target_view: Option<VlcViewId>, loading_overlay_view: Option<VlcViewId>) -> Self {
        Self {
            target_view,
            loading_overlay_view,
            entries: Vec::new(),
        }
    }

    /// Convenience constructor when `target_view` is non-null.
    pub fn with_target_view(
        target_view: VlcViewId,
        loading_overlay_view: Option<VlcViewId>,
    ) -> Self {
        Self::new(Some(target_view), loading_overlay_view)
    }

    /// Returns the currently active page (`@property currentPage`).
    pub fn current_page(&self) -> Option<&VlcLibraryPage> {
        self.entries.last().map(|entry| &entry.page)
    }

    /// Returns the originating view when one or more detail controllers are pushed,
    /// or `None` when already at an origin/root/overlay page (`@property originalView`).
    pub fn original_view(&self) -> Option<VlcViewId> {
        if self.current_controller().is_some() {
            self.origin_entry().map(|entry| entry.page.view)
        } else {
            None
        }
    }

    /// Returns the currently active pushed view controller (`@property currentController`).
    pub fn current_controller(&self) -> Option<&VlcViewController> {
        self.entries
            .last()
            .and_then(|entry| entry.controller.as_ref())
    }

    /// Returns the target container view configured on initialization.
    pub fn target_view(&self) -> Option<VlcViewId> {
        self.target_view
    }

    /// Simulates weak-reference zeroing of `_targetView`.
    pub fn clear_target_view(&mut self) {
        self.target_view = None;
    }

    /// Returns the optional loading overlay view configured on initialization.
    pub fn loading_overlay_view(&self) -> Option<VlcViewId> {
        self.loading_overlay_view
    }

    /// Returns the full navigation stack entries from bottom to top.
    pub fn entries(&self) -> &[VlcLibraryNavigationEntry] {
        &self.entries
    }

    /// Returns the number of entries currently on the stack.
    pub fn depth(&self) -> usize {
        self.entries.len()
    }

    /// Dismisses any active pushed controllers, clears all entries, and installs `page`
    /// as the new root page if `Some` (`-replaceRootPage:`).
    pub fn replace_root_page(&mut self, tree: &mut VlcViewTree, page: Option<VlcLibraryPage>) {
        self.dismiss(tree);
        self.entries.clear();
        if let Some(root_page) = page {
            self.entries.push(VlcLibraryNavigationEntry::root(root_page));
        }
    }

    /// Dismisses any active pushed controllers and pushes an overlay page onto the stack
    /// (`-pushOverlayPage:`).
    pub fn push_overlay_page(&mut self, tree: &mut VlcViewTree, page: VlcLibraryPage) {
        self.dismiss(tree);
        self.entries.push(VlcLibraryNavigationEntry::overlay(page));
    }

    /// Dismisses the overlay entry matching `view`, dismissing any controllers pushed on
    /// top of it first if it is the current origin entry (`-dismissOverlayForView:`).
    pub fn dismiss_overlay_for_view(&mut self, tree: &mut VlcViewTree, view: VlcViewId) -> bool {
        let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.overlay && entry.page.view == view)
        else {
            return false;
        };

        if Some(index) == self.origin_entry_index() {
            self.dismiss(tree);
        }
        self.entries.remove(index);
        true
    }

    /// Pushes `controller` onto the stack from `source_view` (`-pushController:showsPageTitle:fromView:`).
    ///
    /// Returns `false` if `target_view` is cleared, the current page's view is not a direct
    /// subview of `target_view`, or `source_view` is not a descendant of the current page's view.
    pub fn push_controller(
        &mut self,
        tree: &mut VlcViewTree,
        controller: VlcViewController,
        shows_page_title: bool,
        source_view: VlcViewId,
    ) -> bool {
        let Some(target_view) = self.target_view else {
            return false;
        };
        let Some(current_view) = self.current_page().map(|page| page.view) else {
            return false;
        };
        if tree.superview(current_view) != Some(target_view)
            || !tree.is_descendant_of(source_view, current_view)
        {
            return false;
        }

        if self.current_controller().is_none() {
            // Keep the originating page installed to preserve its selection and scroll position.
            if let Some(last) = self.entries.last_mut() {
                last.focus_view = Some(source_view);
            }
            let _ = tree.set_hidden(current_view, true);
        } else {
            let _ = tree.remove_from_superview(current_view);
        }

        self.entries
            .push(VlcLibraryNavigationEntry::detail(controller, shows_page_title));
        self.show_current_view(tree);
        true
    }

    /// Pops the top pushed controller and restores either the previous controller or the
    /// originating page and its first-responder focus view (`-goBack`).
    pub fn go_back(&mut self, tree: &mut VlcViewTree) {
        if self.current_controller().is_none() {
            return;
        }

        if let Some(current_view) = self.current_page().map(|page| page.view) {
            let _ = tree.remove_from_superview(current_view);
        }
        self.entries.pop();

        if self.current_controller().is_some() {
            self.show_current_view(tree);
            return;
        }

        if let Some(origin_view) = self.current_page().map(|page| page.view) {
            let _ = tree.set_hidden(origin_view, false);
        }
        let focus_view = self.entries.last_mut().and_then(|last| last.focus_view.take());
        if let (Some(target_view), Some(focus)) = (self.target_view, focus_view) {
            if let Some(window) = tree.window_of(target_view) {
                if tree.window_of(focus) == Some(window) {
                    let _ = tree.make_first_responder(window, Some(focus));
                }
            }
        }
    }

    /// Dismisses all pushed controllers if a controller is active and the originating
    /// entry's `focus_view` is a descendant of `view` (`-dismissFromView:`).
    pub fn dismiss_from_view(&mut self, tree: &mut VlcViewTree, view: VlcViewId) -> bool {
        if self.current_controller().is_none() {
            return false;
        }
        let Some(focus_view) = self.origin_entry().and_then(|entry| entry.focus_view) else {
            return false;
        };
        if !tree.is_descendant_of(focus_view, view) {
            return false;
        }

        self.dismiss(tree);
        true
    }

    /// Dismisses all pushed controllers back to the originating page without restoring
    /// first-responder focus (`-dismiss`).
    pub fn dismiss(&mut self, tree: &mut VlcViewTree) {
        if self.current_controller().is_none() {
            return;
        }

        if let Some(current_view) = self.current_page().map(|page| page.view) {
            let _ = tree.remove_from_superview(current_view);
        }
        while self.current_controller().is_some() {
            self.entries.pop();
        }
        if let Some(origin_view) = self.current_page().map(|page| page.view) {
            let _ = tree.set_hidden(origin_view, false);
        }
        if let Some(last) = self.entries.last_mut() {
            last.focus_view = None;
        }
    }

    fn origin_entry_index(&self) -> Option<usize> {
        self.entries
            .iter()
            .rposition(|entry| entry.controller.is_none())
    }

    fn origin_entry(&self) -> Option<&VlcLibraryNavigationEntry> {
        self.origin_entry_index()
            .and_then(|index| self.entries.get(index))
    }

    fn show_current_view(&self, tree: &mut VlcViewTree) {
        let Some(target_view) = self.target_view else {
            return;
        };
        let Some(view) = self.current_page().map(|page| page.view) else {
            return;
        };

        let _ = tree.set_translates_autoresizing_mask_into_constraints(view, false);
        if let Some(overlay) = self.loading_overlay_view {
            if tree.superview(overlay) == Some(target_view) {
                let _ = tree.add_subview_below(target_view, view, overlay);
            } else {
                let _ = tree.add_subview(target_view, view);
            }
        } else {
            let _ = tree.add_subview(target_view, view);
        }
        let _ = tree.apply_constraints_to_fill_superview(view);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_fixture() -> (
        VlcViewTree,
        VlcWindowId,
        VlcViewId,
        VlcViewId,
        VlcViewId,
        VlcViewId,
    ) {
        let mut tree = VlcViewTree::new();
        let window = tree.create_window("Library");
        let target = tree.create_view("target");
        tree.set_view_window(target, Some(window)).unwrap();

        let overlay = tree.create_view("loadingOverlay");
        tree.add_subview(target, overlay).unwrap();

        let root_view = tree.create_view("rootPage");
        tree.add_subview(target, root_view).unwrap();

        let source_button = tree.create_view("sourceButton");
        tree.add_subview(root_view, source_button).unwrap();

        (tree, window, target, overlay, root_view, source_button)
    }

    #[test]
    fn push_and_go_back_restores_origin_visibility_and_focus() {
        let (mut tree, window, target, overlay, root_view, source_button) = setup_fixture();
        let mut stack = VlcLibraryNavigationStack::with_target_view(target, Some(overlay));
        stack.replace_root_page(&mut tree, Some(VlcLibraryPage::new(root_view, false)));

        assert_eq!(stack.original_view(), None);
        assert_eq!(stack.current_controller(), None);

        let detail_v1 = tree.create_view("detail1");
        let ctrl_v1 = VlcViewController::new(1, "Album", detail_v1);
        assert!(stack.push_controller(&mut tree, ctrl_v1, true, source_button));

        assert_eq!(stack.original_view(), Some(root_view));
        assert_eq!(stack.current_controller().map(|c| c.id), Some(1));
        assert_eq!(stack.current_page().map(|p| p.shows_page_title), Some(true));
        assert_eq!(tree.is_hidden(root_view), Some(true));
        assert_eq!(tree.superview(detail_v1), Some(target));

        let detail_state = tree.view(detail_v1).unwrap();
        assert!(!detail_state.translates_autoresizing_mask_into_constraints);
        assert!(detail_state.constraints_fill_superview);

        // Inserted below loadingOverlay inside targetView.
        let subviews = &tree.view(target).unwrap().subviews;
        let detail_pos = subviews.iter().position(|&id| id == detail_v1).unwrap();
        let overlay_pos = subviews.iter().position(|&id| id == overlay).unwrap();
        assert!(detail_pos < overlay_pos);

        // Push a second controller; detail_v1 is detached while root_view stays hidden.
        let subsource = tree.create_view("subsource");
        tree.add_subview(detail_v1, subsource).unwrap();
        let detail_v2 = tree.create_view("detail2");
        let ctrl_v2 = VlcViewController::new(2, "Track", detail_v2);
        assert!(stack.push_controller(&mut tree, ctrl_v2, false, subsource));
        assert_eq!(tree.superview(detail_v1), None);
        assert_eq!(tree.superview(detail_v2), Some(target));
        assert_eq!(stack.original_view(), Some(root_view));

        // First goBack restores detail_v1.
        stack.go_back(&mut tree);
        assert_eq!(tree.superview(detail_v2), None);
        assert_eq!(tree.superview(detail_v1), Some(target));
        assert_eq!(stack.current_controller().map(|c| c.id), Some(1));

        // Second goBack returns to root_view and restores first responder.
        stack.go_back(&mut tree);
        assert_eq!(tree.superview(detail_v1), None);
        assert_eq!(tree.is_hidden(root_view), Some(false));
        assert_eq!(stack.current_controller(), None);
        assert_eq!(stack.original_view(), None);
        assert_eq!(tree.first_responder(window), Some(source_button));
    }

    #[test]
    fn push_controller_validates_target_and_hierarchy() {
        let (mut tree, _window, target, _overlay, root_view, source_button) = setup_fixture();
        let mut stack = VlcLibraryNavigationStack::with_target_view(target, None);

        // No current page yet -> fails.
        let orphan_view = tree.create_view("orphan");
        let ctrl = VlcViewController::new(10, "Detail", tree.create_view("detail"));
        assert!(!stack.push_controller(&mut tree, ctrl.clone(), true, source_button));

        stack.replace_root_page(&mut tree, Some(VlcLibraryPage::new(root_view, false)));
        // Source view outside current_view -> fails.
        assert!(!stack.push_controller(&mut tree, ctrl.clone(), true, orphan_view));

        // Cleared target_view -> fails.
        stack.clear_target_view();
        assert!(!stack.push_controller(&mut tree, ctrl, true, source_button));
    }

    #[test]
    fn overlay_and_dismiss_from_view_behavior() {
        let (mut tree, _window, target, _overlay, root_view, source_button) = setup_fixture();
        let mut stack = VlcLibraryNavigationStack::with_target_view(target, None);
        stack.replace_root_page(&mut tree, Some(VlcLibraryPage::new(root_view, false)));

        let overlay_page_view = tree.create_view("overlayPage");
        tree.add_subview(target, overlay_page_view).unwrap();
        let overlay_button = tree.create_view("overlayButton");
        tree.add_subview(overlay_page_view, overlay_button).unwrap();

        stack.push_overlay_page(&mut tree, VlcLibraryPage::new(overlay_page_view, true));
        assert_eq!(stack.depth(), 2);
        assert_eq!(stack.current_page().map(|p| p.view), Some(overlay_page_view));

        let detail_view = tree.create_view("overlayDetail");
        let ctrl = VlcViewController::new(3, "OverlayDetail", detail_view);
        assert!(stack.push_controller(&mut tree, ctrl, true, overlay_button));
        assert_eq!(stack.original_view(), Some(overlay_page_view));

        // Unrelated view cannot dismiss.
        assert!(!stack.dismiss_from_view(&mut tree, source_button));
        assert_eq!(stack.current_controller().map(|c| c.id), Some(3));

        // Dismissing the overlay page when it is the originEntry also dismisses its controllers.
        assert!(stack.dismiss_overlay_for_view(&mut tree, overlay_page_view));
        assert_eq!(stack.current_controller(), None);
        assert_eq!(tree.superview(detail_view), None);
        assert_eq!(tree.is_hidden(overlay_page_view), Some(false));
        assert_eq!(stack.current_page().map(|p| p.view), Some(root_view));
        assert!(!stack.dismiss_overlay_for_view(&mut tree, overlay_page_view));
    }

    #[test]
    fn dismiss_from_view_clears_pushed_controllers_without_focus_restore() {
        let (mut tree, window, target, _overlay, root_view, source_button) = setup_fixture();
        let mut stack = VlcLibraryNavigationStack::with_target_view(target, None);
        stack.replace_root_page(&mut tree, Some(VlcLibraryPage::new(root_view, false)));

        let detail_view = tree.create_view("detail");
        let ctrl = VlcViewController::new(4, "Artist", detail_view);
        assert!(stack.push_controller(&mut tree, ctrl, true, source_button));
        assert!(stack.dismiss_from_view(&mut tree, root_view));

        assert_eq!(stack.current_controller(), None);
        assert_eq!(tree.superview(detail_view), None);
        assert_eq!(tree.is_hidden(root_view), Some(false));
        // dismiss() does not call makeFirstResponder.
        assert_eq!(tree.first_responder(window), None);
    }
}
