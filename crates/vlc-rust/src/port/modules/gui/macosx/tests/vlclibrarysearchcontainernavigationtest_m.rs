//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCLibrarySearchContainerNavigationTest.m`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/tests/VLCLibrarySearchContainerNavigationTest.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with upstream LGPL-2.1-or-later / GPL-2.0-or-later provenance)
//!
//! Tests navigation stack behavior when pushing and dismissing detail controllers from
//! library search results (dedicated search page, search overlay page, and unrelated source views).

#[allow(unused_imports)]
use crate::prelude::*;

/// Opaque handle identifying a view node in [`ViewTree`], mirroring an `NSView *` reference.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct ViewId(pub usize);

/// Kind of mocked AppKit view represented in [`ViewTree`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ViewKind {
    View,
    CollectionView,
}

/// Node in the mocked AppKit view hierarchy (`NSView` / `NSCollectionView`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ViewNode {
    pub id: ViewId,
    pub kind: ViewKind,
    pub superview: Option<ViewId>,
    pub subviews: Vec<ViewId>,
    pub hidden: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub filled_superview: bool,
}

/// In-memory view hierarchy supporting `addSubview:`, `removeFromSuperview`, `isDescendantOf:`,
/// visibility, and first-responder state for macOS library navigation tests.
#[derive(Debug, Default, Clone)]
pub struct ViewTree {
    nodes: Vec<ViewNode>,
    next_controller_id: usize,
    next_page_id: usize,
    first_responder: Option<ViewId>,
}

impl ViewTree {
    /// Creates an empty view hierarchy.
    pub fn new() -> Self {
        Self::default()
    }

    /// Allocates a new `NSView` node.
    pub fn new_view(&mut self) -> ViewId {
        self.alloc_node(ViewKind::View)
    }

    /// Allocates a new `NSCollectionView` node.
    pub fn new_collection_view(&mut self) -> ViewId {
        self.alloc_node(ViewKind::CollectionView)
    }

    fn alloc_node(&mut self, kind: ViewKind) -> ViewId {
        let id = ViewId(self.nodes.len());
        self.nodes.push(ViewNode {
            id,
            kind,
            superview: None,
            subviews: Vec::new(),
            hidden: false,
            translates_autoresizing_mask_into_constraints: true,
            filled_superview: false,
        });
        id
    }

    /// Returns a reference to the view node for `id`.
    pub fn node(&self, id: ViewId) -> VlcResult<&ViewNode> {
        self.nodes
            .get(id.0)
            .ok_or_else(|| VlcError::NotFound(format!("view {} not found", id.0)))
    }

    /// Adds `child` as a subview of `parent`, detaching it from any previous superview.
    pub fn add_subview(&mut self, parent: ViewId, child: ViewId) {
        if parent == child || parent.0 >= self.nodes.len() || child.0 >= self.nodes.len() {
            return;
        }
        self.remove_from_superview(child);
        self.nodes[parent.0].subviews.push(child);
        self.nodes[child.0].superview = Some(parent);
    }

    /// Adds `child` as a subview of `parent` positioned below `relative_to` if present.
    pub fn add_subview_below(&mut self, parent: ViewId, child: ViewId, relative_to: ViewId) {
        if parent == child || parent.0 >= self.nodes.len() || child.0 >= self.nodes.len() {
            return;
        }
        self.remove_from_superview(child);
        let insert_idx = self.nodes[parent.0]
            .subviews
            .iter()
            .position(|&v| v == relative_to)
            .unwrap_or(self.nodes[parent.0].subviews.len());
        self.nodes[parent.0].subviews.insert(insert_idx, child);
        self.nodes[child.0].superview = Some(parent);
    }

    /// Detaches `view` from its current superview, if any.
    pub fn remove_from_superview(&mut self, view: ViewId) {
        if view.0 >= self.nodes.len() {
            return;
        }
        if let Some(prev_parent) = self.nodes[view.0].superview.take() {
            if let Some(parent_node) = self.nodes.get_mut(prev_parent.0) {
                parent_node.subviews.retain(|&v| v != view);
            }
        }
    }

    /// Returns `true` if `view` is `ancestor` or has `ancestor` in its superview chain.
    pub fn is_descendant_of(&self, view: ViewId, ancestor: ViewId) -> bool {
        if view.0 >= self.nodes.len() || ancestor.0 >= self.nodes.len() {
            return false;
        }
        let mut cursor = Some(view);
        let mut steps = 0usize;
        while let Some(current) = cursor {
            if current == ancestor {
                return true;
            }
            if steps > self.nodes.len() {
                break;
            }
            steps += 1;
            cursor = self.nodes.get(current.0).and_then(|n| n.superview);
        }
        false
    }

    /// Returns the direct subviews of `view`.
    pub fn subviews(&self, view: ViewId) -> &[ViewId] {
        self.nodes
            .get(view.0)
            .map(|n| n.subviews.as_slice())
            .unwrap_or(&[])
    }

    /// Returns the superview of `view`, if attached.
    pub fn superview(&self, view: ViewId) -> Option<ViewId> {
        self.nodes.get(view.0).and_then(|n| n.superview)
    }

    /// Returns whether `view` is hidden.
    pub fn is_hidden(&self, view: ViewId) -> bool {
        self.nodes.get(view.0).map(|n| n.hidden).unwrap_or(false)
    }

    /// Sets the `hidden` property on `view`.
    pub fn set_hidden(&mut self, view: ViewId, hidden: bool) {
        if let Some(node) = self.nodes.get_mut(view.0) {
            node.hidden = hidden;
        }
    }

    /// Sets `translatesAutoresizingMaskIntoConstraints` on `view`.
    pub fn set_translates_autoresizing_mask_into_constraints(
        &mut self,
        view: ViewId,
        translates: bool,
    ) {
        if let Some(node) = self.nodes.get_mut(view.0) {
            node.translates_autoresizing_mask_into_constraints = translates;
        }
    }

    /// Marks `view` as constrained to fill its superview (`applyConstraintsToFillSuperview`).
    pub fn apply_constraints_to_fill_superview(&mut self, view: ViewId) {
        if let Some(node) = self.nodes.get_mut(view.0) {
            node.filled_superview = node.superview.is_some();
        }
    }

    /// Sets the active first responder view.
    pub fn make_first_responder(&mut self, view: ViewId) {
        if view.0 < self.nodes.len() {
            self.first_responder = Some(view);
        }
    }

    /// Returns the active first responder view, if any.
    pub fn first_responder(&self) -> Option<ViewId> {
        self.first_responder
    }

    /// Allocates a new `NSViewController` owning a freshly created `NSView`.
    pub fn new_controller(&mut self) -> ViewController {
        let id = self.next_controller_id;
        self.next_controller_id += 1;
        let view = self.new_view();
        ViewController { id, view }
    }

    /// Allocates a new [`VlcLibraryPage`] wrapping `view`.
    pub fn new_page(&mut self, view: ViewId, shows_page_title: bool) -> VlcLibraryPage {
        let id = self.next_page_id;
        self.next_page_id += 1;
        VlcLibraryPage {
            id,
            view,
            shows_page_title,
        }
    }
}

/// Mocked `NSViewController` pairing a controller identity with its root `view`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ViewController {
    pub id: usize,
    pub view: ViewId,
}

/// Mirrors `static NSViewController *SearchResultDetails(void)` in
/// `VLCLibrarySearchContainerNavigationTest.m`.
pub fn search_result_details(tree: &mut ViewTree) -> ViewController {
    tree.new_controller()
}

/// Pure-Rust representation of `VLCLibraryPage`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcLibraryPage {
    pub id: usize,
    pub view: ViewId,
    pub shows_page_title: bool,
}

/// Pure-Rust representation of `VLCLibraryNavigationEntry`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
struct VlcLibraryNavigationEntry {
    page: VlcLibraryPage,
    controller: Option<ViewController>,
    overlay: bool,
    focus_view: Option<ViewId>,
}

/// Pure-Rust port of `VLCLibraryNavigationStack` exercising root pages, overlay pages,
/// pushed detail controllers, back navigation, and source-scoped dismissal.
#[derive(Debug, Clone)]
pub struct VlcLibraryNavigationStack {
    target_view: Option<ViewId>,
    loading_overlay_view: Option<ViewId>,
    entries: Vec<VlcLibraryNavigationEntry>,
}

impl VlcLibraryNavigationStack {
    /// Initializes a navigation stack targeting `target_view` with optional `loading_overlay_view`.
    pub fn new(target_view: ViewId, loading_overlay_view: Option<ViewId>) -> Self {
        Self {
            target_view: Some(target_view),
            loading_overlay_view,
            entries: Vec::new(),
        }
    }

    /// Returns the currently active page on top of the stack.
    pub fn current_page(&self) -> Option<&VlcLibraryPage> {
        self.entries.last().map(|entry| &entry.page)
    }

    fn origin_entry_index(&self) -> Option<usize> {
        self.entries
            .iter()
            .rposition(|entry| entry.controller.is_none())
    }

    /// Returns the originating page view when a detail controller is pushed, or `None`.
    pub fn original_view(&self) -> Option<ViewId> {
        if self.current_controller().is_some() {
            self.origin_entry_index()
                .map(|idx| self.entries[idx].page.view)
        } else {
            None
        }
    }

    /// Returns the active detail controller on top of the stack, if any.
    pub fn current_controller(&self) -> Option<&ViewController> {
        self.entries
            .last()
            .and_then(|entry| entry.controller.as_ref())
    }

    /// Dismisses any pushed detail controllers and replaces the root page.
    pub fn replace_root_page(&mut self, tree: &mut ViewTree, page: Option<VlcLibraryPage>) {
        self.dismiss(tree);
        self.entries.clear();
        if let Some(page) = page {
            self.entries.push(VlcLibraryNavigationEntry {
                page,
                controller: None,
                overlay: false,
                focus_view: None,
            });
        }
    }

    /// Dismisses active detail controllers and pushes an overlay page onto the stack.
    pub fn push_overlay_page(&mut self, tree: &mut ViewTree, page: VlcLibraryPage) {
        self.dismiss(tree);
        self.entries.push(VlcLibraryNavigationEntry {
            page,
            controller: None,
            overlay: true,
            focus_view: None,
        });
    }

    /// Dismisses the overlay entry associated with `view`, unwinding pushed detail controllers
    /// if the overlay was the originating page.
    pub fn dismiss_overlay_for_view(&mut self, tree: &mut ViewTree, view: ViewId) -> bool {
        let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.overlay && entry.page.view == view)
        else {
            return false;
        };

        if self.origin_entry_index() == Some(index) {
            self.dismiss(tree);
        }
        if index < self.entries.len() {
            self.entries.remove(index);
        }
        true
    }

    /// Pushes `controller` from `source_view`, hiding the originating page while preserving it
    /// in `target_view` or removing an intermediate detail view.
    pub fn push_controller(
        &mut self,
        tree: &mut ViewTree,
        controller: ViewController,
        shows_page_title: bool,
        source_view: ViewId,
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
            if let Some(last) = self.entries.last_mut() {
                last.focus_view = Some(source_view);
            }
            tree.set_hidden(current_view, true);
        } else {
            tree.remove_from_superview(current_view);
        }

        let page = tree.new_page(controller.view, shows_page_title);
        self.entries.push(VlcLibraryNavigationEntry {
            page,
            controller: Some(controller),
            overlay: false,
            focus_view: None,
        });
        self.show_current_view(tree);
        true
    }

    /// Pops the top detail controller and restores either the prior detail or originating page.
    pub fn go_back(&mut self, tree: &mut ViewTree) {
        if self.current_controller().is_none() {
            return;
        }

        if let Some(page) = self.current_page() {
            tree.remove_from_superview(page.view);
        }
        self.entries.pop();

        if self.current_controller().is_some() {
            self.show_current_view(tree);
            return;
        }

        if let Some(last) = self.entries.last_mut() {
            tree.set_hidden(last.page.view, false);
            if let Some(focus_view) = last.focus_view.take() {
                tree.make_first_responder(focus_view);
            }
        }
    }

    /// Dismisses pushed detail controllers only when the originating `focus_view` is a descendant
    /// of `view`.
    pub fn dismiss_from_view(&mut self, tree: &mut ViewTree, view: ViewId) -> bool {
        if self.current_controller().is_none() {
            return false;
        }
        let Some(origin_idx) = self.origin_entry_index() else {
            return false;
        };
        let Some(focus_view) = self.entries[origin_idx].focus_view else {
            return false;
        };
        if !tree.is_descendant_of(focus_view, view) {
            return false;
        }

        self.dismiss(tree);
        true
    }

    /// Dismisses all pushed detail controllers back to the originating page and reveals it.
    pub fn dismiss(&mut self, tree: &mut ViewTree) {
        if self.current_controller().is_none() {
            return;
        }

        if let Some(page) = self.current_page() {
            tree.remove_from_superview(page.view);
        }
        while self.current_controller().is_some() {
            self.entries.pop();
        }
        if let Some(last) = self.entries.last_mut() {
            tree.set_hidden(last.page.view, false);
            last.focus_view = None;
        }
    }

    fn show_current_view(&self, tree: &mut ViewTree) {
        let Some(target_view) = self.target_view else {
            return;
        };
        let Some(view) = self.current_page().map(|page| page.view) else {
            return;
        };
        tree.set_translates_autoresizing_mask_into_constraints(view, false);
        if let Some(overlay) = self.loading_overlay_view {
            if tree.superview(overlay) == Some(target_view) {
                tree.add_subview_below(target_view, view, overlay);
                tree.apply_constraints_to_fill_superview(view);
                return;
            }
        }
        tree.add_subview(target_view, view);
        tree.apply_constraints_to_fill_superview(view);
    }
}

/// Pure-Rust port of `VLCLibrarySearchContainerNavigationTest`.
#[derive(Debug, Clone)]
pub struct VlcLibrarySearchContainerNavigationTest {
    pub tree: ViewTree,
    pub target_view: ViewId,
    pub stack: VlcLibraryNavigationStack,
}

impl VlcLibrarySearchContainerNavigationTest {
    /// Mirrors `-[VLCLibrarySearchContainerNavigationTest setUp]`.
    pub fn set_up() -> Self {
        let mut tree = ViewTree::new();
        let target_view = tree.new_view();
        let stack = VlcLibraryNavigationStack::new(target_view, None);
        Self {
            tree,
            target_view,
            stack,
        }
    }

    /// Mirrors `testDismissingDedicatedSearchDetailsRestoresTheEnclosingPage`.
    pub fn test_dismissing_dedicated_search_details_restores_the_enclosing_page(
        &mut self,
    ) -> VlcResult<()> {
        let search_page = self.tree.new_view();
        let search_results = self.tree.new_view();
        let result_grid = self.tree.new_collection_view();
        self.tree.add_subview(self.target_view, search_page);
        let root_page = self.tree.new_page(search_page, false);
        self.stack.replace_root_page(&mut self.tree, Some(root_page));
        self.tree.add_subview(search_page, search_results);
        self.tree.add_subview(search_results, result_grid);

        let result_detail = search_result_details(&mut self.tree);
        let nested_detail = search_result_details(&mut self.tree);
        assert!(self.stack.push_controller(&mut self.tree, result_detail, false, result_grid));
        assert!(self.stack.push_controller(
            &mut self.tree,
            nested_detail,
            false,
            result_detail.view
        ));
        assert_eq!(self.stack.original_view(), Some(search_page));
        assert!(self.tree.is_hidden(search_page));
        assert!(!self.tree.is_hidden(search_results));

        assert!(self.stack.dismiss_from_view(&mut self.tree, search_results));
        assert!(!self.tree.is_hidden(search_page));
        assert_eq!(self.tree.subviews(self.target_view), &[search_page]);
        assert_eq!(self.tree.superview(result_grid), Some(search_results));
        assert_eq!(self.stack.current_controller(), None);
        assert_eq!(self.stack.current_page(), Some(&root_page));
        Ok(())
    }

    /// Mirrors `testDismissingSearchOverlayDetailsRestoresTheOverlay`.
    pub fn test_dismissing_search_overlay_details_restores_the_overlay(&mut self) -> VlcResult<()> {
        let main_page = self.tree.new_view();
        let search_overlay = self.tree.new_view();
        let result_grid = self.tree.new_collection_view();
        self.tree.add_subview(self.target_view, main_page);
        self.tree.add_subview(self.target_view, search_overlay);
        self.tree.add_subview(search_overlay, result_grid);

        let root_page = self.tree.new_page(main_page, true);
        let overlay_page = self.tree.new_page(search_overlay, false);
        self.stack.replace_root_page(&mut self.tree, Some(root_page));
        self.stack.push_overlay_page(&mut self.tree, overlay_page);
        assert_eq!(self.stack.current_page(), Some(&overlay_page));

        let result_detail = search_result_details(&mut self.tree);
        assert!(self.stack.push_controller(&mut self.tree, result_detail, false, result_grid));
        assert_eq!(self.stack.original_view(), Some(search_overlay));
        assert!(self.tree.is_hidden(search_overlay));

        assert!(self.stack.dismiss_from_view(&mut self.tree, search_overlay));
        assert!(!self.tree.is_hidden(search_overlay));
        assert_eq!(
            self.tree.subviews(self.target_view),
            &[main_page, search_overlay]
        );
        assert_eq!(self.tree.superview(result_grid), Some(search_overlay));
        assert_eq!(self.stack.current_controller(), None);
        assert_eq!(self.stack.current_page(), Some(&overlay_page));

        assert!(self.stack.push_controller(&mut self.tree, result_detail, true, result_grid));
        assert!(self.stack.current_page().is_some_and(|p| p.shows_page_title));
        self.stack.go_back(&mut self.tree);
        assert_eq!(self.stack.current_page(), Some(&overlay_page));
        assert!(!self.tree.is_hidden(search_overlay));

        assert!(self.stack.push_controller(&mut self.tree, result_detail, true, result_grid));
        assert!(self.stack.dismiss_overlay_for_view(&mut self.tree, search_overlay));
        self.tree.remove_from_superview(search_overlay);
        assert_eq!(self.tree.superview(result_detail.view), None);
        assert_eq!(self.stack.current_page(), Some(&root_page));
        assert!(!self.tree.is_hidden(main_page));
        assert_eq!(self.tree.subviews(self.target_view), &[main_page]);
        Ok(())
    }

    /// Mirrors `testDismissingSearchDetailsLeavesAnUnrelatedNavigationSourceOpen`.
    pub fn test_dismissing_search_details_leaves_an_unrelated_navigation_source_open(
        &mut self,
    ) -> VlcResult<()> {
        let original_page = self.tree.new_view();
        let search_results = self.tree.new_view();
        let main_grid = self.tree.new_collection_view();
        self.tree.add_subview(self.target_view, original_page);
        let root_page = self.tree.new_page(original_page, false);
        self.stack.replace_root_page(&mut self.tree, Some(root_page));
        self.tree.add_subview(original_page, search_results);
        self.tree.add_subview(original_page, main_grid);

        let library_detail = search_result_details(&mut self.tree);
        assert!(self.stack.push_controller(&mut self.tree, library_detail, false, main_grid));
        assert!(self.tree.is_hidden(original_page));

        assert!(!self.stack.dismiss_from_view(&mut self.tree, search_results));
        assert_eq!(self.stack.current_controller(), Some(&library_detail));
        assert_eq!(
            self.tree.superview(library_detail.view),
            Some(self.target_view)
        );
        assert!(self.tree.is_hidden(original_page));

        self.stack.dismiss(&mut self.tree);
        assert!(!self.stack.dismiss_from_view(&mut self.tree, search_results));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dismissing_dedicated_search_details_restores_the_enclosing_page() {
        let mut tc = VlcLibrarySearchContainerNavigationTest::set_up();
        tc.test_dismissing_dedicated_search_details_restores_the_enclosing_page()
            .expect("dedicated search details dismissal test must succeed");
    }

    #[test]
    fn dismissing_search_overlay_details_restores_the_overlay() {
        let mut tc = VlcLibrarySearchContainerNavigationTest::set_up();
        tc.test_dismissing_search_overlay_details_restores_the_overlay()
            .expect("search overlay details dismissal test must succeed");
    }

    #[test]
    fn dismissing_search_details_leaves_an_unrelated_navigation_source_open() {
        let mut tc = VlcLibrarySearchContainerNavigationTest::set_up();
        tc.test_dismissing_search_details_leaves_an_unrelated_navigation_source_open()
            .expect("unrelated navigation source test must succeed");
    }

    #[test]
    fn pushing_from_unrelated_source_is_rejected() {
        let mut tc = VlcLibrarySearchContainerNavigationTest::set_up();
        let page_view = tc.tree.new_view();
        let unrelated = tc.tree.new_view();
        tc.tree.add_subview(tc.target_view, page_view);
        let root_page = tc.tree.new_page(page_view, false);
        tc.stack.replace_root_page(&mut tc.tree, Some(root_page));

        let detail = search_result_details(&mut tc.tree);
        assert!(!tc.stack.push_controller(&mut tc.tree, detail, false, unrelated));
        assert_eq!(tc.stack.current_controller(), None);
        assert_eq!(tc.stack.original_view(), None);
    }
}
