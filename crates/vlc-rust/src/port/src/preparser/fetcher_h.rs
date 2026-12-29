//! Pure-Rust port of `videolan/vlc` `src/preparser/fetcher.h`.
//!
//! Original C header:
//! - Copyright (C) 1999-2008 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar <sam@zoy.org>, Clément Stenac <zorglub@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Declares the asynchronous album-art fetcher interface (`input_fetcher_t`),
//! completion callbacks (`input_fetcher_callbacks_t`), and lifecycle functions
//! (`input_fetcher_New`, `input_fetcher_Push`, `input_fetcher_Delete`).

use std::collections::VecDeque;
use std::fmt;
use std::sync::Arc;

use crate::prelude::*;

/// Preparser flag requesting local album-art metadata fetching
/// (`VLC_PREPARSER_TYPE_FETCHMETA_LOCAL`).
pub const VLC_PREPARSER_TYPE_FETCHMETA_LOCAL: u32 = 0x02;

/// Preparser flag requesting network album-art metadata fetching
/// (`VLC_PREPARSER_TYPE_FETCHMETA_NET`).
pub const VLC_PREPARSER_TYPE_FETCHMETA_NET: u32 = 0x04;

/// Combined local and network metadata fetching flags
/// (`VLC_PREPARSER_TYPE_FETCHMETA_ALL`).
pub const VLC_PREPARSER_TYPE_FETCHMETA_ALL: u32 =
    VLC_PREPARSER_TYPE_FETCHMETA_LOCAL | VLC_PREPARSER_TYPE_FETCHMETA_NET;

/// Preparser option allowing user interaction during fetching
/// (`VLC_PREPARSER_OPTION_INTERACT`).
pub const VLC_PREPARSER_OPTION_INTERACT: u32 = 0x1000;

/// Preparser option allowing subitem expansion (`VLC_PREPARSER_OPTION_SUBITEMS`).
pub const VLC_PREPARSER_OPTION_SUBITEMS: u32 = 0x2000;

/// Execution domain selected for an art fetch request.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FetchDomain {
    /// Local filesystem / embedded art search executor.
    Local,
    /// Network / remote art search executor.
    Network,
}

/// Minimal input item representation retained by the fetcher (`input_item_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FetchInputItem {
    /// Media URI or path.
    pub uri: String,
    /// Display name of the input item.
    pub name: String,
    /// Metadata dictionary associated with the item.
    pub meta: VlcMeta,
}

impl FetchInputItem {
    /// Creates a new input item with the given URI and name.
    pub fn new(uri: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            meta: VlcMeta::new(),
        }
    }

    /// Returns the `artwork_url` metadata field if present.
    pub fn artwork_url(&self) -> Option<&str> {
        self.meta.get("artwork_url")
    }
}

/// Callback signature invoked when art fetching ends for an item.
pub type ArtFetchEndedFn = Arc<dyn Fn(&FetchInputItem, bool) + Send + Sync>;

/// Fetcher callback table (`input_fetcher_callbacks_t`).
#[derive(Clone, Default)]
pub struct InputFetcherCallbacks {
    /// Invoked once when an art fetch request completes or is cancelled.
    pub on_art_fetch_ended: Option<ArtFetchEndedFn>,
}

impl InputFetcherCallbacks {
    /// Creates an empty callback table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a callback table with an `on_art_fetch_ended` handler.
    pub fn with_on_art_fetch_ended<F>(handler: F) -> Self
    where
        F: Fn(&FetchInputItem, bool) + Send + Sync + 'static,
    {
        Self {
            on_art_fetch_ended: Some(Arc::new(handler)),
        }
    }

    /// Dispatches `on_art_fetch_ended` if registered.
    pub fn notify_ended(&self, item: &FetchInputItem, fetched: bool) {
        if let Some(cb) = &self.on_art_fetch_ended {
            cb(item, fetched);
        }
    }
}

impl fmt::Debug for InputFetcherCallbacks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InputFetcherCallbacks")
            .field("has_on_art_fetch_ended", &self.on_art_fetch_ended.is_some())
            .finish()
    }
}

/// Queued art-fetch task retaining the target `FetchInputItem`.
#[derive(Debug, Clone)]
pub struct FetchTask {
    /// Retained reference to the target input item.
    pub item: Arc<FetchInputItem>,
    /// Bitwise combination of `VLC_PREPARSER_TYPE_FETCHMETA_*` and `VLC_PREPARSER_OPTION_*`.
    pub options: u32,
    /// Executor domain assigned to this task.
    pub domain: FetchDomain,
    /// Completion callbacks.
    pub callbacks: InputFetcherCallbacks,
}

/// Fetcher state (`input_fetcher_t`).
///
/// Retrieves album art metadata for queued input items and retains each
/// pushed item until fetching completes or the fetcher is destroyed.
#[derive(Debug)]
pub struct InputFetcher {
    request_type: u32,
    local_enabled: bool,
    network_enabled: bool,
    pending: VecDeque<FetchTask>,
}

impl InputFetcher {
    /// Creates a new fetcher configured for the requested `request_type` flags
    /// (`input_fetcher_New`).
    ///
    /// `request_type` is a bitwise combination of
    /// [`VLC_PREPARSER_TYPE_FETCHMETA_LOCAL`] and
    /// [`VLC_PREPARSER_TYPE_FETCHMETA_NET`].
    pub fn new(request_type: u32) -> Self {
        Self {
            request_type,
            local_enabled: (request_type & VLC_PREPARSER_TYPE_FETCHMETA_LOCAL) != 0,
            network_enabled: (request_type & VLC_PREPARSER_TYPE_FETCHMETA_NET) != 0,
            pending: VecDeque::new(),
        }
    }

    /// Returns the `request_type` mask configured at creation.
    pub const fn request_type(&self) -> u32 {
        self.request_type
    }

    /// Returns `true` if local art fetching is enabled.
    pub const fn has_local_executor(&self) -> bool {
        self.local_enabled
    }

    /// Returns `true` if network art fetching is enabled.
    pub const fn has_network_executor(&self) -> bool {
        self.network_enabled
    }

    /// Returns the number of currently retained pending tasks.
    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    /// Enqueues an input item to have its album art fetched (`input_fetcher_Push`).
    ///
    /// The `item` is retained (`Arc::clone`) until fetching finishes or the
    /// fetcher is destroyed. Returns `Err(VlcError::InvalidArg)` if `options`
    /// lacks a `VLC_PREPARSER_TYPE_FETCHMETA_*` bit or requests a domain that
    /// was not enabled in [`InputFetcher::new`].
    pub fn push(
        &mut self,
        item: Arc<FetchInputItem>,
        options: u32,
        callbacks: InputFetcherCallbacks,
    ) -> VlcResult<()> {
        if (options & VLC_PREPARSER_TYPE_FETCHMETA_ALL) == 0 {
            return Err(VlcError::InvalidArg(
                "options must include VLC_PREPARSER_TYPE_FETCHMETA_LOCAL or VLC_PREPARSER_TYPE_FETCHMETA_NET".into(),
            ));
        }

        let want_local = (options & VLC_PREPARSER_TYPE_FETCHMETA_LOCAL) != 0;
        let want_net = (options & VLC_PREPARSER_TYPE_FETCHMETA_NET) != 0;

        if want_local && !self.local_enabled {
            return Err(VlcError::InvalidArg(
                "local art fetching requested but local executor is not enabled".into(),
            ));
        }
        if want_net && !self.network_enabled {
            return Err(VlcError::InvalidArg(
                "network art fetching requested but network executor is not enabled".into(),
            ));
        }

        let domain = if want_local {
            FetchDomain::Local
        } else {
            FetchDomain::Network
        };

        self.pending.push_back(FetchTask {
            item,
            options,
            domain,
            callbacks,
        });
        Ok(())
    }

    /// Pops the next queued task and resolves it using `resolver`.
    ///
    /// Returns `Some(fetched)` if a task was processed, or `None` if the queue
    /// is empty. Invokes `on_art_fetch_ended` before releasing the item.
    pub fn process_next<F>(&mut self, mut resolver: F) -> Option<bool>
    where
        F: FnMut(&FetchInputItem, FetchDomain, u32) -> bool,
    {
        let task = self.pending.pop_front()?;
        let fetched = resolver(&task.item, task.domain, task.options);
        task.callbacks.notify_ended(&task.item, fetched);
        Some(fetched)
    }

    /// Cancels all pending tasks, notifying their callbacks with `fetched = false`
    /// and releasing all retained items.
    pub fn cancel_all(&mut self) -> usize {
        let mut cancelled = 0usize;
        while let Some(task) = self.pending.pop_front() {
            task.callbacks.notify_ended(&task.item, false);
            cancelled += 1;
        }
        cancelled
    }

    /// Destroys the fetcher and releases all pending items (`input_fetcher_Delete`).
    pub fn delete(mut self) {
        self.cancel_all();
    }
}

impl Drop for InputFetcher {
    fn drop(&mut self) {
        self.cancel_all();
    }
}

/// Type alias matching upstream C `input_fetcher_t`.
#[allow(non_camel_case_types)]
pub type input_fetcher_t = InputFetcher;

/// Type alias matching upstream C `input_fetcher_callbacks_t`.
#[allow(non_camel_case_types)]
pub type input_fetcher_callbacks_t = InputFetcherCallbacks;

/// C-style constructor wrapper for [`InputFetcher::new`] (`input_fetcher_New`).
pub fn input_fetcher_new(request_type: u32) -> InputFetcher {
    InputFetcher::new(request_type)
}

/// C-style enqueue wrapper for [`InputFetcher::push`] (`input_fetcher_Push`).
pub fn input_fetcher_push(
    fetcher: &mut InputFetcher,
    item: Arc<FetchInputItem>,
    options: u32,
    callbacks: InputFetcherCallbacks,
) -> VlcResult<()> {
    fetcher.push(item, options, callbacks)
}

/// C-style destructor wrapper for [`InputFetcher::delete`] (`input_fetcher_Delete`).
pub fn input_fetcher_delete(fetcher: InputFetcher) {
    fetcher.delete();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn flags_and_executors_match_upstream_constants() {
        assert_eq!(VLC_PREPARSER_TYPE_FETCHMETA_LOCAL, 0x02);
        assert_eq!(VLC_PREPARSER_TYPE_FETCHMETA_NET, 0x04);
        assert_eq!(VLC_PREPARSER_TYPE_FETCHMETA_ALL, 0x06);

        let local_only = input_fetcher_new(VLC_PREPARSER_TYPE_FETCHMETA_LOCAL);
        assert!(local_only.has_local_executor());
        assert!(!local_only.has_network_executor());
        assert_eq!(local_only.request_type(), VLC_PREPARSER_TYPE_FETCHMETA_LOCAL);

        let both = InputFetcher::new(VLC_PREPARSER_TYPE_FETCHMETA_ALL);
        assert!(both.has_local_executor());
        assert!(both.has_network_executor());
    }

    #[test]
    fn push_validates_options_and_configured_domains() {
        let mut fetcher = InputFetcher::new(VLC_PREPARSER_TYPE_FETCHMETA_LOCAL);
        let item = Arc::new(FetchInputItem::new("file:///music/track.flac", "Track"));

        // Missing FETCHMETA flag fails.
        let err = fetcher
            .push(Arc::clone(&item), 0, InputFetcherCallbacks::new())
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        // Requesting network fetch when only local is enabled fails.
        let err = fetcher
            .push(
                Arc::clone(&item),
                VLC_PREPARSER_TYPE_FETCHMETA_NET,
                InputFetcherCallbacks::new(),
            )
            .unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));

        // Valid local push retains item until processed or deleted.
        fetcher
            .push(
                Arc::clone(&item),
                VLC_PREPARSER_TYPE_FETCHMETA_LOCAL,
                InputFetcherCallbacks::new(),
            )
            .unwrap();
        assert_eq!(fetcher.pending_count(), 1);
        assert_eq!(Arc::strong_count(&item), 2);
    }

    #[test]
    fn process_next_selects_domain_and_notifies_callback() {
        let mut fetcher = InputFetcher::new(VLC_PREPARSER_TYPE_FETCHMETA_ALL);
        let mut item = FetchInputItem::new("https://example.org/song.mp3", "Song");
        item.meta.set("artwork_url", "https://example.org/cover.jpg");
        let item = Arc::new(item);

        let fetched_hits = Arc::new(AtomicUsize::new(0));
        let hits_clone = Arc::clone(&fetched_hits);
        let cbs = InputFetcherCallbacks::with_on_art_fetch_ended(move |it, fetched| {
            if fetched && it.artwork_url() == Some("https://example.org/cover.jpg") {
                hits_clone.fetch_add(1, Ordering::SeqCst);
            }
        });

        input_fetcher_push(&mut fetcher, Arc::clone(&item), VLC_PREPARSER_TYPE_FETCHMETA_NET, cbs)
            .unwrap();

        let result = fetcher.process_next(|_it, domain, opts| {
            assert_eq!(domain, FetchDomain::Network);
            assert_eq!(opts, VLC_PREPARSER_TYPE_FETCHMETA_NET);
            true
        });

        assert_eq!(result, Some(true));
        assert_eq!(fetcher.pending_count(), 0);
        assert_eq!(fetched_hits.load(Ordering::SeqCst), 1);
        assert_eq!(Arc::strong_count(&item), 1);
    }

    #[test]
    fn delete_cancels_pending_items_and_releases_references() {
        let mut fetcher = InputFetcher::new(VLC_PREPARSER_TYPE_FETCHMETA_ALL);
        let item1 = Arc::new(FetchInputItem::new("file:///a.mp3", "A"));
        let item2 = Arc::new(FetchInputItem::new("file:///b.mp3", "B"));

        let cancelled_count = Arc::new(AtomicUsize::new(0));
        let c1 = Arc::clone(&cancelled_count);
        let c2 = Arc::clone(&cancelled_count);

        fetcher
            .push(
                Arc::clone(&item1),
                VLC_PREPARSER_TYPE_FETCHMETA_LOCAL,
                InputFetcherCallbacks::with_on_art_fetch_ended(move |_, fetched| {
                    assert!(!fetched);
                    c1.fetch_add(1, Ordering::SeqCst);
                }),
            )
            .unwrap();

        fetcher
            .push(
                Arc::clone(&item2),
                VLC_PREPARSER_TYPE_FETCHMETA_ALL,
                InputFetcherCallbacks::with_on_art_fetch_ended(move |_, fetched| {
                    assert!(!fetched);
                    c2.fetch_add(1, Ordering::SeqCst);
                }),
            )
            .unwrap();

        assert_eq!(Arc::strong_count(&item1), 2);
        assert_eq!(Arc::strong_count(&item2), 2);

        input_fetcher_delete(fetcher);

        assert_eq!(cancelled_count.load(Ordering::SeqCst), 2);
        assert_eq!(Arc::strong_count(&item1), 1);
        assert_eq!(Arc::strong_count(&item2), 1);
    }
}
