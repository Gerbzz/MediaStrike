//! Pure-Rust port of `videolan/vlc`:
//! `modules/gui/macosx/menus/VLCRecentStreamsMenuController.m` (and `.h`).
//!
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Upstream author: Felix Paul Kühne <fkuehne -at- videolan -dot- org>
//!
//! Upstream license: GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`).
//!
//! This module ports the macOS Recent Streams submenu controller:
//! - Subscribing to `VLC_ML_EVENT_HISTORY_CHANGED` on the media library and
//!   dispatching rebuilds onto a main-thread callback queue.
//! - Querying up to [`RECENT_STREAMS_MAX_RESULTS`] (30) entries from
//!   `VLC_ML_HISTORY_TYPE_NETWORK`, falling back from empty titles to the MRL.
//! - Populating menu items, optional separator, and the `"Clear Menu"` item.
//! - Opening a selected recent stream via `VlcOpenInputMetadata` -> play queue
//!   controller, and clearing network history on user action or unregistering on
//!   application termination.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use crate::prelude::{VlcError, VlcResult};

/// Maximum number of recent network streams requested in `rebuild`
/// (`params.i_nbResults = 30`).
pub const RECENT_STREAMS_MAX_RESULTS: usize = 30;

/// Localized menu item title for clearing recent streams (`_NS("Clear Menu")`).
pub const CLEAR_MENU_TITLE: &str = "Clear Menu";

/// Media library history category (`vlc_ml_history_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlHistoryType {
    /// Global history (`VLC_ML_HISTORY_TYPE_GLOBAL`).
    Global,
    /// Local files history (`VLC_ML_HISTORY_TYPE_LOCAL`).
    Local,
    /// Network streams history (`VLC_ML_HISTORY_TYPE_NETWORK`).
    Network,
}

/// Media library event discriminator (`vlc_ml_event_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMlEventType {
    /// Emitted when playback history changes (`VLC_ML_EVENT_HISTORY_CHANGED`).
    HistoryChanged,
    /// Any other media library event ignored by this controller.
    Other(u32),
}

/// Media library event payload (`vlc_ml_event_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcMlEvent {
    pub event_type: VlcMlEventType,
}

/// File entry attached to a media library item (`vlc_ml_file_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlFile {
    pub mrl: String,
}

/// Media library media item (`vlc_ml_media_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcMlMedia {
    pub title: Option<String>,
    pub files: Vec<VlcMlFile>,
}

/// Query parameters (`vlc_ml_query_params_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMlQueryParams {
    pub nb_results: usize,
    pub offset: usize,
    pub desc: bool,
}

impl VlcMlQueryParams {
    /// Mirrors `vlc_ml_query_params_create()`.
    pub const fn create() -> Self {
        Self {
            nb_results: 0,
            offset: 0,
            desc: false,
        }
    }
}

/// Opaque handle returned when registering a media library event callback
/// (`vlc_ml_event_callback_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcMlCallbackId(pub u64);

/// Event callback invoked by the media library (`vlc_ml_event_callback_t`).
pub type MediaLibraryEventCallback = Box<dyn FnMut(&VlcMlEvent)>;

/// Abstraction over `vlc_medialibrary_t` operations used by
/// `VLCRecentStreamsMenuController`.
pub trait MediaLibraryBackend {
    /// Registers a listener (`vlc_ml_event_register_callback`).
    fn register_callback(&mut self, callback: MediaLibraryEventCallback) -> VlcMlCallbackId;

    /// Unregisters a previously registered listener (`vlc_ml_event_unregister_callback`).
    fn unregister_callback(&mut self, id: VlcMlCallbackId);

    /// Lists history items (`vlc_ml_list_history`).
    fn list_history(
        &self,
        params: &VlcMlQueryParams,
        history_type: VlcMlHistoryType,
    ) -> VlcResult<Vec<VlcMlMedia>>;

    /// Clears history entries for `history_type` (`vlc_ml_clear_history`).
    fn clear_history(&mut self, history_type: VlcMlHistoryType) -> VlcResult<()>;
}

/// Pure-Rust in-memory implementation of [`MediaLibraryBackend`] useful for
/// headless hosts and deterministic unit tests.
#[derive(Default)]
pub struct InMemoryMediaLibrary {
    network_history: Vec<VlcMlMedia>,
    local_history: Vec<VlcMlMedia>,
    next_callback_id: u64,
    callbacks: Vec<(VlcMlCallbackId, MediaLibraryEventCallback)>,
}

impl InMemoryMediaLibrary {
    pub fn new() -> Self {
        Self {
            network_history: Vec::new(),
            local_history: Vec::new(),
            next_callback_id: 1,
            callbacks: Vec::new(),
        }
    }

    /// Replaces the network history list and optionally emits
    /// [`VlcMlEventType::HistoryChanged`].
    pub fn set_network_history(&mut self, items: Vec<VlcMlMedia>, emit_event: bool) {
        self.network_history = items;
        if emit_event {
            self.emit_event(&VlcMlEvent {
                event_type: VlcMlEventType::HistoryChanged,
            });
        }
    }

    /// Replaces the local history list.
    pub fn set_local_history(&mut self, items: Vec<VlcMlMedia>) {
        self.local_history = items;
    }

    /// Dispatches an event to all active callbacks.
    pub fn emit_event(&mut self, event: &VlcMlEvent) {
        for (_, cb) in &mut self.callbacks {
            cb(event);
        }
    }

    /// Returns the number of active registered callbacks.
    pub fn callback_count(&self) -> usize {
        self.callbacks.len()
    }
}

impl MediaLibraryBackend for InMemoryMediaLibrary {
    fn register_callback(&mut self, callback: MediaLibraryEventCallback) -> VlcMlCallbackId {
        let id = VlcMlCallbackId(self.next_callback_id);
        self.next_callback_id = self.next_callback_id.saturating_add(1);
        self.callbacks.push((id, callback));
        id
    }

    fn unregister_callback(&mut self, id: VlcMlCallbackId) {
        self.callbacks.retain(|(existing_id, _)| *existing_id != id);
    }

    fn list_history(
        &self,
        params: &VlcMlQueryParams,
        history_type: VlcMlHistoryType,
    ) -> VlcResult<Vec<VlcMlMedia>> {
        let source: Vec<VlcMlMedia> = match history_type {
            VlcMlHistoryType::Network => self.network_history.clone(),
            VlcMlHistoryType::Local => self.local_history.clone(),
            VlcMlHistoryType::Global => {
                let mut combined = self.network_history.clone();
                combined.extend(self.local_history.iter().cloned());
                combined
            }
        };

        let iter = source.into_iter().skip(params.offset);
        let result = if params.nb_results > 0 {
            iter.take(params.nb_results).collect()
        } else {
            iter.collect()
        };
        Ok(result)
    }

    fn clear_history(&mut self, history_type: VlcMlHistoryType) -> VlcResult<()> {
        match history_type {
            VlcMlHistoryType::Network => self.network_history.clear(),
            VlcMlHistoryType::Local => self.local_history.clear(),
            VlcMlHistoryType::Global => {
                self.network_history.clear();
                self.local_history.clear();
            }
        }
        self.emit_event(&VlcMlEvent {
            event_type: VlcMlEventType::HistoryChanged,
        });
        Ok(())
    }
}

/// Menu item action selector mirrored from Objective-C selectors.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RecentStreamAction {
    /// `@selector(openRecentStreamItem:)`
    OpenRecentStreamItem,
    /// `@selector(clearRecentStreams:)`
    ClearRecentStreams,
}

/// Menu item entry in [`RecentStreamsSubmenu`] (`NSMenuItem`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RecentStreamMenuItem {
    pub title: String,
    pub action: Option<RecentStreamAction>,
    pub key_equivalent: String,
    pub represented_mrl: Option<String>,
    pub tooltip: Option<String>,
    pub enabled: bool,
    pub is_separator: bool,
}

impl RecentStreamMenuItem {
    /// Creates a clickable recent-stream item.
    pub fn stream_item(title: impl Into<String>, mrl: impl Into<String>) -> Self {
        let mrl_str = mrl.into();
        Self {
            title: title.into(),
            action: Some(RecentStreamAction::OpenRecentStreamItem),
            key_equivalent: String::new(),
            represented_mrl: Some(mrl_str.clone()),
            tooltip: Some(mrl_str),
            enabled: true,
            is_separator: false,
        }
    }

    /// Creates `[NSMenuItem separatorItem]`.
    pub fn separator() -> Self {
        Self {
            title: String::new(),
            action: None,
            key_equivalent: String::new(),
            represented_mrl: None,
            tooltip: None,
            enabled: false,
            is_separator: true,
        }
    }

    /// Creates the `"Clear Menu"` action item.
    pub fn clear_item(enabled: bool) -> Self {
        Self {
            title: CLEAR_MENU_TITLE.to_owned(),
            action: Some(RecentStreamAction::ClearRecentStreams),
            key_equivalent: String::new(),
            represented_mrl: None,
            tooltip: None,
            enabled,
            is_separator: false,
        }
    }
}

/// Port of Cocoa `NSMenu` submenu managed by `VLCRecentStreamsMenuController`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct RecentStreamsSubmenu {
    pub autoenables_items: bool,
    pub items: Vec<RecentStreamMenuItem>,
}

impl RecentStreamsSubmenu {
    pub fn new() -> Self {
        Self {
            autoenables_items: true,
            items: Vec::new(),
        }
    }

    pub fn remove_all_items(&mut self) {
        self.items.clear();
    }

    pub fn add_item(&mut self, item: RecentStreamMenuItem) {
        self.items.push(item);
    }
}

/// Metadata passed to the play queue controller (`VLCOpenInputMetadata`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcOpenInputMetadata {
    pub mrl_string: String,
}

impl VlcOpenInputMetadata {
    pub fn new(mrl_string: impl Into<String>) -> Self {
        Self {
            mrl_string: mrl_string.into(),
        }
    }
}

/// Play queue receiver (`VLCPlayQueueController`).
pub trait PlayQueueSink {
    fn add_play_queue_items(&mut self, items: &[VlcOpenInputMetadata]) -> VlcResult<()>;
}

/// Simple in-memory play queue sink capturing added items.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct InMemoryPlayQueue {
    pub added_items: Vec<VlcOpenInputMetadata>,
}

impl PlayQueueSink for InMemoryPlayQueue {
    fn add_play_queue_items(&mut self, items: &[VlcOpenInputMetadata]) -> VlcResult<()> {
        self.added_items.extend_from_slice(items);
        Ok(())
    }
}

/// Main-queue dispatch sink mirroring `dispatch_async(dispatch_get_main_queue(), ...)`.
#[derive(Debug, Default)]
struct PendingDispatchQueue {
    pending_rebuilds: VecDeque<()>,
}

/// Port of `VLCRecentStreamsMenuController`.
pub struct VlcRecentStreamsMenuController<M: MediaLibraryBackend = InMemoryMediaLibrary> {
    media_library: Option<Rc<RefCell<M>>>,
    event_callback: Option<VlcMlCallbackId>,
    submenu: RecentStreamsSubmenu,
    has_entries: bool,
    termination_observer_registered: bool,
    dispatch_queue: Rc<RefCell<PendingDispatchQueue>>,
}

impl<M: MediaLibraryBackend> VlcRecentStreamsMenuController<M> {
    /// Mirrors `- (instancetype)initWithSubmenu:(NSMenu *)submenu`.
    ///
    /// Sets `submenu.autoenables_items = false`, registers the media library
    /// history-changed callback and termination observer when `media_library` is
    /// available, and performs the initial [`Self::rebuild`].
    pub fn init_with_submenu(
        mut submenu: RecentStreamsSubmenu,
        media_library: Option<Rc<RefCell<M>>>,
    ) -> VlcResult<Self> {
        submenu.autoenables_items = false;

        let dispatch_queue = Rc::new(RefCell::new(PendingDispatchQueue::default()));
        let mut event_callback = None;
        let mut termination_observer_registered = false;

        if let Some(ref ml) = media_library {
            let dq_weak = Rc::downgrade(&dispatch_queue);
            let cb_id = ml.borrow_mut().register_callback(Box::new(move |event| {
                // Mirrors `recentStreamsLibraryCallback`:
                // ignore all events other than VLC_ML_EVENT_HISTORY_CHANGED.
                if event.event_type != VlcMlEventType::HistoryChanged {
                    return;
                }
                if let Some(dq) = dq_weak.upgrade() {
                    dq.borrow_mut().pending_rebuilds.push_back(());
                }
            }));
            event_callback = Some(cb_id);
            termination_observer_registered = true;
        }

        let mut controller = Self {
            media_library,
            event_callback,
            submenu,
            has_entries: false,
            termination_observer_registered,
            dispatch_queue,
        };

        controller.rebuild()?;
        Ok(controller)
    }

    /// Mirrors `@property (readonly) BOOL hasEntries`.
    pub fn has_entries(&self) -> bool {
        self.has_entries
    }

    /// Returns a read-only reference to the managed submenu.
    pub fn submenu(&self) -> &RecentStreamsSubmenu {
        &self.submenu
    }

    /// Returns whether the termination notification observer is currently registered.
    pub fn is_termination_observer_registered(&self) -> bool {
        self.termination_observer_registered
    }

    /// Returns whether a media library callback is currently registered.
    pub fn has_registered_callback(&self) -> bool {
        self.event_callback.is_some()
    }

    /// Processes any queued main-thread rebuilds scheduled by
    /// `recentStreamsLibraryCallback`.
    ///
    /// Returns the number of rebuilds executed.
    pub fn drain_dispatched_rebuilds(&mut self) -> VlcResult<usize> {
        let mut count = 0;
        loop {
            let next = {
                let mut dq = self.dispatch_queue.borrow_mut();
                dq.pending_rebuilds.pop_front()
            };
            if next.is_none() {
                break;
            }
            self.rebuild()?;
            count += 1;
        }
        Ok(count)
    }

    /// Directly handles a media library event, mirroring
    /// `recentStreamsLibraryCallback` + main-queue dispatch.
    pub fn handle_library_event(&mut self, event: &VlcMlEvent) -> VlcResult<bool> {
        if event.event_type != VlcMlEventType::HistoryChanged {
            return Ok(false);
        }
        self.rebuild()?;
        Ok(true)
    }

    /// Mirrors `- (void)applicationWillTerminate:(NSNotification *)notification`.
    pub fn application_will_terminate(&mut self) {
        if let (Some(ml), Some(cb_id)) = (&self.media_library, self.event_callback.take()) {
            ml.borrow_mut().unregister_callback(cb_id);
        }
    }

    /// Mirrors `- (void)rebuild`.
    pub fn rebuild(&mut self) -> VlcResult<()> {
        self.submenu.remove_all_items();
        self.has_entries = false;

        let Some(ref ml_rc) = self.media_library else {
            return Ok(());
        };

        let mut params = VlcMlQueryParams::create();
        params.nb_results = RECENT_STREAMS_MAX_RESULTS;

        let list = ml_rc
            .borrow()
            .list_history(&params, VlcMlHistoryType::Network)?;

        let mut has_entries = false;
        for ml_media in &list {
            if ml_media.files.is_empty() {
                continue;
            }

            let mrl_string = ml_media.files[0].mrl.clone();
            let title = match ml_media.title.as_deref() {
                Some(t) if !t.is_empty() => t.to_owned(),
                _ => mrl_string.clone(),
            };

            let item = RecentStreamMenuItem::stream_item(title, mrl_string);
            self.submenu.add_item(item);
            has_entries = true;
        }

        if has_entries {
            self.submenu.add_item(RecentStreamMenuItem::separator());
        }

        self.has_entries = has_entries;
        self.submenu
            .add_item(RecentStreamMenuItem::clear_item(has_entries));

        Ok(())
    }

    /// Mirrors `- (void)openRecentStreamItem:(NSMenuItem *)sender` using a
    /// menu item index.
    pub fn open_recent_stream_item(
        &self,
        item_index: usize,
        play_queue: &mut dyn PlayQueueSink,
    ) -> VlcResult<()> {
        let item = self.submenu.items.get(item_index).ok_or_else(|| {
            VlcError::NotFound(format!("recent stream menu item {item_index} out of bounds"))
        })?;

        if item.action != Some(RecentStreamAction::OpenRecentStreamItem) {
            return Err(VlcError::InvalidArg(
                "selected menu item is not a recent stream entry".to_owned(),
            ));
        }

        let mrl = item.represented_mrl.as_deref().ok_or_else(|| {
            VlcError::InvalidArg("recent stream menu item has no represented MRL".to_owned())
        })?;

        let meta = VlcOpenInputMetadata::new(mrl);
        play_queue.add_play_queue_items(&[meta])
    }

    /// Mirrors `- (void)clearRecentStreams:(id)sender`.
    pub fn clear_recent_streams(&mut self) -> VlcResult<()> {
        let Some(ref ml_rc) = self.media_library else {
            return Err(VlcError::NoObj);
        };
        ml_rc
            .borrow_mut()
            .clear_history(VlcMlHistoryType::Network)?;
        Ok(())
    }
}

impl<M: MediaLibraryBackend> Drop for VlcRecentStreamsMenuController<M> {
    /// Mirrors `- (void)dealloc` removing the notification observer and
    /// ensuring any remaining callback is cleanly unregistered.
    fn drop(&mut self) {
        self.termination_observer_registered = false;
        self.application_will_terminate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_media(title: Option<&str>, mrl: Option<&str>) -> VlcMlMedia {
        VlcMlMedia {
            title: title.map(str::to_owned),
            files: match mrl {
                Some(m) => vec![VlcMlFile { mrl: m.to_owned() }],
                None => Vec::new(),
            },
        }
    }

    #[test]
    fn rebuild_populates_items_falls_back_to_mrl_and_skips_fileless_entries() {
        let ml = Rc::new(RefCell::new(InMemoryMediaLibrary::new()));
        ml.borrow_mut().set_network_history(
            vec![
                make_media(Some("Big Buck Bunny"), Some("https://example.org/bbb.mp4")),
                make_media(Some(""), Some("rtsp://cam.local/live")),
                make_media(None, Some("udp://@239.0.0.1:1234")),
                make_media(Some("Orphan Entry"), None),
            ],
            false,
        );

        let submenu = RecentStreamsSubmenu::new();
        let ctrl =
            VlcRecentStreamsMenuController::init_with_submenu(submenu, Some(Rc::clone(&ml)))
                .expect("init succeeds");

        assert!(ctrl.has_entries());
        assert!(!ctrl.submenu().autoenables_items);
        // 3 stream items + 1 separator + 1 "Clear Menu" item = 5
        assert_eq!(ctrl.submenu().items.len(), 5);
        assert_eq!(ctrl.submenu().items[0].title, "Big Buck Bunny");
        assert_eq!(
            ctrl.submenu().items[0].represented_mrl.as_deref(),
            Some("https://example.org/bbb.mp4")
        );
        assert_eq!(ctrl.submenu().items[1].title, "rtsp://cam.local/live");
        assert_eq!(ctrl.submenu().items[2].title, "udp://@239.0.0.1:1234");
        assert!(ctrl.submenu().items[3].is_separator);
        assert_eq!(ctrl.submenu().items[4].title, CLEAR_MENU_TITLE);
        assert!(ctrl.submenu().items[4].enabled);
    }

    #[test]
    fn empty_history_disables_clear_item_and_omits_separator() {
        let ml = Rc::new(RefCell::new(InMemoryMediaLibrary::new()));
        let ctrl = VlcRecentStreamsMenuController::init_with_submenu(
            RecentStreamsSubmenu::new(),
            Some(Rc::clone(&ml)),
        )
        .expect("init succeeds");

        assert!(!ctrl.has_entries());
        assert_eq!(ctrl.submenu().items.len(), 1);
        assert_eq!(ctrl.submenu().items[0].title, CLEAR_MENU_TITLE);
        assert!(!ctrl.submenu().items[0].enabled);
    }

    #[test]
    fn open_clear_and_history_changed_callback_lifecycle() {
        let ml = Rc::new(RefCell::new(InMemoryMediaLibrary::new()));
        ml.borrow_mut().set_network_history(
            vec![make_media(Some("Stream 1"), Some("https://stream.test/1"))],
            false,
        );

        let mut ctrl = VlcRecentStreamsMenuController::init_with_submenu(
            RecentStreamsSubmenu::new(),
            Some(Rc::clone(&ml)),
        )
        .expect("init succeeds");

        let mut pq = InMemoryPlayQueue::default();
        ctrl.open_recent_stream_item(0, &mut pq)
            .expect("open item succeeds");
        assert_eq!(
            pq.added_items,
            vec![VlcOpenInputMetadata::new("https://stream.test/1")]
        );

        // Non-history event is ignored
        ml.borrow_mut().emit_event(&VlcMlEvent {
            event_type: VlcMlEventType::Other(42),
        });
        assert_eq!(ctrl.drain_dispatched_rebuilds().unwrap(), 0);

        // Clearing history emits HistoryChanged -> queued rebuild -> empty menu
        ctrl.clear_recent_streams().expect("clear succeeds");
        assert_eq!(ctrl.drain_dispatched_rebuilds().unwrap(), 1);
        assert!(!ctrl.has_entries());
        assert_eq!(ctrl.submenu().items.len(), 1);
        assert!(!ctrl.submenu().items[0].enabled);

        // Termination unregisters callback cleanly
        assert_eq!(ml.borrow().callback_count(), 1);
        ctrl.application_will_terminate();
        assert!(!ctrl.has_registered_callback());
        assert_eq!(ml.borrow().callback_count(), 0);
    }

    #[test]
    fn null_media_library_leaves_submenu_empty() {
        let ctrl: VlcRecentStreamsMenuController<InMemoryMediaLibrary> =
            VlcRecentStreamsMenuController::init_with_submenu(RecentStreamsSubmenu::new(), None)
                .expect("init with no media library succeeds");

        assert!(!ctrl.has_entries());
        assert!(!ctrl.has_registered_callback());
        assert!(ctrl.submenu().items.is_empty());
    }

    #[test]
    fn query_caps_results_at_thirty() {
        let ml = Rc::new(RefCell::new(InMemoryMediaLibrary::new()));
        let many: Vec<VlcMlMedia> = (0..45)
            .map(|i| {
                make_media(
                    Some(&format!("Stream {i}")),
                    Some(&format!("https://example.org/{i}")),
                )
            })
            .collect();
        ml.borrow_mut().set_network_history(many, false);

        let ctrl = VlcRecentStreamsMenuController::init_with_submenu(
            RecentStreamsSubmenu::new(),
            Some(Rc::clone(&ml)),
        )
        .expect("init succeeds");

        // 30 items + 1 separator + 1 Clear Menu = 32
        assert_eq!(ctrl.submenu().items.len(), RECENT_STREAMS_MAX_RESULTS + 2);
    }
}
