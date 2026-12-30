//! Pure-Rust port of `modules/gui/macosx/library/media-source/VLCLibraryMediaSourceViewNavigationStack.h`
//! from `videolan/vlc` (macOS interface module).
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/media-source/VLCLibraryMediaSourceViewNavigationStack.h`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Author: Claudio Cambra <claudio.cambra@gmail.com>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (see upstream COPYING / COPYING.LIB)

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Weak};

use crate::prelude::*;

static NEXT_NODE_ID: AtomicU64 = AtomicU64::new(1);

fn allocate_node_id() -> u64 {
    NEXT_NODE_ID.fetch_add(1, Ordering::Relaxed)
}

fn lock_unpoisoned<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Classification of an `input_item_t` mirrored from VLC's `input_item_type_e`.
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

/// Pure-Rust representation of VLC's `input_item_t` metadata used by media-source
/// navigation states and path controls.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: InputItemType,
    pub local: bool,
}

impl InputItem {
    /// Creates a new `InputItem` matching `input_item_NewExt`.
    pub fn new(
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        item_type: InputItemType,
        local: bool,
    ) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration,
            item_type,
            local,
        }
    }
}

/// Safe pure-Rust representation of `input_item_node_t` / `VLCInputNode`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItemNode {
    pub node_id: u64,
    pub item: InputItem,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Creates a new node wrapping `item` with a unique node identifier.
    pub fn new(item: InputItem) -> Self {
        Self {
            node_id: allocate_node_id(),
            item,
            children: Vec::new(),
        }
    }

    /// Creates a node with an explicit identifier (useful for deterministic trees).
    pub fn with_id(node_id: u64, item: InputItem) -> Self {
        Self {
            node_id,
            item,
            children: Vec::new(),
        }
    }

    /// Appends a child node to this node.
    pub fn add_child(&mut self, child: InputItemNode) {
        self.children.push(child);
    }
}

/// Breadcrumb entry mirrored from `VLCInputNodePathControlItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcInputNodePathControlItem {
    pub name: String,
    pub mrl: String,
    pub node_id: u64,
}

impl VlcInputNodePathControlItem {
    pub fn from_node(node: &InputItemNode) -> Self {
        Self {
            name: node.item.name.clone(),
            mrl: node.item.uri.clone(),
            node_id: node.node_id,
        }
    }
}

/// Forward-declared `@class VLCMediaSourceDataSource` abstraction.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaSourceDataSource {
    pub source_id: String,
    pub node_to_display: Option<InputItemNode>,
}

impl VlcMediaSourceDataSource {
    pub fn new(source_id: impl Into<String>, node_to_display: Option<InputItemNode>) -> Self {
        Self {
            source_id: source_id.into(),
            node_to_display,
        }
    }

    pub fn set_node_to_display(&mut self, node: InputItemNode) {
        self.node_to_display = Some(node);
    }
}

/// Forward-declared `@class VLCLibraryMediaSourceViewNavigationState`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryMediaSourceViewNavigationState {
    pub current_media_source: VlcMediaSourceDataSource,
    pub current_node_displayed: InputItemNode,
    pub path_control_items: Option<Vec<VlcInputNodePathControlItem>>,
}

impl VlcLibraryMediaSourceViewNavigationState {
    /// Mirrors `-[VLCLibraryMediaSourceViewNavigationState initFromMediaSourceDataSource:]`.
    pub fn from_media_source_data_source(
        media_source_data_source: &VlcMediaSourceDataSource,
    ) -> VlcResult<Self> {
        let node = media_source_data_source
            .node_to_display
            .clone()
            .ok_or_else(|| {
                VlcError::InvalidArg("media source data source has no displayed node".to_string())
            })?;

        Ok(Self {
            current_media_source: media_source_data_source.clone(),
            current_node_displayed: node,
            path_control_items: None,
        })
    }
}

/// Forward-declared `@class VLCLibraryWindow` surface updated by the navigation stack.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcLibraryWindow {
    pub forwards_navigation_enabled: bool,
    pub backwards_navigation_enabled: bool,
    pub media_source_path_control: Vec<VlcInputNodePathControlItem>,
}

impl VlcLibraryWindow {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_path_with_input_node_path_control_items(
        &mut self,
        items: Option<Vec<VlcInputNodePathControlItem>>,
    ) {
        self.media_source_path_control = items.unwrap_or_default();
    }
}

/// Forward-declared `@class VLCMediaSourceBaseDataSource`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcMediaSourceBaseDataSource {
    pub child_data_source: Option<VlcMediaSourceDataSource>,
}

impl VlcMediaSourceBaseDataSource {
    pub fn new(child_data_source: Option<VlcMediaSourceDataSource>) -> Self {
        Self { child_data_source }
    }

    pub fn set_child_data_source(&mut self, data_source: VlcMediaSourceDataSource) {
        self.child_data_source = Some(data_source);
    }
}

/// Callback type invoked around media-source child node generation (`input_item_node_t *`).
pub type MediaSourceNodeHandler = Arc<dyn Fn(&InputItemNode) + Send + Sync>;

/// Forward-declared `@class VLCMediaSource` owning child-node generation handlers.
#[derive(Clone, Default)]
pub struct VlcMediaSource {
    pub name: String,
    pub will_start_generating_child_nodes_for_node_handler: Option<MediaSourceNodeHandler>,
    pub did_finish_generating_child_nodes_for_node_handler: Option<MediaSourceNodeHandler>,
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

/// Internal cursor tracking the active index and state in the navigation stack.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibraryMediaSourceViewNavigationCurrentStackPosition {
    pub navigation_stack_index: usize,
    pub navigation_state: VlcLibraryMediaSourceViewNavigationState,
}

impl VlcLibraryMediaSourceViewNavigationCurrentStackPosition {
    pub fn new(
        navigation_stack_index: usize,
        navigation_state: VlcLibraryMediaSourceViewNavigationState,
    ) -> Self {
        Self {
            navigation_stack_index,
            navigation_state,
        }
    }
}

#[derive(Default)]
struct NavigationStackInner {
    library_window: Option<Weak<Mutex<VlcLibraryWindow>>>,
    base_data_source: Option<Weak<Mutex<VlcMediaSourceBaseDataSource>>>,
    navigation_states: Vec<VlcLibraryMediaSourceViewNavigationState>,
    current_position: Option<VlcLibraryMediaSourceViewNavigationCurrentStackPosition>,
    affected_path_control_states: HashMap<String, usize>,
}

impl NavigationStackInner {
    fn forwards_available(&self) -> bool {
        let num_states = self.navigation_states.len();
        match &self.current_position {
            Some(pos) => num_states > 1 && pos.navigation_stack_index + 1 < num_states,
            None => false,
        }
    }

    fn backwards_available(&self) -> bool {
        let num_states = self.navigation_states.len();
        match &self.current_position {
            Some(pos) => num_states > 1 && pos.navigation_stack_index > 0,
            None => false,
        }
    }
}

/// Navigation history stack for the macOS library media-source view.
///
/// Mirrors `@interface VLCLibraryMediaSourceViewNavigationStack : NSObject` from
/// `modules/gui/macosx/library/media-source/VLCLibraryMediaSourceViewNavigationStack.h`.
#[derive(Clone, Default)]
pub struct VlcLibraryMediaSourceViewNavigationStack {
    inner: Arc<Mutex<NavigationStackInner>>,
}

impl VlcLibraryMediaSourceViewNavigationStack {
    /// Creates an empty `VlcLibraryMediaSourceViewNavigationStack`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the weak reference to the associated `VlcLibraryWindow`, if set.
    pub fn library_window(&self) -> Option<Weak<Mutex<VlcLibraryWindow>>> {
        lock_unpoisoned(&self.inner).library_window.clone()
    }

    /// Sets the weak `VlcLibraryWindow` delegate and refreshes navigation button states.
    pub fn set_library_window(&self, delegate: Option<Weak<Mutex<VlcLibraryWindow>>>) {
        {
            let mut inner = lock_unpoisoned(&self.inner);
            inner.library_window = delegate;
        }
        self.update_delegate_navigation_buttons();
    }

    /// Returns the weak reference to the associated `VlcMediaSourceBaseDataSource`, if set.
    pub fn base_data_source(&self) -> Option<Weak<Mutex<VlcMediaSourceBaseDataSource>>> {
        lock_unpoisoned(&self.inner).base_data_source.clone()
    }

    /// Sets the weak `VlcMediaSourceBaseDataSource`.
    pub fn set_base_data_source(
        &self,
        data_source: Option<Weak<Mutex<VlcMediaSourceBaseDataSource>>>,
    ) {
        lock_unpoisoned(&self.inner).base_data_source = data_source;
    }

    /// `@property (readonly) BOOL forwardsAvailable;`
    pub fn forwards_available(&self) -> bool {
        lock_unpoisoned(&self.inner).forwards_available()
    }

    /// `@property (readonly) BOOL backwardsAvailable;`
    pub fn backwards_available(&self) -> bool {
        lock_unpoisoned(&self.inner).backwards_available()
    }

    /// `- (void)backwards;`
    pub fn backwards(&self) {
        let _ = self.try_backwards();
    }

    /// Fallible variant of [`Self::backwards`] returning diagnostic errors when
    /// the window delegate is absent or backward navigation is unavailable.
    pub fn try_backwards(&self) -> VlcResult<()> {
        let state = {
            let mut inner = lock_unpoisoned(&self.inner);
            let has_window = inner
                .library_window
                .as_ref()
                .and_then(Weak::upgrade)
                .is_some();
            if !has_window {
                return Err(VlcError::NoObj);
            }
            if !inner.backwards_available() {
                return Err(VlcError::InvalidArg(
                    "backward navigation is not available".to_string(),
                ));
            }
            let current_idx = inner
                .current_position
                .as_ref()
                .map(|p| p.navigation_stack_index)
                .ok_or(VlcError::NoObj)?;
            let new_idx = current_idx - 1;
            let state = inner.navigation_states[new_idx].clone();
            inner.current_position = Some(
                VlcLibraryMediaSourceViewNavigationCurrentStackPosition::new(
                    new_idx,
                    state.clone(),
                ),
            );
            state
        };

        self.set_media_source_view_to_state(&state);
        Ok(())
    }

    /// `- (void)forwards;`
    pub fn forwards(&self) {
        let _ = self.try_forwards();
    }

    /// Fallible variant of [`Self::forwards`] returning diagnostic errors when
    /// the window delegate is absent or forward navigation is unavailable.
    pub fn try_forwards(&self) -> VlcResult<()> {
        let state = {
            let mut inner = lock_unpoisoned(&self.inner);
            let has_window = inner
                .library_window
                .as_ref()
                .and_then(Weak::upgrade)
                .is_some();
            if !has_window {
                return Err(VlcError::NoObj);
            }
            if !inner.forwards_available() {
                return Err(VlcError::InvalidArg(
                    "forward navigation is not available".to_string(),
                ));
            }
            let current_idx = inner
                .current_position
                .as_ref()
                .map(|p| p.navigation_stack_index)
                .ok_or(VlcError::NoObj)?;
            let new_idx = current_idx + 1;
            let state = inner.navigation_states[new_idx].clone();
            inner.current_position = Some(
                VlcLibraryMediaSourceViewNavigationCurrentStackPosition::new(
                    new_idx,
                    state.clone(),
                ),
            );
            state
        };

        self.set_media_source_view_to_state(&state);
        Ok(())
    }

    /// `- (void)appendCurrentLibraryState;`
    pub fn append_current_library_state(&self) {
        let _ = self.try_append_current_library_state();
    }

    /// Fallible variant of [`Self::append_current_library_state`].
    pub fn try_append_current_library_state(&self) -> VlcResult<()> {
        let (window_arc, base_ds_arc) = {
            let inner = lock_unpoisoned(&self.inner);
            let window_arc = inner
                .library_window
                .as_ref()
                .and_then(Weak::upgrade)
                .ok_or(VlcError::NoObj)?;
            let base_ds_arc = inner
                .base_data_source
                .as_ref()
                .and_then(Weak::upgrade)
                .ok_or(VlcError::NoObj)?;
            (window_arc, base_ds_arc)
        };

        let child_data_source = {
            let base_ds = lock_unpoisoned(&base_ds_arc);
            base_ds.child_data_source.clone().ok_or(VlcError::NoObj)?
        };
        let path_control_items = {
            let window = lock_unpoisoned(&window_arc);
            window.media_source_path_control.clone()
        };

        let mut navigation_state =
            VlcLibraryMediaSourceViewNavigationState::from_media_source_data_source(
                &child_data_source,
            )?;
        navigation_state.path_control_items = Some(path_control_items);

        {
            let mut inner = lock_unpoisoned(&self.inner);
            if inner.forwards_available() {
                if let Some(pos) = &inner.current_position {
                    let keep_len = pos.navigation_stack_index + 1;
                    inner.navigation_states.truncate(keep_len);
                }
            }
            let new_index = inner.navigation_states.len();
            inner.current_position = Some(
                VlcLibraryMediaSourceViewNavigationCurrentStackPosition::new(
                    new_index,
                    navigation_state.clone(),
                ),
            );
            inner.navigation_states.push(navigation_state);
        }

        self.update_delegate_navigation_buttons();
        Ok(())
    }

    /// `- (void)clear;`
    pub fn clear(&self) {
        {
            let mut inner = lock_unpoisoned(&self.inner);
            inner.navigation_states.clear();
            inner.current_position = None;
            inner.affected_path_control_states.clear();
        }
        self.update_delegate_navigation_buttons();
    }

    /// `- (void)installHandlersOnMediaSource:(VLCMediaSource *)mediaSource;`
    pub fn install_handlers_on_media_source(&self, media_source: &mut VlcMediaSource) {
        let weak_inner_will = Arc::downgrade(&self.inner);
        media_source.will_start_generating_child_nodes_for_node_handler =
            Some(Arc::new(move |node: &InputItemNode| {
                let Some(inner_arc) = weak_inner_will.upgrade() else {
                    return;
                };
                let mut inner = lock_unpoisoned(&inner_arc);
                let root_most_affected = inner
                    .navigation_states
                    .iter()
                    .position(|state| state.current_node_displayed.node_id == node.node_id);

                if let Some(root_idx) = root_most_affected {
                    let len = inner.navigation_states.len();
                    for idx in (root_idx + 1)..len {
                        let uri = inner.navigation_states[idx]
                            .current_node_displayed
                            .item
                            .uri
                            .clone();
                        inner.affected_path_control_states.insert(uri, idx);
                    }
                }
            }));

        let weak_inner_did = Arc::downgrade(&self.inner);
        media_source.did_finish_generating_child_nodes_for_node_handler =
            Some(Arc::new(move |node: &InputItemNode| {
                let Some(inner_arc) = weak_inner_did.upgrade() else {
                    return;
                };
                let mut inner = lock_unpoisoned(&inner_arc);

                for child in &node.children {
                    if let Some(state_idx) = inner
                        .affected_path_control_states
                        .remove(&child.item.uri)
                    {
                        if let Some(state) = inner.navigation_states.get_mut(state_idx) {
                            state.current_node_displayed = child.clone();
                        }
                        if let Some(pos) = inner.current_position.as_mut() {
                            if pos.navigation_stack_index == state_idx {
                                pos.navigation_state.current_node_displayed = child.clone();
                            }
                        }
                    }
                }

                // Assign orphan directory nodes for any remaining affected path control states.
                let remaining: Vec<(String, usize)> =
                    inner.affected_path_control_states.drain().collect();
                for (_uri, state_idx) in remaining {
                    if let Some(state) = inner.navigation_states.get_mut(state_idx) {
                        let prev_item = &state.current_node_displayed.item;
                        let orphan_item = InputItem::new(
                            prev_item.uri.clone(),
                            prev_item.name.clone(),
                            VLC_TICK_INVALID,
                            InputItemType::Directory,
                            true,
                        );
                        let orphan_node = InputItemNode::new(orphan_item);
                        state.current_node_displayed = orphan_node.clone();
                        if let Some(pos) = inner.current_position.as_mut() {
                            if pos.navigation_stack_index == state_idx {
                                pos.navigation_state.current_node_displayed = orphan_node;
                            }
                        }
                    }
                }
            }));
    }

    /// Returns the number of recorded navigation states.
    pub fn len(&self) -> usize {
        lock_unpoisoned(&self.inner).navigation_states.len()
    }

    /// Returns `true` if no navigation states are recorded.
    pub fn is_empty(&self) -> bool {
        lock_unpoisoned(&self.inner).navigation_states.is_empty()
    }

    /// Returns the active stack index, if any.
    pub fn current_index(&self) -> Option<usize> {
        lock_unpoisoned(&self.inner)
            .current_position
            .as_ref()
            .map(|pos| pos.navigation_stack_index)
    }

    /// Returns a snapshot of all recorded navigation states.
    pub fn states(&self) -> Vec<VlcLibraryMediaSourceViewNavigationState> {
        lock_unpoisoned(&self.inner).navigation_states.clone()
    }

    fn update_delegate_navigation_buttons(&self) {
        let (window_weak, forwards, backwards) = {
            let inner = lock_unpoisoned(&self.inner);
            (
                inner.library_window.clone(),
                inner.forwards_available(),
                inner.backwards_available(),
            )
        };
        if let Some(window_arc) = window_weak.and_then(|w| w.upgrade()) {
            let mut window = lock_unpoisoned(&window_arc);
            window.forwards_navigation_enabled = forwards;
            window.backwards_navigation_enabled = backwards;
        }
    }

    fn set_media_source_view_to_state(&self, state: &VlcLibraryMediaSourceViewNavigationState) {
        let (window_weak, base_ds_weak) = {
            let inner = lock_unpoisoned(&self.inner);
            (inner.library_window.clone(), inner.base_data_source.clone())
        };

        if let Some(base_ds_arc) = base_ds_weak.and_then(|w| w.upgrade()) {
            let mut base_ds = lock_unpoisoned(&base_ds_arc);
            let mut data_source = state.current_media_source.clone();
            data_source.set_node_to_display(state.current_node_displayed.clone());
            base_ds.set_child_data_source(data_source);
        }

        if let Some(window_arc) = window_weak.and_then(|w| w.upgrade()) {
            let mut window = lock_unpoisoned(&window_arc);
            window.set_path_with_input_node_path_control_items(state.path_control_items.clone());
        }

        self.update_delegate_navigation_buttons();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_node(id: u64, uri: &str, name: &str) -> InputItemNode {
        InputItemNode::with_id(
            id,
            InputItem::new(uri, name, VLC_TICK_INVALID, InputItemType::Directory, true),
        )
    }

    fn setup_stack_with_host() -> (
        VlcLibraryMediaSourceViewNavigationStack,
        Arc<Mutex<VlcLibraryWindow>>,
        Arc<Mutex<VlcMediaSourceBaseDataSource>>,
    ) {
        let stack = VlcLibraryMediaSourceViewNavigationStack::new();
        let window = Arc::new(Mutex::new(VlcLibraryWindow::new()));
        let base_ds = Arc::new(Mutex::new(VlcMediaSourceBaseDataSource::new(None)));
        stack.set_library_window(Some(Arc::downgrade(&window)));
        stack.set_base_data_source(Some(Arc::downgrade(&base_ds)));
        (stack, window, base_ds)
    }

    fn push_state(
        stack: &VlcLibraryMediaSourceViewNavigationStack,
        window: &Arc<Mutex<VlcLibraryWindow>>,
        base_ds: &Arc<Mutex<VlcMediaSourceBaseDataSource>>,
        node: InputItemNode,
    ) {
        {
            let mut ds = lock_unpoisoned(base_ds);
            ds.set_child_data_source(VlcMediaSourceDataSource::new("local", Some(node.clone())));
        }
        {
            let mut w = lock_unpoisoned(window);
            w.media_source_path_control
                .push(VlcInputNodePathControlItem::from_node(&node));
        }
        stack.append_current_library_state();
    }

    #[test]
    fn backwards_forwards_and_button_availability_transitions() {
        let (stack, window, base_ds) = setup_stack_with_host();
        assert!(!stack.backwards_available());
        assert!(!stack.forwards_available());
        assert!(stack.is_empty());

        let root = make_node(1, "file:///music", "Music");
        let rock = make_node(2, "file:///music/rock", "Rock");
        let live = make_node(3, "file:///music/rock/live", "Live");

        push_state(&stack, &window, &base_ds, root.clone());
        assert_eq!(stack.len(), 1);
        assert!(!stack.backwards_available());
        assert!(!stack.forwards_available());

        push_state(&stack, &window, &base_ds, rock.clone());
        push_state(&stack, &window, &base_ds, live.clone());
        assert_eq!(stack.len(), 3);
        assert_eq!(stack.current_index(), Some(2));
        assert!(stack.backwards_available());
        assert!(!stack.forwards_available());
        assert!(lock_unpoisoned(&window).backwards_navigation_enabled);
        assert!(!lock_unpoisoned(&window).forwards_navigation_enabled);

        stack.backwards();
        assert_eq!(stack.current_index(), Some(1));
        assert!(stack.backwards_available());
        assert!(stack.forwards_available());
        assert_eq!(
            lock_unpoisoned(&base_ds)
                .child_data_source
                .as_ref()
                .and_then(|d| d.node_to_display.as_ref())
                .map(|n| n.node_id),
            Some(2)
        );
        assert_eq!(lock_unpoisoned(&window).media_source_path_control.len(), 2);

        stack.forwards();
        assert_eq!(stack.current_index(), Some(2));
        assert!(!stack.forwards_available());
        assert_eq!(lock_unpoisoned(&window).media_source_path_control.len(), 3);
    }

    #[test]
    fn appending_after_backwards_truncates_forward_history_and_clear_resets() {
        let (stack, window, base_ds) = setup_stack_with_host();
        push_state(&stack, &window, &base_ds, make_node(10, "file:///a", "A"));
        push_state(&stack, &window, &base_ds, make_node(11, "file:///a/b", "B"));
        push_state(&stack, &window, &base_ds, make_node(12, "file:///a/b/c", "C"));

        stack.backwards();
        stack.backwards();
        assert_eq!(stack.current_index(), Some(0));
        assert!(stack.forwards_available());

        push_state(&stack, &window, &base_ds, make_node(13, "file:///a/d", "D"));
        assert_eq!(stack.len(), 2);
        assert_eq!(stack.current_index(), Some(1));
        assert!(!stack.forwards_available());
        assert!(stack.backwards_available());
        assert_eq!(stack.states()[1].current_node_displayed.node_id, 13);

        stack.clear();
        assert!(stack.is_empty());
        assert_eq!(stack.current_index(), None);
        assert!(!stack.backwards_available());
        assert!(!stack.forwards_available());
        assert!(!lock_unpoisoned(&window).backwards_navigation_enabled);
        assert!(!lock_unpoisoned(&window).forwards_navigation_enabled);
    }

    #[test]
    fn installed_media_source_handlers_rebind_and_orphan_affected_nodes() {
        let (stack, window, base_ds) = setup_stack_with_host();
        let root = make_node(100, "file:///root", "Root");
        let child = make_node(101, "file:///root/albums", "Albums");
        let vanished = make_node(102, "file:///root/albums/removed", "Removed");

        push_state(&stack, &window, &base_ds, root.clone());
        push_state(&stack, &window, &base_ds, child);
        push_state(&stack, &window, &base_ds, vanished);

        let mut media_source = VlcMediaSource::new("local");
        stack.install_handlers_on_media_source(&mut media_source);

        media_source.notify_will_start_generating_child_nodes(&root);

        let mut regenerated_root = make_node(100, "file:///root", "Root");
        let rebound_child = make_node(201, "file:///root/albums", "Albums");
        regenerated_root.add_child(rebound_child);

        media_source.notify_did_finish_generating_child_nodes(&regenerated_root);

        let states = stack.states();
        assert_eq!(states[1].current_node_displayed.node_id, 201);
        // Vanished child receives a freshly created orphan directory node preserving URI & name.
        assert_ne!(states[2].current_node_displayed.node_id, 102);
        assert_eq!(
            states[2].current_node_displayed.item.uri,
            "file:///root/albums/removed"
        );
        assert_eq!(
            states[2].current_node_displayed.item.item_type,
            InputItemType::Directory
        );
    }

    #[test]
    fn missing_window_or_empty_stack_guards_are_safe() {
        let stack = VlcLibraryMediaSourceViewNavigationStack::new();
        assert_eq!(stack.try_backwards(), Err(VlcError::NoObj));
        assert_eq!(stack.try_forwards(), Err(VlcError::NoObj));
        assert_eq!(stack.try_append_current_library_state(), Err(VlcError::NoObj));

        // Void methods from the header contract should safely no-op without panicking.
        stack.backwards();
        stack.forwards();
        stack.append_current_library_state();
        stack.clear();
    }
}
