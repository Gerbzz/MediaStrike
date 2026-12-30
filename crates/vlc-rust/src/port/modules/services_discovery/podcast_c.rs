//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/podcast.c`.
//!
//! Upstream provenance:
//! - Source: `modules/services_discovery/podcast.c` (Podcast services discovery module)
//! - Copyright (C) 2005-2009 the VideoLAN team
//! - Author: Antoine Cellerier
//! - License: GPL-2.0-or-later (`VLC_MODULE_LICENSE VLC_LICENSE_GPL_2_PLUS`)

use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

use crate::prelude::*;

/// Module identifier (`"podcast"`).
pub const PODCAST_MODULE_NAME: &str = "podcast";
/// Short name (`"Podcast"`).
pub const PODCAST_SHORTNAME: &str = "Podcast";
/// Human-readable module description (`"Podcasts"`).
pub const PODCAST_DESCRIPTION: &str = "Podcasts";
/// Module capability string (`"services_discovery"`).
pub const PODCAST_CAPABILITY: &str = "services_discovery";
/// Expected parent object typename (`"media-source-provider"`).
pub const PODCAST_PARENT_TYPENAME: &str = "media-source-provider";
/// Worker thread name (`"vlc-podcast"`).
pub const PODCAST_THREAD_NAME: &str = "vlc-podcast";

/// Configuration variable holding `|`-separated podcast feed URLs.
pub const CFG_PODCAST_URLS: &str = "podcast-urls";
/// Parent object variable receiving `"ADD:<url>"` or `"RM:<url>"` commands.
pub const VAR_PODCAST_REQUEST: &str = "podcast-request";

/// Configuration option label (`URLS_TEXT`).
pub const URLS_TEXT: &str = "Podcast URLs list";
/// Configuration option help text (`URLS_LONGTEXT`).
pub const URLS_LONGTEXT: &str =
    "Enter the list of podcasts to retrieve, separated by '|' (pipe).";

/// Services discovery category matching `SD_CAT_INTERNET`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ServicesDiscoveryCategory {
    Internet,
}

/// Module probe descriptor (`VLC_SD_PROBE_HELPER("podcast", "Podcasts", SD_CAT_INTERNET)`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PodcastModuleDescriptor {
    pub name: &'static str,
    pub shortname: &'static str,
    pub description: &'static str,
    pub capability: &'static str,
    pub category: ServicesDiscoveryCategory,
    pub config_urls_var: &'static str,
    pub request_var: &'static str,
}

/// Static module descriptor for the podcast services discovery plugin.
pub const PODCAST_MODULE_DESCRIPTOR: PodcastModuleDescriptor = PodcastModuleDescriptor {
    name: PODCAST_MODULE_NAME,
    shortname: PODCAST_SHORTNAME,
    description: PODCAST_DESCRIPTION,
    capability: PODCAST_CAPABILITY,
    category: ServicesDiscoveryCategory::Internet,
    config_urls_var: CFG_PODCAST_URLS,
    request_var: VAR_PODCAST_REQUEST,
};

/// Input item classification mirroring VLC's `ITEM_NET`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Net,
}

/// Directory input item created by `input_item_NewDirectory(uri, name, ITEM_NET)`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PodcastInputItem {
    /// Monotonic identity corresponding to VLC's `input_item_t *` pointer identity.
    pub id: u64,
    pub uri: String,
    pub name: String,
    pub item_type: InputItemType,
}

impl PodcastInputItem {
    /// Mirrors `input_item_NewDirectory(uri, name, ITEM_NET)`.
    pub fn new_directory(
        id: u64,
        uri: impl Into<String>,
        name: impl Into<String>,
        item_type: InputItemType,
    ) -> Self {
        Self {
            id,
            uri: uri.into(),
            name: name.into(),
            item_type,
        }
    }
}

/// Parsed `"podcast-request"` command (`"ADD:<url>"` or `"RM:<url>"`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum PodcastRequest {
    Add(String),
    Remove(String),
}

impl PodcastRequest {
    /// Parses a raw request string (`"ADD:<url>"` or `"RM:<url>"`).
    ///
    /// Mirrors `ParseRequest`: splits on the first `':'` and ignores strings
    /// without a colon or with an unrecognized verb.
    pub fn parse(raw: &str) -> Option<Self> {
        let (verb, url) = raw.split_once(':')?;
        match verb {
            "ADD" => Some(Self::Add(url.to_owned())),
            "RM" => Some(Self::Remove(url.to_owned())),
            _ => None,
        }
    }
}

/// Host environment callbacks for services discovery item events and config persistence.
pub trait PodcastHost: Send {
    /// Mirrors `var_InheritString(p_sd, "podcast-urls")`.
    fn inherit_urls(&mut self) -> Option<String>;

    /// Mirrors `config_PutPsz("podcast-urls", psz_urls)`.
    fn save_urls(&mut self, serialized_urls: &str);

    /// Mirrors `services_discovery_AddItem(p_sd, p_input)`.
    fn add_item(&mut self, item: &PodcastInputItem);

    /// Mirrors `services_discovery_RemoveItem(p_sd, p_input)`.
    fn remove_item(&mut self, item: &PodcastInputItem);
}

/// In-memory [`PodcastHost`] implementation for standalone testing and embedding.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct InMemoryPodcastHost {
    pub config_urls: Option<String>,
    pub active_items: Vec<PodcastInputItem>,
    pub added_history: Vec<PodcastInputItem>,
    pub removed_history: Vec<PodcastInputItem>,
    pub save_history: Vec<String>,
}

impl InMemoryPodcastHost {
    pub fn new(initial_urls: Option<impl Into<String>>) -> Self {
        Self {
            config_urls: initial_urls.map(Into::into),
            ..Self::default()
        }
    }
}

impl PodcastHost for InMemoryPodcastHost {
    fn inherit_urls(&mut self) -> Option<String> {
        self.config_urls.clone()
    }

    fn save_urls(&mut self, serialized_urls: &str) {
        self.config_urls = Some(serialized_urls.to_owned());
        self.save_history.push(serialized_urls.to_owned());
    }

    fn add_item(&mut self, item: &PodcastInputItem) {
        self.active_items.push(item.clone());
        self.added_history.push(item.clone());
    }

    fn remove_item(&mut self, item: &PodcastInputItem) {
        self.active_items.retain(|existing| existing.id != item.id);
        self.removed_history.push(item.clone());
    }
}

/// Core podcast discovery state mirroring `services_discovery_sys_t` URL and item tables.
#[derive(Debug, Default)]
pub struct PodcastState {
    urls: Vec<String>,
    items: Vec<PodcastInputItem>,
    next_item_id: u64,
}

impl PodcastState {
    pub fn new() -> Self {
        Self {
            urls: Vec::new(),
            items: Vec::new(),
            next_item_id: 1,
        }
    }

    pub fn urls(&self) -> &[String] {
        &self.urls
    }

    pub fn items(&self) -> &[PodcastInputItem] {
        &self.items
    }

    fn alloc_item(&mut self, url: &str) -> PodcastInputItem {
        let id = self.next_item_id;
        self.next_item_id = self.next_item_id.saturating_add(1);
        PodcastInputItem::new_directory(id, url, url, InputItemType::Net)
    }

    /// Mirrors `ParseUrls(services_discovery_t *p_sd, char *psz_urls)`.
    ///
    /// Reconciles the current URL/item list against a `'|'`-delimited string,
    /// reusing existing items for unchanged URLs, adding new items, and
    /// removing items that are no longer present.
    pub fn parse_urls(&mut self, raw_urls: Option<&str>, host: &mut dyn PodcastHost) {
        let mut new_urls = Vec::new();
        let mut new_items = Vec::new();

        if let Some(urls_str) = raw_urls {
            for token in urls_str.split('|') {
                if let Some(existing_idx) = self.urls.iter().position(|u| u == token) {
                    new_urls.push(self.urls[existing_idx].clone());
                    new_items.push(self.items[existing_idx].clone());
                } else {
                    new_urls.push(token.to_owned());
                    let item = self.alloc_item(token);
                    host.add_item(&item);
                    new_items.push(item);
                }
            }
        }

        // Delete removed items and signal the removal.
        for old_item in &self.items {
            let retained = new_items.iter().any(|kept| kept.id == old_item.id);
            if !retained {
                host.remove_item(old_item);
            }
        }

        self.urls = new_urls;
        self.items = new_items;
    }

    /// Mirrors `ParseRequest(services_discovery_t *p_sd, char *psz_request)`.
    pub fn parse_request(&mut self, raw_request: &str, host: &mut dyn PodcastHost) {
        let Some(req) = PodcastRequest::parse(raw_request) else {
            return;
        };

        match req {
            PodcastRequest::Add(url) => {
                if !self.urls.iter().any(|u| u == &url) {
                    self.urls.push(url.clone());
                    let item = self.alloc_item(&url);
                    host.add_item(&item);
                    self.items.push(item);
                    self.save_urls(host);
                }
            }
            PodcastRequest::Remove(url) => {
                if let Some(idx) = self.urls.iter().position(|u| u == &url) {
                    let removed = self.items.remove(idx);
                    self.urls.remove(idx);
                    host.remove_item(&removed);
                }
                self.save_urls(host);
            }
        }
    }

    /// Mirrors `SaveUrls(services_discovery_t *p_sd)`.
    pub fn save_urls(&self, host: &mut dyn PodcastHost) {
        let serialized = self.urls.join("|");
        host.save_urls(&serialized);
    }
}

#[derive(Debug, Default)]
struct RequestMailbox {
    dead: bool,
    pending_request: Option<String>,
}

/// Threaded podcast services discovery controller mirroring `Open`, `Close`, `Run`, and `Request`.
pub struct PodcastDiscovery {
    description: &'static str,
    mailbox: Arc<(Mutex<RequestMailbox>, Condvar)>,
    host: Arc<Mutex<Box<dyn PodcastHost>>>,
    state: Arc<Mutex<PodcastState>>,
    worker: Option<JoinHandle<()>>,
}

impl PodcastDiscovery {
    /// Mirrors `Open(vlc_object_t *p_this)`.
    ///
    /// Rejects parents whose typename is not `"media-source-provider"`, spawns
    /// the `"vlc-podcast"` worker thread, and loads initial `"podcast-urls"`.
    pub fn open(parent_typename: &str, host: Box<dyn PodcastHost>) -> VlcResult<Self> {
        if parent_typename != PODCAST_PARENT_TYPENAME {
            return Err(VlcError::Generic(format!(
                "unsupported parent typename '{parent_typename}', expected '{PODCAST_PARENT_TYPENAME}'"
            )));
        }

        let mailbox = Arc::new((Mutex::new(RequestMailbox::default()), Condvar::new()));
        let host = Arc::new(Mutex::new(host));
        let state = Arc::new(Mutex::new(PodcastState::new()));

        let thread_mailbox = Arc::clone(&mailbox);
        let thread_host = Arc::clone(&host);
        let thread_state = Arc::clone(&state);

        let worker = thread::Builder::new()
            .name(PODCAST_THREAD_NAME.to_owned())
            .spawn(move || Self::run_loop(thread_mailbox, thread_host, thread_state))
            .map_err(|err| VlcError::Generic(format!("failed to spawn {PODCAST_THREAD_NAME}: {err}")))?;

        Ok(Self {
            description: PODCAST_DESCRIPTION,
            mailbox,
            host,
            state,
            worker: Some(worker),
        })
    }

    pub fn description(&self) -> &'static str {
        self.description
    }

    /// Mirrors `Request(...)` variable callback for `"podcast-request"`.
    ///
    /// Non-empty `VlcValue::String` values overwrite any pending unconsumed
    /// request and wake the worker thread.
    pub fn request(&self, newval: &VlcValue) -> VlcResult<()> {
        if let VlcValue::String(s) = newval {
            if !s.is_empty() {
                let (lock, cond) = &*self.mailbox;
                let mut guard = lock
                    .lock()
                    .map_err(|_| VlcError::Generic("podcast lock poisoned".to_owned()))?;
                guard.pending_request = Some(s.clone());
                cond.notify_one();
            }
        }
        Ok(())
    }

    /// Snapshot of currently tracked URLs.
    pub fn urls_snapshot(&self) -> Vec<String> {
        self.state
            .lock()
            .map(|s| s.urls().to_vec())
            .unwrap_or_default()
    }

    /// Snapshot of currently tracked directory items.
    pub fn items_snapshot(&self) -> Vec<PodcastInputItem> {
        self.state
            .lock()
            .map(|s| s.items().to_vec())
            .unwrap_or_default()
    }

    /// Accesses the host under lock for inspection.
    pub fn with_host<R>(&self, f: impl FnOnce(&dyn PodcastHost) -> R) -> VlcResult<R> {
        let guard = self
            .host
            .lock()
            .map_err(|_| VlcError::Generic("podcast host lock poisoned".to_owned()))?;
        Ok(f(guard.as_ref()))
    }

    fn run_loop(
        mailbox: Arc<(Mutex<RequestMailbox>, Condvar)>,
        host: Arc<Mutex<Box<dyn PodcastHost>>>,
        state: Arc<Mutex<PodcastState>>,
    ) {
        {
            let initial_urls = host.lock().ok().and_then(|mut h| h.inherit_urls());
            if let (Ok(mut st), Ok(mut h)) = (state.lock(), host.lock()) {
                st.parse_urls(initial_urls.as_deref(), h.as_mut());
            }
        }

        let (lock, cond) = &*mailbox;
        loop {
            let req = {
                let mut guard = match lock.lock() {
                    Ok(g) => g,
                    Err(_) => break,
                };
                while guard.pending_request.is_none() && !guard.dead {
                    guard = match cond.wait(guard) {
                        Ok(g) => g,
                        Err(_) => return,
                    };
                }
                guard.pending_request.take()
            };

            let Some(request_str) = req else {
                break;
            };

            if let (Ok(mut st), Ok(mut h)) = (state.lock(), host.lock()) {
                st.parse_request(&request_str, h.as_mut());
            }
        }
    }

    /// Mirrors `Close(vlc_object_t *p_this)`.
    pub fn close(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        if let Some(handle) = self.worker.take() {
            let (lock, cond) = &*self.mailbox;
            if let Ok(mut guard) = lock.lock() {
                guard.dead = true;
                cond.notify_one();
            }
            let _ = handle.join();
        }
    }
}

impl Drop for PodcastDiscovery {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_urls_reuses_existing_adds_new_and_removes_stale() {
        let mut host = InMemoryPodcastHost::default();
        let mut state = PodcastState::new();

        state.parse_urls(
            Some("https://example.com/a.xml|https://example.com/b.xml"),
            &mut host,
        );
        assert_eq!(
            state.urls(),
            &[
                "https://example.com/a.xml".to_owned(),
                "https://example.com/b.xml".to_owned()
            ]
        );
        assert_eq!(host.active_items.len(), 2);
        let kept_b_id = state.items()[1].id;

        // Reconcile: 'a' removed, 'b' retained (same id, no duplicate AddItem), 'c' added.
        state.parse_urls(
            Some("https://example.com/b.xml|https://example.com/c.xml"),
            &mut host,
        );
        assert_eq!(
            state.urls(),
            &[
                "https://example.com/b.xml".to_owned(),
                "https://example.com/c.xml".to_owned()
            ]
        );
        assert_eq!(state.items()[0].id, kept_b_id);
        assert_eq!(host.added_history.len(), 3);
        assert_eq!(host.removed_history.len(), 1);
        assert_eq!(host.removed_history[0].uri, "https://example.com/a.xml");
        assert_eq!(host.active_items.len(), 2);

        // None clears everything.
        state.parse_urls(None, &mut host);
        assert!(state.urls().is_empty());
        assert!(host.active_items.is_empty());
        assert_eq!(host.removed_history.len(), 3);
    }

    #[test]
    fn parse_request_add_remove_dedup_and_save() {
        let mut host = InMemoryPodcastHost::default();
        let mut state = PodcastState::new();

        // Missing colon or unknown command is ignored.
        state.parse_request("INVALID", &mut host);
        state.parse_request("NOOP:https://example.com/feed.xml", &mut host);
        assert!(state.urls().is_empty());
        assert!(host.save_history.is_empty());

        // ADD new URL (colons inside the URL must be preserved).
        state.parse_request("ADD:https://example.com:8443/feed.xml", &mut host);
        assert_eq!(
            state.urls(),
            &["https://example.com:8443/feed.xml".to_owned()]
        );
        assert_eq!(host.config_urls.as_deref(), Some("https://example.com:8443/feed.xml"));

        // Duplicate ADD is a no-op (no duplicate item or extra save).
        state.parse_request("ADD:https://example.com:8443/feed.xml", &mut host);
        assert_eq!(host.added_history.len(), 1);
        assert_eq!(host.save_history.len(), 1);

        // Add second URL, then remove first.
        state.parse_request("ADD:https://example.com/two.xml", &mut host);
        assert_eq!(
            host.config_urls.as_deref(),
            Some("https://example.com:8443/feed.xml|https://example.com/two.xml")
        );

        state.parse_request("RM:https://example.com:8443/feed.xml", &mut host);
        assert_eq!(state.urls(), &["https://example.com/two.xml".to_owned()]);
        assert_eq!(host.removed_history.len(), 1);
        assert_eq!(host.config_urls.as_deref(), Some("https://example.com/two.xml"));
    }

    #[test]
    fn open_rejects_non_media_source_provider_and_closes_cleanly() {
        let host = Box::new(InMemoryPodcastHost::new(None::<String>));
        let err = match PodcastDiscovery::open("playlist", host) {
            Ok(_) => panic!("expected non media-source-provider parent to fail"),
            Err(e) => e,
        };
        assert!(matches!(err, VlcError::Generic(_)));

        let host_ok = Box::new(InMemoryPodcastHost::new(Some("https://example.com/init.xml")));
        let sd = PodcastDiscovery::open(PODCAST_PARENT_TYPENAME, host_ok)
            .expect("open should succeed for media-source-provider");
        assert_eq!(sd.description(), PODCAST_DESCRIPTION);
        // Empty string requests must be ignored cleanly.
        sd.request(&VlcValue::String(String::new())).unwrap();
        sd.close();
    }
}
