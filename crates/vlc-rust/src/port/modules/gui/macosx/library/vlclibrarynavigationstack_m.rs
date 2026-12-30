//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/library/VLCLibraryNavigationStack.m`.
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Upstream provenance: GPL-2.0-or-later / LGPL-2.1-or-later.
//!
//! Implements the macOS library navigation stack state machine, managing root
//! pages, overlay pages, pushed detail `NSViewController` entries, view
//! hierarchy attachment/z-ordering relative to a loading overlay view, focus
//! restoration (`makeFirstResponder`), and dismissal semantics.

use std::collections::HashMap;

use crate::prelude::*;

/// Opaque handle identifying a view (`NSView *`) in [`ViewHierarchy`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct ViewId(pub u64);

/// Opaque handle identifying a window (`NSWindow *`) in [`ViewHierarchy`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct WindowId(pub u64);

/// Opaque handle identifying a view controller (`NSViewController *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct ControllerId(pub u64);

/// AppKit subview z-ordering mode (`NSWindowOrderingMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowOrderingMode {
    Above,
    Below,
    Out,
}

/// Pure-Rust representation of an `NSView` node inside [`ViewHierarchy`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewNode {
    pub id: ViewId,
    pub superview: Option<ViewId>,
    pub subviews: Vec<ViewId>,
    pub hidden: bool,
    pub translates_autoresizing_mask_into_constraints: bool,
    pub filled_superview_constraints: bool,
    pub root_window: Option<WindowId>,
}

impl ViewNode {
    fn new(id: ViewId) -> Self {
        Self {
            id,
            superview: None,
            subviews: Vec::new(),
            hidden: false,
            translates_autoresizing_mask_into_constraints: true,
            filled_superview_constraints: false,
            root_window: None,
        }
    }
}

/// Pure-Rust representation of an `NSWindow` node inside [`ViewHierarchy`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowNode {
    pub id: WindowId,
    pub first_responder: Option<ViewId>,
}

impl WindowNode {
    fn new(id: WindowId) -> Self {
        Self {
            id,
            first_responder: None,
        }
    }
}

/// Self-contained pure-Rust AppKit view/window hierarchy model.
///
/// Tracks `NSView` parent/child relationships, z-order, visibility (`hidden`),
/// Auto Layout flags (`translatesAutoresizingMaskIntoConstraints` and
/// `applyConstraintsToFillSuperview`), window attachment, and
/// `makeFirstResponder:`. Removing a view from the hierarchy models `__weak`
/// references becoming `nil`.
#[derive(Debug, Default, Clone)]
pub struct ViewHierarchy {
    views: HashMap<ViewId, ViewNode>,
    windows: HashMap<WindowId, WindowNode>,
    next_view_id: u64,
    next_window_id: u64,
}

impl ViewHierarchy {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new detached view and returns its [`ViewId`].
    pub fn create_view(&mut self) -> ViewId {
        self.next_view_id += 1;
        let id = ViewId(self.next_view_id);
        self.views.insert(id, ViewNode::new(id));
        id
    }

    /// Creates a new window and returns its [`WindowId`].
    pub fn create_window(&mut self) -> WindowId {
        self.next_window_id += 1;
        let id = WindowId(self.next_window_id);
        self.windows.insert(id, WindowNode::new(id));
        id
    }

    /// Creates a new root view attached directly to `window`.
    pub fn create_view_in_window(&mut self, window: WindowId) -> ViewId {
        let id = self.create_view();
        self.attach_view_to_window(id, window);
        id
    }

    /// Destroys a view (detaching it from its superview and clearing weak refs).
    pub fn remove_view(&mut self, view: ViewId) {
        self.remove_from_superview(view);
        if let Some(node) = self.views.remove(&view) {
            for child in node.subviews {
                if let Some(child_node) = self.views.get_mut(&child) {
                    child_node.superview = None;
                }
            }
        }
    }

    pub fn contains_view(&self, view: ViewId) -> bool {
        self.views.contains_key(&view)
    }

    pub fn view(&self, view: ViewId) -> Option<&ViewNode> {
        self.views.get(&view)
    }

    pub fn window(&self, window: WindowId) -> Option<&WindowNode> {
        self.windows.get(&window)
    }

    pub fn superview(&self, view: ViewId) -> Option<ViewId> {
        self.views.get(&view).and_then(|v| v.superview)
    }

    pub fn subviews(&self, view: ViewId) -> &[ViewId] {
        self.views
            .get(&view)
            .map(|v| v.subviews.as_slice())
            .unwrap_or(&[])
    }

    pub fn is_hidden(&self, view: ViewId) -> bool {
        self.views.get(&view).is_some_and(|v| v.hidden)
    }

    pub fn set_hidden(&mut self, view: ViewId, hidden: bool) {
        if let Some(node) = self.views.get_mut(&view) {
            node.hidden = hidden;
        }
    }

    pub fn translates_autoresizing_mask_into_constraints(&self, view: ViewId) -> bool {
        self.views
            .get(&view)
            .is_some_and(|v| v.translates_autoresizing_mask_into_constraints)
    }

    pub fn set_translates_autoresizing_mask_into_constraints(
        &mut self,
        view: ViewId,
        translates: bool,
    ) {
        if let Some(node) = self.views.get_mut(&view) {
            node.translates_autoresizing_mask_into_constraints = translates;
        }
    }

    pub fn filled_superview_constraints(&self, view: ViewId) -> bool {
        self.views
            .get(&view)
            .is_some_and(|v| v.filled_superview_constraints)
    }

    /// Mirrors `-[NSView applyConstraintsToFillSuperview]` from `NSView+VLCAdditions`.
    pub fn apply_constraints_to_fill_superview(&mut self, view: ViewId) {
        if let Some(node) = self.views.get_mut(&view) {
            if node.superview.is_some() {
                node.filled_superview_constraints = true;
            }
        }
    }

    /// Associates a view directly with `window` (like an `NSWindow`'s contentView).
    pub fn attach_view_to_window(&mut self, view: ViewId, window: WindowId) {
        if self.windows.contains_key(&window) {
            if let Some(node) = self.views.get_mut(&view) {
                node.root_window = Some(window);
            }
        }
    }

    /// Resolves the `NSWindow` a view belongs to by walking its superview chain.
    pub fn view_window(&self, view: ViewId) -> Option<WindowId> {
        let mut cursor = Some(view);
        let mut steps = 0usize;
        let limit = self.views.len();
        while let Some(id) = cursor {
            if steps > limit {
                break;
            }
            steps += 1;
            let node = self.views.get(&id)?;
            if let Some(win) = node.root_window {
                return Some(win);
            }
            cursor = node.superview;
        }
        None
    }

    /// Mirrors `-[NSWindow makeFirstResponder:]`.
    pub fn make_first_responder(&mut self, window: WindowId, view: ViewId) -> bool {
        if !self.views.contains_key(&view) {
            return false;
        }
        if let Some(win) = self.windows.get_mut(&window) {
            win.first_responder = Some(view);
            true
        } else {
            false
        }
    }

    pub fn first_responder(&self, window: WindowId) -> Option<ViewId> {
        self.windows.get(&window).and_then(|w| w.first_responder)
    }

    /// Mirrors `-[NSView isDescendantOf:]`.
    ///
    /// Returns `true` if `view == ancestor` or `ancestor` appears in `view`'s
    /// superview chain.
    pub fn is_descendant_of(&self, view: ViewId, ancestor: ViewId) -> bool {
        if !self.views.contains_key(&view) || !self.views.contains_key(&ancestor) {
            return false;
        }
        let mut cursor = Some(view);
        let mut steps = 0usize;
        let limit = self.views.len();
        while let Some(id) = cursor {
            if id == ancestor {
                return true;
            }
            if steps > limit {
                break;
            }
            steps += 1;
            cursor = self.views.get(&id).and_then(|v| v.superview);
        }
        false
    }

    /// Mirrors `-[NSView addSubview:]`.
    pub fn add_subview(&mut self, target: ViewId, subview: ViewId) {
        self.add_subview_positioned(target, subview, WindowOrderingMode::Above, None);
    }

    /// Mirrors `-[NSView addSubview:positioned:relativeTo:]`.
    pub fn add_subview_positioned(
        &mut self,
        target: ViewId,
        subview: ViewId,
        positioned: WindowOrderingMode,
        relative_to: Option<ViewId>,
    ) {
        if target == subview
            || !self.views.contains_key(&target)
            || !self.views.contains_key(&subview)
            || self.is_descendant_of(target, subview)
        {
            return;
        }

        self.remove_from_superview(subview);

        if positioned == WindowOrderingMode::Out {
            return;
        }

        if let Some(parent) = self.views.get_mut(&target) {
            let insert_idx = match (positioned, relative_to) {
                (WindowOrderingMode::Below, Some(rel)) => {
                    parent.subviews.iter().position(|&id| id == rel).unwrap_or(0)
                }
                (WindowOrderingMode::Below, None) => 0,
                (WindowOrderingMode::Above, Some(rel)) => parent
                    .subviews
                    .iter()
                    .position(|&id| id == rel)
                    .map(|idx| idx + 1)
                    .unwrap_or(parent.subviews.len()),
                (WindowOrderingMode::Above, None) => parent.subviews.len(),
                (WindowOrderingMode::Out, _) => unreachable!(),
            };
            parent.subviews.insert(insert_idx, subview);
        }

        if let Some(child) = self.views.get_mut(&subview) {
            child.superview = Some(target);
        }
    }

    /// Mirrors `-[NSView removeFromSuperview]`.
    pub fn remove_from_superview(&mut self, view: ViewId) {
        let Some(old_parent) = self.views.get_mut(&view).and_then(|v| {
            let prev = v.superview.take();
            v.filled_superview_constraints = false;
            prev
        }) else {
            return;
        };

        if let Some(parent) = self.views.get_mut(&old_parent) {
            parent.subviews.retain(|&id| id != view);
        }
    }
}

/// Port of `VLCLibraryPage`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCLibraryPage {
    pub view: ViewId,
    pub shows_page_title: bool,
}

impl VLCLibraryPage {
    /// Mirrors `-[VLCLibraryPage initWithView:showsPageTitle:]`.
    pub fn new(view: ViewId, shows_page_title: bool) -> Self {
        Self {
            view,
            shows_page_title,
        }
    }
}

/// Port of `NSViewController` handle paired with its root view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCViewController {
    pub id: ControllerId,
    pub view: ViewId,
}

impl VLCViewController {
    pub fn new(id: ControllerId, view: ViewId) -> Self {
        Self { id, view }
    }
}

/// Port of `VLCLibraryNavigationEntry`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VLCLibraryNavigationEntry {
    pub page: VLCLibraryPage,
    pub overlay: bool,
    pub controller: Option<VLCViewController>,
    pub focus_view: Option<ViewId>,
}

impl VLCLibraryNavigationEntry {
    pub fn new(page: VLCLibraryPage) -> Self {
        Self {
            page,
            overlay: false,
            controller: None,
            focus_view: None,
        }
    }
}

/// Port of `VLCLibraryNavigationStack`.
///
/// Maintains a stack of [`VLCLibraryNavigationEntry`] items representing:
/// - a base root page (`controller == None`, `overlay == false`),
/// - optional overlay pages (`controller == None`, `overlay == true`), and
/// - pushed detail view-controller pages (`controller == Some(...)`).
#[derive(Debug, Clone, Default)]
pub struct VLCLibraryNavigationStack {
    target_view: Option<ViewId>,
    loading_overlay_view: Option<ViewId>,
    entries: Vec<VLCLibraryNavigationEntry>,
}

impl VLCLibraryNavigationStack {
    /// Mirrors `-[VLCLibraryNavigationStack initWithTargetView:loadingOverlayView:]`.
    pub fn init_with_target_view(
        target_view: ViewId,
        loading_overlay_view: Option<ViewId>,
    ) -> Self {
        Self {
            target_view: Some(target_view),
            loading_overlay_view,
            entries: Vec::new(),
        }
    }

    /// Creates a navigation stack with explicit optional target and overlay views.
    pub fn new(target_view: Option<ViewId>, loading_overlay_view: Option<ViewId>) -> Self {
        Self {
            target_view,
            loading_overlay_view,
            entries: Vec::new(),
        }
    }

    /// Returns the number of entries currently on the navigation stack.
    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    /// Mirrors `@property currentPage`.
    pub fn current_page(&self) -> Option<&VLCLibraryPage> {
        self.entries.last().map(|entry| &entry.page)
    }

    /// Mirrors `- (VLCLibraryNavigationEntry *)originEntry`.
    ///
    /// Finds the most recent entry on the stack that has no controller
    /// (either the root page or the topmost overlay page).
    pub fn origin_entry(&self) -> Option<&VLCLibraryNavigationEntry> {
        self.entries
            .iter()
            .rev()
            .find(|entry| entry.controller.is_none())
    }

    fn origin_entry_index(&self) -> Option<usize> {
        self.entries
            .iter()
            .rposition(|entry| entry.controller.is_none())
    }

    /// Mirrors `@property originalView`.
    pub fn original_view(&self) -> Option<ViewId> {
        if self.current_controller().is_some() {
            self.origin_entry().map(|entry| entry.page.view)
        } else {
            None
        }
    }

    /// Mirrors `@property currentController`.
    pub fn current_controller(&self) -> Option<&VLCViewController> {
        self.entries
            .last()
            .and_then(|entry| entry.controller.as_ref())
    }

    /// Mirrors `- (void)replaceRootPage:(nullable VLCLibraryPage *)page`.
    pub fn replace_root_page(&mut self, host: &mut ViewHierarchy, page: Option<VLCLibraryPage>) {
        self.dismiss(host);
        self.entries.clear();
        if let Some(page) = page {
            self.entries.push(VLCLibraryNavigationEntry::new(page));
        }
    }

    /// Mirrors `- (void)pushOverlayPage:(VLCLibraryPage *)page`.
    pub fn push_overlay_page(&mut self, host: &mut ViewHierarchy, page: VLCLibraryPage) {
        self.dismiss(host);
        let mut entry = VLCLibraryNavigationEntry::new(page);
        entry.overlay = true;
        self.entries.push(entry);
    }

    /// Mirrors `- (BOOL)dismissOverlayForView:(NSView *)view`.
    pub fn dismiss_overlay_for_view(&mut self, host: &mut ViewHierarchy, view: ViewId) -> bool {
        let Some(index) = self
            .entries
            .iter()
            .position(|entry| entry.overlay && entry.page.view == view)
        else {
            return false;
        };

        if self.origin_entry_index() == Some(index) {
            self.dismiss(host);
        }
        self.entries.remove(index);
        true
    }

    /// Mirrors `- (BOOL)pushController:(NSViewController *)controller showsPageTitle:(BOOL)showsPageTitle fromView:(NSView *)sourceView`.
    pub fn push_controller(
        &mut self,
        host: &mut ViewHierarchy,
        controller: VLCViewController,
        shows_page_title: bool,
        source_view: ViewId,
    ) -> bool {
        let Some(current_view) = self.current_page().map(|page| page.view) else {
            return false;
        };
        let Some(target_view) = self.target_view.filter(|&tv| host.contains_view(tv)) else {
            return false;
        };

        if host.superview(current_view) != Some(target_view)
            || !host.is_descendant_of(source_view, current_view)
        {
            return false;
        }

        if self.current_controller().is_none() {
            // Keep the originating page installed to preserve its selection and scroll position.
            if let Some(last) = self.entries.last_mut() {
                last.focus_view = Some(source_view);
            }
            host.set_hidden(current_view, true);
        } else {
            host.remove_from_superview(current_view);
        }

        let detail_page = VLCLibraryPage::new(controller.view, shows_page_title);
        let mut detail = VLCLibraryNavigationEntry::new(detail_page);
        detail.controller = Some(controller);
        self.entries.push(detail);
        self.show_current_view(host);
        true
    }

    /// Mirrors `- (void)goBack`.
    pub fn go_back(&mut self, host: &mut ViewHierarchy) {
        if self.current_controller().is_none() {
            return;
        }

        if let Some(current_view) = self.current_page().map(|page| page.view) {
            host.remove_from_superview(current_view);
        }
        self.entries.pop();

        if self.current_controller().is_some() {
            self.show_current_view(host);
            return;
        }

        if let Some(origin_view) = self.current_page().map(|page| page.view) {
            host.set_hidden(origin_view, false);
        }

        let focus_view = self
            .entries
            .last_mut()
            .and_then(|entry| entry.focus_view.take());
        let window = self.target_view.and_then(|tv| host.view_window(tv));
        if let (Some(fv), Some(win)) = (focus_view, window) {
            if host.view_window(fv) == Some(win) {
                host.make_first_responder(win, fv);
            }
        }
    }

    /// Mirrors `- (BOOL)dismissFromView:(NSView *)view`.
    pub fn dismiss_from_view(&mut self, host: &mut ViewHierarchy, view: ViewId) -> bool {
        if self.current_controller().is_none() {
            return false;
        }

        let Some(focus_view) = self.origin_entry().and_then(|entry| entry.focus_view) else {
            return false;
        };
        if !host.is_descendant_of(focus_view, view) {
            return false;
        }

        self.dismiss(host);
        true
    }

    /// Mirrors `- (void)dismiss`.
    pub fn dismiss(&mut self, host: &mut ViewHierarchy) {
        if self.current_controller().is_none() {
            return;
        }

        if let Some(current_view) = self.current_page().map(|page| page.view) {
            host.remove_from_superview(current_view);
        }
        while self.current_controller().is_some() {
            self.entries.pop();
        }
        if let Some(origin_view) = self.current_page().map(|page| page.view) {
            host.set_hidden(origin_view, false);
        }
        if let Some(last) = self.entries.last_mut() {
            last.focus_view = None;
        }
    }

    /// Mirrors `- (void)showCurrentView`.
    fn show_current_view(&self, host: &mut ViewHierarchy) {
        let Some(target_view) = self.target_view.filter(|&tv| host.contains_view(tv)) else {
            return;
        };
        let Some(view) = self
            .current_page()
            .map(|page| page.view)
            .filter(|&v| host.contains_view(v))
        else {
            return;
        };

        host.set_translates_autoresizing_mask_into_constraints(view, false);
        if let Some(overlay) = self
            .loading_overlay_view
            .filter(|&ov| host.superview(ov) == Some(target_view))
        {
            host.add_subview_positioned(target_view, view, WindowOrderingMode::Below, Some(overlay));
        } else {
            host.add_subview(target_view, view);
        }
        host.apply_constraints_to_fill_superview(view);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_stack_with_root() -> (
        ViewHierarchy,
        WindowId,
        ViewId,
        ViewId,
        ViewId,
        ViewId,
        VLCLibraryNavigationStack,
    ) {
        let mut host = ViewHierarchy::new();
        let window = host.create_window();
        let target_view = host.create_view_in_window(window);
        let root_view = host.create_view();
        let source_view = host.create_view();
        let loading_overlay = host.create_view();

        host.add_subview(target_view, root_view);
        host.add_subview(root_view, source_view);
        host.add_subview(target_view, loading_overlay);

        let mut stack =
            VLCLibraryNavigationStack::init_with_target_view(target_view, Some(loading_overlay));
        stack.replace_root_page(&mut host, Some(VLCLibraryPage::new(root_view, false)));

        (
            host,
            window,
            target_view,
            root_view,
            source_view,
            loading_overlay,
            stack,
        )
    }

    #[test]
    fn push_and_go_back_preserves_root_and_restores_focus() {
        let (mut host, window, target_view, root_view, source_view, loading_overlay, mut stack) =
            setup_stack_with_root();

        let detail1_view = host.create_view();
        let detail1_btn = host.create_view();
        host.add_subview(detail1_view, detail1_btn);
        let detail1_ctrl = VLCViewController::new(ControllerId(1), detail1_view);

        assert!(stack.push_controller(&mut host, detail1_ctrl, true, source_view));
        assert!(host.is_hidden(root_view));
        assert_eq!(stack.original_view(), Some(root_view));
        assert_eq!(stack.current_controller().map(|c| c.id), Some(ControllerId(1)));
        assert_eq!(
            stack.current_page().map(|p| (p.view, p.shows_page_title)),
            Some((detail1_view, true))
        );
        assert!(!host.translates_autoresizing_mask_into_constraints(detail1_view));
        assert!(host.filled_superview_constraints(detail1_view));
        assert_eq!(
            host.subviews(target_view),
            &[root_view, detail1_view, loading_overlay]
        );

        let detail2_view = host.create_view();
        let detail2_ctrl = VLCViewController::new(ControllerId(2), detail2_view);
        assert!(stack.push_controller(&mut host, detail2_ctrl, false, detail1_btn));
        assert_eq!(host.superview(detail1_view), None);
        assert_eq!(stack.original_view(), Some(root_view));
        assert_eq!(
            host.subviews(target_view),
            &[root_view, detail2_view, loading_overlay]
        );

        stack.go_back(&mut host);
        assert_eq!(host.superview(detail2_view), None);
        assert_eq!(stack.current_controller().map(|c| c.id), Some(ControllerId(1)));
        assert_eq!(
            host.subviews(target_view),
            &[root_view, detail1_view, loading_overlay]
        );

        stack.go_back(&mut host);
        assert_eq!(host.superview(detail1_view), None);
        assert!(!host.is_hidden(root_view));
        assert_eq!(stack.current_controller(), None);
        assert_eq!(stack.original_view(), None);
        assert_eq!(host.first_responder(window), Some(source_view));
    }

    #[test]
    fn push_rejects_invalid_source_or_uninstalled_current_view() {
        let (mut host, _win, _target, _root, _source, _overlay, mut stack) =
            setup_stack_with_root();

        let outside_view = host.create_view();
        let detail_view = host.create_view();
        let ctrl = VLCViewController::new(ControllerId(10), detail_view);
        assert!(!stack.push_controller(&mut host, ctrl.clone(), true, outside_view));
        assert_eq!(stack.entry_count(), 1);

        stack.replace_root_page(&mut host, None);
        assert!(!stack.push_controller(&mut host, ctrl, true, outside_view));
        assert_eq!(stack.entry_count(), 0);
    }

    #[test]
    fn overlay_page_acts_as_origin_and_dismisses_cleanly() {
        let (mut host, _win, target_view, root_view, _source, loading_overlay, mut stack) =
            setup_stack_with_root();

        let overlay_view = host.create_view();
        let overlay_btn = host.create_view();
        host.add_subview(overlay_view, overlay_btn);
        host.add_subview_positioned(
            target_view,
            overlay_view,
            WindowOrderingMode::Below,
            Some(loading_overlay),
        );

        stack.push_overlay_page(&mut host, VLCLibraryPage::new(overlay_view, false));
        assert_eq!(stack.entry_count(), 2);

        let detail_view = host.create_view();
        let ctrl = VLCViewController::new(ControllerId(3), detail_view);
        assert!(stack.push_controller(&mut host, ctrl, true, overlay_btn));
        assert!(host.is_hidden(overlay_view));
        assert_eq!(stack.original_view(), Some(overlay_view));
        assert_eq!(
            host.subviews(target_view),
            &[root_view, overlay_view, detail_view, loading_overlay]
        );

        let unrelated = host.create_view();
        assert!(!stack.dismiss_overlay_for_view(&mut host, unrelated));
        assert!(stack.dismiss_overlay_for_view(&mut host, overlay_view));
        assert_eq!(host.superview(detail_view), None);
        assert!(!host.is_hidden(overlay_view));
        assert_eq!(stack.current_page().map(|p| p.view), Some(root_view));
        assert_eq!(stack.current_controller(), None);
        assert_eq!(stack.entry_count(), 1);
    }

    #[test]
    fn dismiss_from_view_checks_origin_focus_descendant() {
        let (mut host, window, _target, root_view, source_view, _overlay, mut stack) =
            setup_stack_with_root();

        let unrelated = host.create_view();
        assert!(!stack.dismiss_from_view(&mut host, root_view));

        let detail_view = host.create_view();
        let ctrl = VLCViewController::new(ControllerId(4), detail_view);
        assert!(stack.push_controller(&mut host, ctrl, true, source_view));

        assert!(!stack.dismiss_from_view(&mut host, unrelated));
        assert_eq!(stack.entry_count(), 2);

        assert!(stack.dismiss_from_view(&mut host, root_view));
        assert_eq!(stack.entry_count(), 1);
        assert!(!host.is_hidden(root_view));
        assert_eq!(host.superview(detail_view), None);
        assert_eq!(stack.current_controller(), None);
        // `dismiss` clears focus_view without changing first responder.
        assert_eq!(host.first_responder(window), None);
    }
}
