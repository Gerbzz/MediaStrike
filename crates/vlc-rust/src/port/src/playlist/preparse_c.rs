//! Pure-Rust port of `videolan/vlc` `src/playlist/preparse.c`.
//!
//! Upstream provenance:
//! - Source: `src/playlist/preparse.c` (and accompanying internal contracts from
//!   `src/playlist/preparse.h`, `src/playlist/playlist.h`, `src/playlist/item.h`,
//!   `src/playlist/content.h`, `src/playlist/notify.h`, `include/vlc_playlist.h`,
//!   `include/vlc_preparser.h`, and `include/vlc_input_item.h`).
//! - Copyright (C) 2018 VLC authors and VideoLAN.
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::sync::{Arc, Mutex, MutexGuard, Weak};

use crate::prelude::*;

/// Preparser type flag: parse media metadata and subitems (`VLC_PREPARSER_TYPE_PARSE`).
pub const VLC_PREPARSER_TYPE_PARSE: u32 = 0x01;
/// Preparser type flag: fetch metadata from local sources (`VLC_PREPARSER_TYPE_FETCHMETA_LOCAL`).
pub const VLC_PREPARSER_TYPE_FETCHMETA_LOCAL: u32 = 0x02;
/// Preparser type flag: fetch metadata from network sources (`VLC_PREPARSER_TYPE_FETCHMETA_NET`).
pub const VLC_PREPARSER_TYPE_FETCHMETA_NET: u32 = 0x04;
/// Preparser type flag: generate thumbnail (`VLC_PREPARSER_TYPE_THUMBNAIL`).
pub const VLC_PREPARSER_TYPE_THUMBNAIL: u32 = 0x08;
/// Preparser type flag: export thumbnail to files (`VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES`).
pub const VLC_PREPARSER_TYPE_THUMBNAIL_TO_FILES: u32 = 0x10;
/// Combined local and network metadata fetching (`VLC_PREPARSER_TYPE_FETCHMETA_ALL`).
pub const VLC_PREPARSER_TYPE_FETCHMETA_ALL: u32 =
    VLC_PREPARSER_TYPE_FETCHMETA_LOCAL | VLC_PREPARSER_TYPE_FETCHMETA_NET;

/// Preparser option: allow user interaction (`VLC_PREPARSER_OPTION_INTERACT`).
pub const VLC_PREPARSER_OPTION_INTERACT: u32 = 0x1000;
/// Preparser option: parse subitems (`VLC_PREPARSER_OPTION_SUBITEMS`).
pub const VLC_PREPARSER_OPTION_SUBITEMS: u32 = 0x2000;

/// Preparsing depth (`enum vlc_playlist_preparsing`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPlaylistPreparsing {
    /// Don't parse anything (`VLC_PLAYLIST_PREPARSING_DISABLED`).
    #[default]
    Disabled,
    /// Auto parse items but don't auto-parse subitems (`VLC_PLAYLIST_PREPARSING_ENABLED`).
    Enabled,
    /// Auto parse subitems of items (1 level depth) (`VLC_PLAYLIST_PREPARSING_COLLAPSE`).
    Collapse,
    /// Auto parse all subitems recursively (`VLC_PLAYLIST_PREPARSING_RECURSIVE`).
    Recursive,
}

/// Input item media type (`enum input_item_type_e`).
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

/// Minimal pure-Rust representation of `input_item_t` required for playlist preparsing.
#[derive(Debug, Clone, PartialEq)]
pub struct InputItem {
    pub name: String,
    pub uri: String,
    pub item_type: InputItemType,
    pub is_net: bool,
    pub preparsed: bool,
    pub duration: VlcTick,
    pub meta: VlcMeta,
}

impl InputItem {
    /// Create a new input item handle.
    pub fn new(
        name: impl Into<String>,
        uri: impl Into<String>,
        item_type: InputItemType,
        is_net: bool,
    ) -> InputItemHandle {
        Arc::new(Mutex::new(Self {
            name: name.into(),
            uri: uri.into(),
            item_type,
            is_net,
            preparsed: false,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }))
    }

    /// Returns whether the item has already been preparsed (`input_item_IsPreparsed`).
    pub fn is_preparsed(&self) -> bool {
        self.preparsed
    }

    /// Returns `(type, is_net)` (`input_item_GetType`).
    pub fn get_type(&self) -> (InputItemType, bool) {
        (self.item_type, self.is_net)
    }
}

/// Shared reference-counted handle to an `InputItem` (analogous to `input_item_t *`).
pub type InputItemHandle = Arc<Mutex<InputItem>>;

/// Hierarchical tree node of input items (`struct input_item_node_t`).
#[derive(Debug, Clone)]
pub struct InputItemNode {
    pub item: InputItemHandle,
    pub children: Vec<InputItemNode>,
}

impl InputItemNode {
    /// Create a root/child node for `item` (`input_item_node_Create`).
    pub fn new(item: InputItemHandle) -> Self {
        Self {
            item,
            children: Vec::new(),
        }
    }

    /// Append a new child node wrapping `item` (`input_item_node_AppendItem`).
    pub fn append_item(&mut self, item: InputItemHandle) -> &mut InputItemNode {
        self.children.push(InputItemNode::new(item));
        let idx = self.children.len() - 1;
        &mut self.children[idx]
    }

    /// Append an existing child node (`input_item_node_AppendNode`).
    pub fn append_node(&mut self, child: InputItemNode) {
        self.children.push(child);
    }
}

/// Callback signature invoked when a parse request completes or is cancelled.
pub type PreparserEndedFn = Arc<dyn Fn(&Arc<Mutex<VlcPreparserReq>>, VlcResult<()>) + Send + Sync>;

/// Callback signature invoked when a preparser discovers a subitem tree.
pub type PreparserSubtreeAddedFn =
    Arc<dyn Fn(&Arc<Mutex<VlcPreparserReq>>, InputItemNode) + Send + Sync>;

/// Preparser callback bundle (`struct vlc_preparser_cbs`).
#[derive(Clone)]
pub struct VlcPreparserCallbacks {
    pub on_ended: PreparserEndedFn,
    pub on_subtree_added: Option<PreparserSubtreeAddedFn>,
}

/// Preparser request handle (`vlc_preparser_req`).
#[derive(Clone)]
pub struct VlcPreparserReq {
    pub id: u64,
    pub item: InputItemHandle,
    pub options: u32,
    pub cancelled: bool,
    pub callbacks: VlcPreparserCallbacks,
}

impl VlcPreparserReq {
    /// Retrieve the target input item (`vlc_preparser_req_GetItem`).
    pub fn get_item(&self) -> &InputItemHandle {
        &self.item
    }
}

/// Backend interface for asynchronous/pluggable media preparsing (`vlc_preparser_t`).
pub trait VlcPreparserBackend {
    /// Create a new parse request (`vlc_preparser_req_NewParse`).
    fn new_parse(
        &self,
        item: InputItemHandle,
        options: u32,
        callbacks: VlcPreparserCallbacks,
    ) -> Option<Arc<Mutex<VlcPreparserReq>>>;

    /// Submit a parse request (`vlc_preparser_Submit`).
    fn submit(&self, req: &Arc<Mutex<VlcPreparserReq>>) -> VlcResult<()>;

    /// Cancel a specific request, or all pending requests if `req` is `None` (`vlc_preparser_Cancel`).
    fn cancel(&self, req: Option<&Arc<Mutex<VlcPreparserReq>>>);

    /// Release a request handle (`vlc_preparser_req_Release`).
    fn release(&self, _req: Arc<Mutex<VlcPreparserReq>>) {}
}

/// Playlist entry (`struct vlc_playlist_item`).
#[derive(Clone)]
pub struct VlcPlaylistItem {
    pub media: InputItemHandle,
    pub id: u64,
    pub preparser_req: Option<Arc<Mutex<VlcPreparserReq>>>,
}

impl VlcPlaylistItem {
    /// Create a new playlist item (`vlc_playlist_item_New`).
    pub fn new(media: InputItemHandle, id: u64) -> Self {
        Self {
            media,
            id,
            preparser_req: None,
        }
    }
}

/// Listener callbacks notified when playlist items change (`struct vlc_playlist_callbacks`).
pub trait VlcPlaylistListener {
    fn on_items_added(&self, _index: usize, _items: &[VlcPlaylistItem]) {}
    fn on_items_removed(&self, _index: usize, _count: usize) {}
    fn on_items_updated(&self, _index: usize, _items: &[VlcPlaylistItem]) {}
}

/// Lock-protected state of `VlcPlaylist` (`struct vlc_playlist`).
pub struct VlcPlaylistState {
    pub parser: Option<Arc<dyn VlcPreparserBackend + Send + Sync>>,
    pub recursive: VlcPlaylistPreparsing,
    pub items: Vec<VlcPlaylistItem>,
    pub listeners: Vec<Arc<dyn VlcPlaylistListener + Send + Sync>>,
    pub idgen: u64,
}

impl VlcPlaylistState {
    /// Find the index of `media` by identity (`vlc_playlist_IndexOfMedia`).
    pub fn index_of_media(&self, media: &InputItemHandle) -> Option<usize> {
        self.items
            .iter()
            .position(|item| Arc::ptr_eq(&item.media, media))
    }

    /// Notify registered listeners of inserted items (`vlc_playlist_Notify(..., on_items_added, ...)`).
    pub fn notify_items_added(&self, index: usize, count: usize) {
        let slice = &self.items[index..index + count];
        for listener in &self.listeners {
            listener.on_items_added(index, slice);
        }
    }

    /// Notify registered listeners of removed items (`vlc_playlist_Notify(..., on_items_removed, ...)`).
    pub fn notify_items_removed(&self, index: usize, count: usize) {
        for listener in &self.listeners {
            listener.on_items_removed(index, count);
        }
    }

    /// Notify registered listeners of updated items (`vlc_playlist_Notify(..., on_items_updated, ...)`).
    pub fn notify_items_updated(&self, index: usize, count: usize) {
        let slice = &self.items[index..index + count];
        for listener in &self.listeners {
            listener.on_items_updated(index, slice);
        }
    }
}

/// Thread-safe VLC playlist container (`vlc_playlist_t`).
pub struct VlcPlaylist {
    inner: Mutex<VlcPlaylistState>,
}

impl VlcPlaylist {
    /// Construct a new playlist (`vlc_playlist_New`).
    pub fn new(
        parser: Option<Arc<dyn VlcPreparserBackend + Send + Sync>>,
        recursive: VlcPlaylistPreparsing,
    ) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(VlcPlaylistState {
                parser,
                recursive,
                items: Vec::new(),
                listeners: Vec::new(),
                idgen: 0,
            }),
        })
    }

    /// Acquire the playlist lock (`vlc_playlist_Lock`).
    pub fn lock(&self) -> MutexGuard<'_, VlcPlaylistState> {
        self.inner.lock().expect("playlist mutex poisoned")
    }
}

/// Recursively collect child media handles in pre-order (`vlc_playlist_CollectChildren`).
///
/// Requires the playlist lock to be held (`state: &VlcPlaylistState`).
fn vlc_playlist_collect_children(
    _state: &VlcPlaylistState,
    dest: &mut Vec<InputItemHandle>,
    node: &InputItemNode,
) {
    for child in &node.children {
        dest.push(Arc::clone(&child.item));
        vlc_playlist_collect_children(_state, dest, child);
    }
}

/// Replace an item at `index` by the given media slice (`vlc_playlist_Expand`).
fn vlc_playlist_expand(
    playlist: &Arc<VlcPlaylist>,
    state: &mut VlcPlaylistState,
    index: usize,
    media: &[InputItemHandle],
) -> VlcResult<()> {
    if index >= state.items.len() {
        return Err(VlcError::InvalidArg(format!(
            "expand index {index} out of bounds (len = {})",
            state.items.len()
        )));
    }

    if media.is_empty() {
        let removed = state.items.remove(index);
        if let (Some(parser), Some(req)) = (&state.parser, &removed.preparser_req) {
            parser.cancel(Some(req));
        }
        state.notify_items_removed(index, 1);
        return Ok(());
    }

    // Replace the item at `index` with `media[0]`.
    let first_id = state.idgen;
    state.idgen = state.idgen.wrapping_add(1);
    let replacement = VlcPlaylistItem::new(Arc::clone(&media[0]), first_id);
    let old = std::mem::replace(&mut state.items[index], replacement);
    if let (Some(parser), Some(req)) = (&state.parser, &old.preparser_req) {
        parser.cancel(Some(req));
    }
    state.notify_items_updated(index, 1);
    vlc_playlist_auto_preparse(playlist, state, index, false);

    // Insert any remaining expanded media immediately after `index`.
    if media.len() > 1 {
        let extra_count = media.len() - 1;
        let mut extra_items = Vec::with_capacity(extra_count);
        for m in &media[1..] {
            let id = state.idgen;
            state.idgen = state.idgen.wrapping_add(1);
            extra_items.push(VlcPlaylistItem::new(Arc::clone(m), id));
        }
        state.items.splice((index + 1)..(index + 1), extra_items);
        state.notify_items_added(index + 1, extra_count);
        for i in (index + 1)..(index + 1 + extra_count) {
            vlc_playlist_auto_preparse(playlist, state, i, false);
        }
    }

    Ok(())
}

/// Flatten `node`'s subtree and expand the playlist item at `index` (`vlc_playlist_ExpandItem`).
///
/// Requires the playlist lock to be held (`state: &mut VlcPlaylistState`).
pub fn vlc_playlist_expand_item(
    playlist: &Arc<VlcPlaylist>,
    state: &mut VlcPlaylistState,
    index: usize,
    node: &InputItemNode,
) -> VlcResult<()> {
    let mut flatten = Vec::new();
    vlc_playlist_collect_children(state, &mut flatten, node);
    vlc_playlist_expand(playlist, state, index, &flatten)
}

/// Locate `subitems.item` in the playlist and replace it with its flattened subtree
/// (`vlc_playlist_ExpandItemFromNode`).
///
/// Returns `Err(VlcError::NotFound(...))` (`VLC_ENOENT`) if the item is not in the playlist.
pub fn vlc_playlist_expand_item_from_node(
    playlist: &Arc<VlcPlaylist>,
    state: &mut VlcPlaylistState,
    subitems: &InputItemNode,
) -> VlcResult<()> {
    let Some(index) = state.index_of_media(&subitems.item) else {
        return Err(VlcError::NotFound(
            "media not found in playlist".to_string(),
        ));
    };

    // Replace the item by its flattened subtree.
    vlc_playlist_expand_item(playlist, state, index, subitems)
}

/// Callback executed when the preparser discovers a subitem tree (`on_subtree_added`).
fn on_subtree_added(
    playlist_weak: &Weak<VlcPlaylist>,
    _req: &Arc<Mutex<VlcPreparserReq>>,
    subtree: InputItemNode,
) {
    let Some(playlist) = playlist_weak.upgrade() else {
        return;
    };
    let mut state = playlist.lock();
    let _ = vlc_playlist_expand_item_from_node(&playlist, &mut state, &subtree);
}

/// Callback executed when a preparse request ends (`on_preparse_ended`).
fn on_preparse_ended(
    playlist_weak: &Weak<VlcPlaylist>,
    req: &Arc<Mutex<VlcPreparserReq>>,
    status: VlcResult<()>,
) {
    // This function may be called synchronously on the calling thread if it was
    // cancelled when the request had not started yet. The playlist cancels with
    // the playlist lock held, so nothing here may take that lock before the
    // status has been checked.
    if status.is_err() {
        return;
    }

    let media = {
        let req_guard = req.lock().expect("preparser request mutex poisoned");
        Arc::clone(req_guard.get_item())
    };
    let Some(playlist) = playlist_weak.upgrade() else {
        return;
    };

    let state = playlist.lock();
    if let Some(index) = state.index_of_media(&media) {
        state.notify_items_updated(index, 1);
    }
}

/// Build the preparser callback bundle bound to `playlist` (`preparser_callbacks`).
pub fn preparser_callbacks(playlist: Weak<VlcPlaylist>) -> VlcPreparserCallbacks {
    let ended_playlist = playlist.clone();
    let subtree_playlist = playlist;
    VlcPreparserCallbacks {
        on_ended: Arc::new(move |req, status| on_preparse_ended(&ended_playlist, req, status)),
        on_subtree_added: Some(Arc::new(move |req, subtree| {
            on_subtree_added(&subtree_playlist, req, subtree);
        })),
    }
}

/// Start an auto-preparse request for the media of `state.items[item_index]`
/// (`vlc_playlist_AutoPreparse`).
///
/// On success, the request is stored in `item.preparser_req`. Does nothing if
/// preparsing is disabled, the media is already preparsed, the item is a network
/// resource, the item type is not preparse-eligible, or the request could not be
/// created/submitted.
pub fn vlc_playlist_auto_preparse(
    playlist: &Arc<VlcPlaylist>,
    state: &mut VlcPlaylistState,
    item_index: usize,
    mut parse_subitems: bool,
) {
    assert!(item_index < state.items.len());
    assert!(state.items[item_index].preparser_req.is_none());

    let Some(parser) = state.parser.clone() else {
        return;
    };

    let input = Arc::clone(&state.items[item_index].media);
    let (is_preparsed, input_type, input_net) = {
        let guard = input.lock().expect("input item mutex poisoned");
        let (ty, net) = guard.get_type();
        (guard.is_preparsed(), ty, net)
    };

    if is_preparsed {
        return;
    }

    match state.recursive {
        VlcPlaylistPreparsing::Disabled => return,
        VlcPlaylistPreparsing::Enabled => parse_subitems = false,
        VlcPlaylistPreparsing::Collapse => {}
        VlcPlaylistPreparsing::Recursive => parse_subitems = true,
    }

    if input_net {
        return;
    }

    match input_type {
        InputItemType::Node
        | InputItemType::File
        | InputItemType::Directory
        | InputItemType::Playlist => {}
        _ => return,
    }

    let mut options = VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL;
    if parse_subitems {
        options |= VLC_PREPARSER_OPTION_SUBITEMS;
    }

    let cbs = preparser_callbacks(Arc::downgrade(playlist));
    let Some(req) = parser.new_parse(input, options, cbs) else {
        return;
    };

    // Store the request before submitting it. The callbacks may run even before
    // submit returns.
    state.items[item_index].preparser_req = Some(Arc::clone(&req));

    if parser.submit(&req).is_err() {
        state.items[item_index].preparser_req = None;
        parser.release(req);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct MockPreparser {
        next_id: AtomicU64,
        submitted: Mutex<Vec<Arc<Mutex<VlcPreparserReq>>>>,
        cancelled: Mutex<Vec<Option<u64>>>,
        fail_submit: bool,
        cancel_sync_on_submit: bool,
    }

    impl MockPreparser {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                next_id: AtomicU64::new(1),
                submitted: Mutex::new(Vec::new()),
                cancelled: Mutex::new(Vec::new()),
                fail_submit: false,
                cancel_sync_on_submit: false,
            })
        }
    }

    impl VlcPreparserBackend for MockPreparser {
        fn new_parse(
            &self,
            item: InputItemHandle,
            options: u32,
            callbacks: VlcPreparserCallbacks,
        ) -> Option<Arc<Mutex<VlcPreparserReq>>> {
            let id = self.next_id.fetch_add(1, Ordering::Relaxed);
            Some(Arc::new(Mutex::new(VlcPreparserReq {
                id,
                item,
                options,
                cancelled: false,
                callbacks,
            })))
        }

        fn submit(&self, req: &Arc<Mutex<VlcPreparserReq>>) -> VlcResult<()> {
            if self.cancel_sync_on_submit {
                let on_ended = {
                    let mut g = req.lock().unwrap();
                    g.cancelled = true;
                    g.callbacks.on_ended.clone()
                };
                // Invoked synchronously while playlist lock is held, mirroring
                // cancelled-before-start semantics in upstream VLC.
                on_ended(req, Err(VlcError::Generic("cancelled".into())));
                return Err(VlcError::Generic("cancelled".into()));
            }
            if self.fail_submit {
                return Err(VlcError::Generic("submit failed".into()));
            }
            self.submitted.lock().unwrap().push(Arc::clone(req));
            Ok(())
        }

        fn cancel(&self, req: Option<&Arc<Mutex<VlcPreparserReq>>>) {
            let id = req.map(|r| r.lock().unwrap().id);
            self.cancelled.lock().unwrap().push(id);
            if let Some(r) = req {
                r.lock().unwrap().cancelled = true;
            }
        }
    }

    #[derive(Default)]
    struct RecordingListener {
        added: Mutex<Vec<(usize, Vec<String>)>>,
        removed: Mutex<Vec<(usize, usize)>>,
        updated: Mutex<Vec<(usize, Vec<String>)>>,
    }

    impl VlcPlaylistListener for RecordingListener {
        fn on_items_added(&self, index: usize, items: &[VlcPlaylistItem]) {
            let names = items
                .iter()
                .map(|it| it.media.lock().unwrap().name.clone())
                .collect();
            self.added.lock().unwrap().push((index, names));
        }

        fn on_items_removed(&self, index: usize, count: usize) {
            self.removed.lock().unwrap().push((index, count));
        }

        fn on_items_updated(&self, index: usize, items: &[VlcPlaylistItem]) {
            let names = items
                .iter()
                .map(|it| it.media.lock().unwrap().name.clone())
                .collect();
            self.updated.lock().unwrap().push((index, names));
        }
    }

    #[test]
    fn expand_item_from_node_flattens_nested_subtree_in_preorder() {
        let playlist = VlcPlaylist::new(None, VlcPlaylistPreparsing::Disabled);
        let listener = Arc::new(RecordingListener::default());

        let root_media = InputItem::new("folder", "file:///folder", InputItemType::Directory, false);
        let child_a = InputItem::new("a", "file:///folder/a", InputItemType::File, false);
        let child_b = InputItem::new("b", "file:///folder/b", InputItemType::Directory, false);
        let grandchild_b1 = InputItem::new("b1", "file:///folder/b/1", InputItemType::File, false);
        let child_c = InputItem::new("c", "file:///folder/c", InputItemType::File, false);

        let mut tree = InputItemNode::new(Arc::clone(&root_media));
        tree.append_item(Arc::clone(&child_a));
        {
            let b_node = tree.append_item(Arc::clone(&child_b));
            b_node.append_item(Arc::clone(&grandchild_b1));
        }
        tree.append_item(Arc::clone(&child_c));

        {
            let mut state = playlist.lock();
            state.listeners.push(listener.clone());
            state.items.push(VlcPlaylistItem::new(Arc::clone(&root_media), 0));
            state.idgen = 1;

            vlc_playlist_expand_item_from_node(&playlist, &mut state, &tree).unwrap();

            let names: Vec<String> = state
                .items
                .iter()
                .map(|it| it.media.lock().unwrap().name.clone())
                .collect();
            assert_eq!(names, vec!["a", "b", "b1", "c"]);
        }

        assert_eq!(
            *listener.updated.lock().unwrap(),
            vec![(0, vec!["a".to_string()])]
        );
        assert_eq!(
            *listener.added.lock().unwrap(),
            vec![(1, vec!["b".to_string(), "b1".to_string(), "c".to_string()])]
        );
    }

    #[test]
    fn expand_item_from_node_returns_not_found_and_handles_empty_subtree() {
        let playlist = VlcPlaylist::new(None, VlcPlaylistPreparsing::Disabled);
        let listener = Arc::new(RecordingListener::default());

        let missing = InputItem::new("missing", "file:///missing", InputItemType::File, false);
        let present = InputItem::new("present", "file:///present", InputItemType::Directory, false);

        let missing_tree = InputItemNode::new(missing);
        let empty_present_tree = InputItemNode::new(Arc::clone(&present));

        let mut state = playlist.lock();
        state.listeners.push(listener.clone());
        state.items.push(VlcPlaylistItem::new(present, 0));

        let err = vlc_playlist_expand_item_from_node(&playlist, &mut state, &missing_tree)
            .expect_err("missing media must return NotFound");
        assert!(matches!(err, VlcError::NotFound(_)));

        vlc_playlist_expand_item_from_node(&playlist, &mut state, &empty_present_tree).unwrap();
        assert!(state.items.is_empty());
        assert_eq!(*listener.removed.lock().unwrap(), vec![(0, 1)]);
    }

    #[test]
    fn auto_preparse_respects_recursive_mode_and_filters_items() {
        // 1. Enabled forces SUBITEMS off even when parse_subitems=true.
        // 2. Collapse preserves parse_subitems.
        // 3. Recursive forces SUBITEMS on even when parse_subitems=false.
        for (mode, arg_subitems, expected_subitems) in [
            (VlcPlaylistPreparsing::Enabled, true, false),
            (VlcPlaylistPreparsing::Collapse, true, true),
            (VlcPlaylistPreparsing::Collapse, false, false),
            (VlcPlaylistPreparsing::Recursive, false, true),
        ] {
            let parser = MockPreparser::new();
            let playlist = VlcPlaylist::new(Some(parser.clone()), mode);
            let file = InputItem::new("song", "file:///song.mp3", InputItemType::File, false);
            let net_file = InputItem::new("net", "https://example.com/a.mp3", InputItemType::File, true);
            let disc = InputItem::new("dvd", "dvd:///dev/sr0", InputItemType::Disc, false);
            let already = InputItem::new("done", "file:///done.mp3", InputItemType::File, false);
            already.lock().unwrap().preparsed = true;

            let mut state = playlist.lock();
            state.items.push(VlcPlaylistItem::new(file, 0));
            state.items.push(VlcPlaylistItem::new(net_file, 1));
            state.items.push(VlcPlaylistItem::new(disc, 2));
            state.items.push(VlcPlaylistItem::new(already, 3));

            for idx in 0..4 {
                vlc_playlist_auto_preparse(&playlist, &mut state, idx, arg_subitems);
            }

            assert!(state.items[0].preparser_req.is_some());
            assert!(state.items[1].preparser_req.is_none());
            assert!(state.items[2].preparser_req.is_none());
            assert!(state.items[3].preparser_req.is_none());

            let submitted = parser.submitted.lock().unwrap();
            assert_eq!(submitted.len(), 1);
            let opts = submitted[0].lock().unwrap().options;
            assert_eq!(
                opts & (VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL),
                VLC_PREPARSER_TYPE_PARSE | VLC_PREPARSER_TYPE_FETCHMETA_LOCAL
            );
            assert_eq!((opts & VLC_PREPARSER_OPTION_SUBITEMS) != 0, expected_subitems);
        }
    }

    #[test]
    fn callbacks_respect_lock_ordering_on_cancel_and_update_on_success() {
        // Synchronous cancellation while playlist lock is held must not deadlock
        // and must clear preparser_req on submit failure.
        let mut cancel_parser = MockPreparser::new();
        Arc::get_mut(&mut cancel_parser).unwrap().cancel_sync_on_submit = true;
        let playlist_cancel = VlcPlaylist::new(Some(cancel_parser), VlcPlaylistPreparsing::Enabled);
        let listener_cancel = Arc::new(RecordingListener::default());
        {
            let mut state = playlist_cancel.lock();
            state.listeners.push(listener_cancel.clone());
            let item = InputItem::new("track", "file:///track.flac", InputItemType::File, false);
            state.items.push(VlcPlaylistItem::new(item, 0));
            vlc_playlist_auto_preparse(&playlist_cancel, &mut state, 0, false);
            assert!(state.items[0].preparser_req.is_none());
        }
        assert!(listener_cancel.updated.lock().unwrap().is_empty());

        // Successful completion triggers on_items_updated and on_subtree_added expands subtree.
        let parser = MockPreparser::new();
        let playlist = VlcPlaylist::new(Some(parser.clone()), VlcPlaylistPreparsing::Collapse);
        let listener = Arc::new(RecordingListener::default());
        let dir = InputItem::new("dir", "file:///dir", InputItemType::Directory, false);
        let sub = InputItem::new("sub", "file:///dir/sub.mkv", InputItemType::File, false);

        {
            let mut state = playlist.lock();
            state.listeners.push(listener.clone());
            state.items.push(VlcPlaylistItem::new(Arc::clone(&dir), 0));
            vlc_playlist_auto_preparse(&playlist, &mut state, 0, true);
        }

        let req = parser.submitted.lock().unwrap()[0].clone();
        let on_ended = req.lock().unwrap().callbacks.on_ended.clone();
        let on_subtree = req.lock().unwrap().callbacks.on_subtree_added.clone().unwrap();

        on_ended(&req, Ok(()));
        assert_eq!(
            *listener.updated.lock().unwrap(),
            vec![(0, vec!["dir".to_string()])]
        );

        let mut subtree = InputItemNode::new(dir);
        subtree.append_item(sub);
        on_subtree(&req, subtree);

        let state = playlist.lock();
        assert_eq!(state.items.len(), 1);
        assert_eq!(state.items[0].media.lock().unwrap().name, "sub");
    }
}
