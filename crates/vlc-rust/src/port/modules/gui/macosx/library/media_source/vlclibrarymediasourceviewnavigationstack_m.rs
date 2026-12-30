//! Pure-Rust port of `modules/gui/macosx/library/media-source/VLCLibraryMediaSourceViewNavigationStack.m`.
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Authors: Claudio Cambra <claudio.cambra@gmail.com>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use crate::prelude::*;

static NEXT_NODE_ID: AtomicU64 = AtomicU64::new(1);

fn next_input_node_id() -> u64 {
    NEXT_NODE_ID.fetch_add(1, Ordering::Relaxed)
}

fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Classification of a VLC input item (`input_item_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Network locality flag for `input_item_NewExt` (`ITEM_LOCAL`, `ITEM_NET`, `ITEM_NET_UNKNOWN`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemNetType {
    #[default]
    Local,
    Net,
    Unknown,
}

/// Core VLC media item (`input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: InputItemType,
    pub net_type: InputItemNetType,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Mirrors `input_item_NewExt(uri, name, duration, type, net)`.
    pub fn new_ext(
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        item_type: InputItemType,
        net_type: InputItemNetType,
    ) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration,
            item_type,
            net_type,
            meta: VlcMeta::new(),
        }
    }
}

/// Tree node wrapping an `InputItem` (`input_item_node_t`).
///
/// Each created node carries a unique `id` matching C pointer identity (`input_item_node_t * == node`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItemNode {
    id: u64,
    pub item: InputItem,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Mirrors `input_item_node_Create(p_item)`.
    pub fn new(item: InputItem) -> Self {
        Self {
            id: next_input_node_id(),
            item,
            children: Vec::new(),
        }
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn add_child(&mut self, child: InputItemNode) {
        self.children.push(child);
    }
}

/// Cocoa wrapper equivalent for `VLCInputItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputItem {
    pub mrl: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: InputItemType,
}

impl VlcInputItem {
    pub fn from_input_item(item: &InputItem) -> Self {
        Self {
            mrl: item.uri.clone(),
            name: item.name.clone(),
            duration: item.duration,
            item_type: item.item_type,
        }
    }
}

/// Cocoa wrapper equivalent for `VLCInputNode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputNode {
    pub vlc_input_item_node: InputItemNode,
    pub input_item: VlcInputItem,
}

impl VlcInputNode {
    /// Mirrors `[[VLCInputNode alloc] initWithInputNode:node]`.
    pub fn with_input_node(node: InputItemNode) -> Self {
        let input_item = VlcInputItem::from_input_item(&node.item);
        Self {
            vlc_input_item_node: node,
            input_item,
        }
    }
}

/// Breadcrumb entry equivalent for `VLCInputNodePathControlItem`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputNodePathControlItem {
    pub name: String,
    pub image_name: String,
    pub input_node: VlcInputNode,
}

impl VlcInputNodePathControlItem {
    pub fn new(
        name: impl Into<String>,
        image_name: impl Into<String>,
        input_node: VlcInputNode,
    ) -> Self {
        Self {
            name: name.into(),
            image_name: image_name.into(),
            input_node,
        }
    }
}

/// Path control widget equivalent for `VLCInputNodePathControl`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcInputNodePathControl {
    pub ordered_input_node_path_control_items: Vec<VlcInputNodePathControlItem>,
}

impl VlcInputNodePathControl {
    pub fn new() -> Self {
        Self::default()
    }

    /// Mirrors `[mediaSourcePathControl setPathWithInputNodePathControlItems:]`.
    pub fn set_path_with_input_node_path_control_items(
        &mut self,
        items: Vec<VlcInputNodePathControlItem>,
    ) {
        self.ordered_input_node_path_control_items = items;
    }
}

/// Navigation button state (`NSButton` enabled state).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct VlcNavigationButton {
    pub enabled: bool,
}

/// Window delegate surface (`VLCLibraryWindow`) required by the navigation stack.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcLibraryWindow {
    pub forwards_navigation_button: VlcNavigationButton,
    pub backwards_navigation_button: VlcNavigationButton,
    pub media_source_path_control: VlcInputNodePathControl,
}

impl VlcLibraryWindow {
    pub fn new() -> Self {
        Self::default()
    }
}

pub type ChildNodeGenerationHandler = Arc<dyn Fn(&InputItemNode) + Send + Sync>;

/// Media source event emitter equivalent for `VLCMediaSource`.
#[derive(Clone, Default)]
pub struct VlcMediaSource {
    pub name: String,
    pub will_start_generating_child_nodes_for_node_handler: Option<ChildNodeGenerationHandler>,
    pub did_finish_generating_child_nodes_for_node_handler: Option<ChildNodeGenerationHandler>,
}

impl VlcMediaSource {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            will_start_generating_child_nodes_for_node_handler: None,
            did_finish_generating_child_nodes_for_node_handler: None,
        }
    }

    pub fn notify_will_start_generating_child_nodes(&self, node: &InputItemNode) {
        if let Some(handler) = &self.will_start_generating_child_nodes_for_node_handler {
            handler(node);
        }
    }

    pub fn notify_did_finish_generating_child_nodes(&self, node: &InputItemNode) {
        if let Some(handler) = &self.did_finish_generating_child_nodes_for_node_handler {
            handler(node);
        }
    }
}

/// Child data source equivalent for `VLCMediaSourceDataSource`.
#[derive(Clone, Default)]
pub struct VlcMediaSourceDataSource {
    pub displayed_media_source: Option<Arc<Mutex<VlcMediaSource>>>,
    pub node_to_display: Option<VlcInputNode>,
}

impl VlcMediaSourceDataSource {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_node_to_display(&mut self, node: Option<VlcInputNode>) {
        self.node_to_display = node;
    }
}

/// Base data source equivalent for `VLCMediaSourceBaseDataSource`.
#[derive(Clone, Default)]
pub struct VlcMediaSourceBaseDataSource {
    pub child_data_source: Option<Arc<Mutex<VlcMediaSourceDataSource>>>,
}

impl VlcMediaSourceBaseDataSource {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_child_data_source(
        &mut self,
        data_source: Option<Arc<Mutex<VlcMediaSourceDataSource>>>,
    ) {
        self.child_data_source = data_source;
    }
}

/// Snapshot of a media-source view state (`VLCLibraryMediaSourceViewNavigationState`).
#[derive(Clone, Default)]
pub struct VlcLibraryMediaSourceViewNavigationState {
    pub current_media_source: Option<Arc<Mutex<VlcMediaSourceDataSource>>>,
    pub current_node_displayed: Option<VlcInputNode>,
    pub path_control_items: Vec<VlcInputNodePathControlItem>,
}

impl VlcLibraryMediaSourceViewNavigationState {
    /// Mirrors `[[VLCLibraryMediaSourceViewNavigationState alloc] initFromMediaSourceDataSource:]`.
    pub fn from_media_source_data_source(
        media_source_data_source: Option<Arc<Mutex<VlcMediaSourceDataSource>>>,
    ) -> Self {
        let current_node_displayed = media_source_data_source
            .as_ref()
            .and_then(|ds| lock_unpoisoned(ds).node_to_display.clone());

        Self {
            current_media_source: media_source_data_source,
            current_node_displayed,
            path_control_items: Vec::new(),
        }
    }
}

/// Current stack cursor (`VLCLibraryMediaSourceViewNavigationCurrentStackPosition`).
#[derive(Clone)]
pub struct VlcLibraryMediaSourceViewNavigationCurrentStackPosition {
    pub navigation_stack_index: usize,
    pub navigation_state: Arc<Mutex<VlcLibraryMediaSourceViewNavigationState>>,
}

impl VlcLibraryMediaSourceViewNavigationCurrentStackPosition {
    /// Mirrors `initWithStackIndex:andState:`.
    pub fn new(
        index: usize,
        state: Arc<Mutex<VlcLibraryMediaSourceViewNavigationState>>,
    ) -> Self {
        Self {
            navigation_stack_index: index,
            navigation_state: state,
        }
    }
}

#[derive(Default)]
struct NavigationStackInner {
    library_window: Option<Arc<Mutex<VlcLibraryWindow>>>,
    base_data_source: Option<Arc<Mutex<VlcMediaSourceBaseDataSource>>>,
    navigation_states: Vec<Arc<Mutex<VlcLibraryMediaSourceViewNavigationState>>>,
    current_position: Option<VlcLibraryMediaSourceViewNavigationCurrentStackPosition>,
    affected_path_control_states:
        HashMap<String, Arc<Mutex<VlcLibraryMediaSourceViewNavigationState>>>,
}

impl NavigationStackInner {
    fn forwards_available(&self) -> bool {
        let num_navigation_states = self.navigation_states.len();
        match &self.current_position {
            Some(pos) => {
                num_navigation_states > 1
                    && pos.navigation_stack_index < num_navigation_states - 1
            }
            None => false,
        }
    }

    fn backwards_available(&self) -> bool {
        match &self.current_position {
            Some(pos) => pos.navigation_stack_index > 0 && self.navigation_states.len() > 1,
            None => false,
        }
    }
}

fn apply_navigation_button_state(
    library_window: Option<&Arc<Mutex<VlcLibraryWindow>>>,
    forwards_enabled: bool,
    backwards_enabled: bool,
) {
    if let Some(window) = library_window {
        let mut guard = lock_unpoisoned(window);
        guard.forwards_navigation_button.enabled = forwards_enabled;
        guard.backwards_navigation_button.enabled = backwards_enabled;
    }
}

fn apply_media_source_view_state(
    base_data_source: Option<&Arc<Mutex<VlcMediaSourceBaseDataSource>>>,
    library_window: Option<&Arc<Mutex<VlcLibraryWindow>>>,
    state: &Arc<Mutex<VlcLibraryMediaSourceViewNavigationState>>,
    forwards_enabled: bool,
    backwards_enabled: bool,
) {
    let (current_media_source, current_node_displayed, path_control_items) = {
        let guard = lock_unpoisoned(state);
        (
            guard.current_media_source.clone(),
            guard.current_node_displayed.clone(),
            guard.path_control_items.clone(),
        )
    };

    if let Some(base_ds) = base_data_source {
        let child_ds = {
            let mut base_guard = lock_unpoisoned(base_ds);
            base_guard.set_child_data_source(current_media_source);
            base_guard.child_data_source.clone()
        };
        if let Some(child) = child_ds {
            let mut child_guard = lock_unpoisoned(&child);
            child_guard.set_node_to_display(current_node_displayed);
        }
    }

    if let Some(window) = library_window {
        let mut win_guard = lock_unpoisoned(window);
        win_guard
            .media_source_path_control
            .set_path_with_input_node_path_control_items(path_control_items);
        win_guard.forwards_navigation_button.enabled = forwards_enabled;
        win_guard.backwards_navigation_button.enabled = backwards_enabled;
    }
}

/// Forward/backward navigation stack for macOS library media sources
/// (`VLCLibraryMediaSourceViewNavigationStack`).
#[derive(Clone, Default)]
pub struct VlcLibraryMediaSourceViewNavigationStack {
    inner: Arc<Mutex<NavigationStackInner>>,
}

impl VlcLibraryMediaSourceViewNavigationStack {
    /// Creates an empty navigation stack (`init`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the `libraryWindow` delegate and refreshes navigation button states.
    pub fn set_library_window(&self, delegate: Option<Arc<Mutex<VlcLibraryWindow>>>) {
        let (window, fwd, bwd) = {
            let mut inner = lock_unpoisoned(&self.inner);
            inner.library_window = delegate;
            (
                inner.library_window.clone(),
                inner.forwards_available(),
                inner.backwards_available(),
            )
        };
        apply_navigation_button_state(window.as_ref(), fwd, bwd);
    }

    pub fn library_window(&self) -> Option<Arc<Mutex<VlcLibraryWindow>>> {
        lock_unpoisoned(&self.inner).library_window.clone()
    }

    pub fn set_base_data_source(
        &self,
        base_data_source: Option<Arc<Mutex<VlcMediaSourceBaseDataSource>>>,
    ) {
        lock_unpoisoned(&self.inner).base_data_source = base_data_source;
    }

    pub fn base_data_source(&self) -> Option<Arc<Mutex<VlcMediaSourceBaseDataSource>>> {
        lock_unpoisoned(&self.inner).base_data_source.clone()
    }

    /// Installs child-node generation lifecycle handlers onto `media_source`
    /// (`installHandlersOnMediaSource:`).
    pub fn install_handlers_on_media_source(&self, media_source: &mut VlcMediaSource) {
        let weak_will: Weak<Mutex<NavigationStackInner>> = Arc::downgrade(&self.inner);
        media_source.will_start_generating_child_nodes_for_node_handler =
            Some(Arc::new(move |node: &InputItemNode| {
                let Some(inner_arc) = weak_will.upgrade() else {
                    return;
                };
                let mut inner = lock_unpoisoned(&inner_arc);

                let root_most_affected_state = inner.navigation_states.iter().position(|obj| {
                    let guard = lock_unpoisoned(obj);
                    guard
                        .current_node_displayed
                        .as_ref()
                        .is_some_and(|n| n.vlc_input_item_node.id() == node.id())
                });

                if let Some(root_idx) = root_most_affected_state {
                    let states_to_mark: Vec<Arc<Mutex<VlcLibraryMediaSourceViewNavigationState>>> =
                        inner.navigation_states[root_idx + 1..].to_vec();
                    for state_arc in states_to_mark {
                        let mrl = {
                            let guard = lock_unpoisoned(&state_arc);
                            guard
                                .current_node_displayed
                                .as_ref()
                                .map(|n| n.input_item.mrl.clone())
                        };
                        if let Some(url) = mrl.filter(|s| !s.is_empty()) {
                            inner.affected_path_control_states.insert(url, state_arc);
                        }
                    }
                }
            }));

        let weak_did: Weak<Mutex<NavigationStackInner>> = Arc::downgrade(&self.inner);
        media_source.did_finish_generating_child_nodes_for_node_handler =
            Some(Arc::new(move |node: &InputItemNode| {
                let Some(inner_arc) = weak_did.upgrade() else {
                    return;
                };
                let mut inner = lock_unpoisoned(&inner_arc);

                for child_node in &node.children {
                    let url = &child_node.item.uri;
                    if let Some(affected_state) = inner.affected_path_control_states.remove(url) {
                        let mut guard = lock_unpoisoned(&affected_state);
                        guard.current_node_displayed =
                            Some(VlcInputNode::with_input_node(child_node.clone()));
                    }
                }

                // Give orphan input nodes for remaining affected path control nodes.
                let remaining: Vec<Arc<Mutex<VlcLibraryMediaSourceViewNavigationState>>> = inner
                    .affected_path_control_states
                    .drain()
                    .map(|(_, state)| state)
                    .collect();

                for state_arc in remaining {
                    let mut guard = lock_unpoisoned(&state_arc);
                    let Some(displayed) = guard.current_node_displayed.as_ref() else {
                        continue;
                    };
                    let url_input_item = InputItem::new_ext(
                        displayed.input_item.mrl.clone(),
                        displayed.input_item.name.clone(),
                        0,
                        InputItemType::Directory,
                        InputItemNetType::Local,
                    );
                    let url_node = InputItemNode::new(url_input_item);
                    guard.current_node_displayed = Some(VlcInputNode::with_input_node(url_node));
                }
            }));
    }

    pub fn forwards_available(&self) -> bool {
        lock_unpoisoned(&self.inner).forwards_available()
    }

    pub fn backwards_available(&self) -> bool {
        lock_unpoisoned(&self.inner).backwards_available()
    }

    /// Advances one entry forward in the navigation stack (`forwards`).
    pub fn forwards(&self) {
        let _ = self.try_forwards();
    }

    /// Advances one entry forward, returning the new stack index or an error if unavailable.
    pub fn try_forwards(&self) -> VlcResult<usize> {
        let (base_ds, window, state, new_index, fwd, bwd) = {
            let mut inner = lock_unpoisoned(&self.inner);
            if inner.library_window.is_none() {
                return Err(VlcError::NoObj);
            }
            if !inner.forwards_available() {
                return Err(VlcError::Eof);
            }

            let cur_index = inner
                .current_position
                .as_ref()
                .map(|p| p.navigation_stack_index)
                .ok_or(VlcError::NoObj)?;
            let new_position_index = cur_index + 1;
            let state = Arc::clone(&inner.navigation_states[new_position_index]);
            inner.current_position = Some(
                VlcLibraryMediaSourceViewNavigationCurrentStackPosition::new(
                    new_position_index,
                    Arc::clone(&state),
                ),
            );

            (
                inner.base_data_source.clone(),
                inner.library_window.clone(),
                state,
                new_position_index,
                inner.forwards_available(),
                inner.backwards_available(),
            )
        };

        apply_media_source_view_state(base_ds.as_ref(), window.as_ref(), &state, fwd, bwd);
        Ok(new_index)
    }

    /// Moves one entry backward in the navigation stack (`backwards`).
    pub fn backwards(&self) {
        let _ = self.try_backwards();
    }

    /// Moves one entry backward, returning the new stack index or an error if unavailable.
    pub fn try_backwards(&self) -> VlcResult<usize> {
        let (base_ds, window, state, new_index, fwd, bwd) = {
            let mut inner = lock_unpoisoned(&self.inner);
            if inner.library_window.is_none() {
                return Err(VlcError::NoObj);
            }
            if !inner.backwards_available() {
                return Err(VlcError::Eof);
            }

            let cur_index = inner
                .current_position
                .as_ref()
                .map(|p| p.navigation_stack_index)
                .ok_or(VlcError::NoObj)?;
            let new_position_index = cur_index - 1;
            let state = Arc::clone(&inner.navigation_states[new_position_index]);
            inner.current_position = Some(
                VlcLibraryMediaSourceViewNavigationCurrentStackPosition::new(
                    new_position_index,
                    Arc::clone(&state),
                ),
            );

            (
                inner.base_data_source.clone(),
                inner.library_window.clone(),
                state,
                new_position_index,
                inner.forwards_available(),
                inner.backwards_available(),
            )
        };

        apply_media_source_view_state(base_ds.as_ref(), window.as_ref(), &state, fwd, bwd);
        Ok(new_index)
    }

    /// Captures the current library view state onto the stack, truncating any forward branch
    /// (`appendCurrentLibraryState`).
    pub fn append_current_library_state(&self) {
        let (window, base_ds) = {
            let inner = lock_unpoisoned(&self.inner);
            let Some(window) = inner.library_window.clone() else {
                return;
            };
            (window, inner.base_data_source.clone())
        };

        let child_data_source = base_ds
            .as_ref()
            .and_then(|base| lock_unpoisoned(base).child_data_source.clone());
        let path_control_items = lock_unpoisoned(&window)
            .media_source_path_control
            .ordered_input_node_path_control_items
            .clone();

        let mut navigation_state =
            VlcLibraryMediaSourceViewNavigationState::from_media_source_data_source(
                child_data_source,
            );
        navigation_state.path_control_items = path_control_items;
        let state_arc = Arc::new(Mutex::new(navigation_state));

        let (window_after, fwd, bwd) = {
            let mut inner = lock_unpoisoned(&self.inner);
            if inner.library_window.is_none() {
                return;
            }

            if inner.forwards_available() {
                if let Some(pos) = &inner.current_position {
                    let first_index_to_remove = pos.navigation_stack_index + 1;
                    inner.navigation_states.truncate(first_index_to_remove);
                }
            }

            let new_index = inner.navigation_states.len();
            inner.current_position = Some(
                VlcLibraryMediaSourceViewNavigationCurrentStackPosition::new(
                    new_index,
                    Arc::clone(&state_arc),
                ),
            );
            inner.navigation_states.push(state_arc);

            (
                inner.library_window.clone(),
                inner.forwards_available(),
                inner.backwards_available(),
            )
        };

        apply_navigation_button_state(window_after.as_ref(), fwd, bwd);
    }

    /// Synchronizes delegate navigation buttons with current availability
    /// (`updateDelegateNavigationButtons`).
    pub fn update_delegate_navigation_buttons(&self) {
        let (window, fwd, bwd) = {
            let inner = lock_unpoisoned(&self.inner);
            if inner.library_window.is_none() {
                return;
            }
            (
                inner.library_window.clone(),
                inner.forwards_available(),
                inner.backwards_available(),
            )
        };
        apply_navigation_button_state(window.as_ref(), fwd, bwd);
    }

    /// Restores the media source view to `state` (`setMediaSourceViewToState:`).
    pub fn set_media_source_view_to_state(
        &self,
        state: &Arc<Mutex<VlcLibraryMediaSourceViewNavigationState>>,
    ) {
        let (base_ds, window, fwd, bwd) = {
            let inner = lock_unpoisoned(&self.inner);
            (
                inner.base_data_source.clone(),
                inner.library_window.clone(),
                inner.forwards_available(),
                inner.backwards_available(),
            )
        };
        apply_media_source_view_state(base_ds.as_ref(), window.as_ref(), state, fwd, bwd);
    }

    /// Resets the navigation stack and updates delegate buttons (`clear`).
    pub fn clear(&self) {
        let (window, fwd, bwd) = {
            let mut inner = lock_unpoisoned(&self.inner);
            inner.navigation_states.clear();
            inner.current_position = None;
            (
                inner.library_window.clone(),
                inner.forwards_available(),
                inner.backwards_available(),
            )
        };
        apply_navigation_button_state(window.as_ref(), fwd, bwd);
    }

    pub fn stack_len(&self) -> usize {
        lock_unpoisoned(&self.inner).navigation_states.len()
    }

    pub fn current_index(&self) -> Option<usize> {
        lock_unpoisoned(&self.inner)
            .current_position
            .as_ref()
            .map(|p| p.navigation_stack_index)
    }

    pub fn affected_path_control_count(&self) -> usize {
        lock_unpoisoned(&self.inner).affected_path_control_states.len()
    }

    pub fn state_at(
        &self,
        index: usize,
    ) -> Option<Arc<Mutex<VlcLibraryMediaSourceViewNavigationState>>> {
        lock_unpoisoned(&self.inner)
            .navigation_states
            .get(index)
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_node(uri: &str, name: &str) -> InputItemNode {
        InputItemNode::new(InputItem::new_ext(
            uri,
            name,
            0,
            InputItemType::Directory,
            InputItemNetType::Local,
        ))
    }

    fn setup_stack_with_window() -> (
        VlcLibraryMediaSourceViewNavigationStack,
        Arc<Mutex<VlcLibraryWindow>>,
        Arc<Mutex<VlcMediaSourceBaseDataSource>>,
        Arc<Mutex<VlcMediaSourceDataSource>>,
    ) {
        let stack = VlcLibraryMediaSourceViewNavigationStack::new();
        let window = Arc::new(Mutex::new(VlcLibraryWindow::new()));
        let child_ds = Arc::new(Mutex::new(VlcMediaSourceDataSource::new()));
        let base_ds = Arc::new(Mutex::new(VlcMediaSourceBaseDataSource {
            child_data_source: Some(Arc::clone(&child_ds)),
        }));

        stack.set_library_window(Some(Arc::clone(&window)));
        stack.set_base_data_source(Some(Arc::clone(&base_ds)));
        (stack, window, base_ds, child_ds)
    }

    fn push_folder_state(
        stack: &VlcLibraryMediaSourceViewNavigationStack,
        window: &Arc<Mutex<VlcLibraryWindow>>,
        child_ds: &Arc<Mutex<VlcMediaSourceDataSource>>,
        node: InputItemNode,
        breadcrumb_names: &[&str],
    ) {
        let vlc_node = VlcInputNode::with_input_node(node);
        lock_unpoisoned(child_ds).set_node_to_display(Some(vlc_node.clone()));
        let items = breadcrumb_names
            .iter()
            .map(|name| VlcInputNodePathControlItem::new(*name, "folder", vlc_node.clone()))
            .collect();
        lock_unpoisoned(window)
            .media_source_path_control
            .set_path_with_input_node_path_control_items(items);
        stack.append_current_library_state();
    }

    #[test]
    fn test_empty_and_single_state_availability() {
        let (stack, window, _, child_ds) = setup_stack_with_window();

        assert!(!stack.forwards_available());
        assert!(!stack.backwards_available());
        assert_eq!(stack.stack_len(), 0);
        assert_eq!(stack.current_index(), None);

        push_folder_state(&stack, &window, &child_ds, make_node("file:///root", "Root"), &["Root"]);

        assert_eq!(stack.stack_len(), 1);
        assert_eq!(stack.current_index(), Some(0));
        assert!(!stack.forwards_available());
        assert!(!stack.backwards_available());
        let win = lock_unpoisoned(&window);
        assert!(!win.forwards_navigation_button.enabled);
        assert!(!win.backwards_navigation_button.enabled);
    }

    #[test]
    fn test_backwards_forwards_branch_truncation_and_clear() {
        let (stack, window, _, child_ds) = setup_stack_with_window();

        let n1 = make_node("file:///a", "A");
        let n2 = make_node("file:///a/b", "B");
        let n3 = make_node("file:///a/b/c", "C");
        let n4 = make_node("file:///a/b/d", "D");

        push_folder_state(&stack, &window, &child_ds, n1, &["A"]);
        push_folder_state(&stack, &window, &child_ds, n2, &["A", "B"]);
        push_folder_state(&stack, &window, &child_ds, n3, &["A", "B", "C"]);

        assert_eq!(stack.current_index(), Some(2));
        assert!(stack.backwards_available());
        assert!(!stack.forwards_available());

        stack.backwards();
        assert_eq!(stack.current_index(), Some(1));
        assert!(stack.backwards_available());
        assert!(stack.forwards_available());
        assert_eq!(
            lock_unpoisoned(&child_ds)
                .node_to_display
                .as_ref()
                .map(|n| n.input_item.mrl.as_str()),
            Some("file:///a/b")
        );
        assert_eq!(
            lock_unpoisoned(&window)
                .media_source_path_control
                .ordered_input_node_path_control_items
                .len(),
            2
        );

        stack.backwards();
        assert_eq!(stack.current_index(), Some(0));
        assert!(!stack.backwards_available());
        assert!(stack.forwards_available());

        stack.forwards();
        assert_eq!(stack.current_index(), Some(1));

        // Appending from middle of history truncates the forward branch ("C").
        push_folder_state(&stack, &window, &child_ds, n4, &["A", "B", "D"]);
        assert_eq!(stack.stack_len(), 3);
        assert_eq!(stack.current_index(), Some(2));
        assert!(!stack.forwards_available());
        assert!(stack.backwards_available());

        stack.clear();
        assert_eq!(stack.stack_len(), 0);
        assert_eq!(stack.current_index(), None);
        assert!(!stack.forwards_available());
        assert!(!stack.backwards_available());
        let win = lock_unpoisoned(&window);
        assert!(!win.forwards_navigation_button.enabled);
        assert!(!win.backwards_navigation_button.enabled);
    }

    #[test]
    fn test_media_source_handlers_refresh_and_orphan_states() {
        let (stack, window, _, child_ds) = setup_stack_with_window();

        let root = make_node("file:///root", "Root");
        let music = make_node("file:///root/music", "Music");
        let videos = make_node("file:///root/videos", "Videos");
        let old_videos_id = videos.id();

        push_folder_state(&stack, &window, &child_ds, root.clone(), &["Root"]);
        push_folder_state(&stack, &window, &child_ds, music, &["Root", "Music"]);
        push_folder_state(&stack, &window, &child_ds, videos, &["Root", "Music", "Videos"]);

        let mut media_source = VlcMediaSource::new("Local");
        stack.install_handlers_on_media_source(&mut media_source);

        media_source.notify_will_start_generating_child_nodes(&root);
        assert_eq!(stack.affected_path_control_count(), 2);

        let mut regenerated_root = make_node("file:///root", "Root");
        let regenerated_music = make_node("file:///root/music", "Music");
        let regenerated_music_id = regenerated_music.id();
        regenerated_root.add_child(regenerated_music);

        media_source.notify_did_finish_generating_child_nodes(&regenerated_root);
        assert_eq!(stack.affected_path_control_count(), 0);

        let music_state = stack.state_at(1).expect("music state missing");
        let music_displayed = lock_unpoisoned(&music_state)
            .current_node_displayed
            .clone()
            .expect("music displayed node missing");
        assert_eq!(music_displayed.vlc_input_item_node.id(), regenerated_music_id);

        let videos_state = stack.state_at(2).expect("videos state missing");
        let videos_displayed = lock_unpoisoned(&videos_state)
            .current_node_displayed
            .clone()
            .expect("orphan videos node missing");
        assert_ne!(videos_displayed.vlc_input_item_node.id(), old_videos_id);
        assert_eq!(videos_displayed.input_item.mrl, "file:///root/videos");
        assert_eq!(videos_displayed.input_item.name, "Videos");
        assert_eq!(videos_displayed.input_item.item_type, InputItemType::Directory);
    }

    #[test]
    fn test_operations_without_library_window_are_noops() {
        let stack = VlcLibraryMediaSourceViewNavigationStack::new();
        stack.append_current_library_state();
        assert_eq!(stack.stack_len(), 0);
        assert_eq!(stack.try_forwards(), Err(VlcError::NoObj));
        assert_eq!(stack.try_backwards(), Err(VlcError::NoObj));
    }
}
