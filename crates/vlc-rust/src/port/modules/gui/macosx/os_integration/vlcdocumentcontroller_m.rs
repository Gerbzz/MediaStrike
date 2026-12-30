//! Pure-Rust port of `modules/gui/macosx/os-integration/VLCDocumentController.m`
//! from `videolan/vlc`.
//!
//! Copyright (C) 2016 VLC authors and VideoLAN
//! Original author: David Fuhrmann <david dot fuhrmann at googlemail dot com>
//!
//! Upstream provenance: GPL-2.0-or-later (compatible with MediaStrike's
//! LGPL-2.1-or-later / GPL-2.0-or-later VLC port).
//!
//! Models VLC's custom macOS `NSDocumentController` subclass
//! (`VLCDocumentController`), including early `+load` registration ahead of
//! the default document controller and `clearRecentDocuments:` handling that
//! clears both `recentlyPlayedMedia` (resume points) and
//! `recentlyPlayedMediaList` in user defaults before delegating to the
//! system recent-documents list.

use std::collections::HashMap;

use crate::prelude::*;

/// `NSUserDefaults` key storing the map of recently played media MRLs to
/// saved playback resume points (`@"recentlyPlayedMedia"`).
pub const RECENTLY_PLAYED_MEDIA_KEY: &str = "recentlyPlayedMedia";

/// `NSUserDefaults` key storing the ordered list of recently played media
/// items (`@"recentlyPlayedMediaList"`).
pub const RECENTLY_PLAYED_MEDIA_LIST_KEY: &str = "recentlyPlayedMediaList";

/// Diagnostic message logged via `msg_Dbg(getIntf(), ...)` when clearing
/// recent documents and resume points.
pub const CLEAR_RECENT_DOCUMENTS_LOG_MSG: &str = "Clear recent items list and resume points";

/// Typed entry stored in an `NSUserDefaults`-style preference store.
#[derive(Debug, Clone, PartialEq)]
pub enum UserDefaultsValue {
    /// Mirrors `NSDictionary` (e.g. `recentlyPlayedMedia` resume-point map).
    Dictionary(HashMap<String, VlcValue>),
    /// Mirrors `NSArray` (e.g. `recentlyPlayedMediaList`).
    Array(Vec<VlcValue>),
    /// Scalar preference value.
    Scalar(VlcValue),
}

/// Abstraction over macOS `NSUserDefaults` (`standardUserDefaults`).
pub trait UserDefaultsStore {
    /// Reads a preference value by key.
    fn get(&self, key: &str) -> Option<&UserDefaultsValue>;

    /// Sets or replaces a preference value for `key`.
    fn set(&mut self, key: &str, value: UserDefaultsValue);

    /// Convenience helper mirroring `[defaults setObject:[NSDictionary dictionary] forKey:key]`.
    fn set_empty_dictionary(&mut self, key: &str) {
        self.set(key, UserDefaultsValue::Dictionary(HashMap::new()));
    }

    /// Convenience helper mirroring `[defaults setObject:[NSArray array] forKey:key]`.
    fn set_empty_array(&mut self, key: &str) {
        self.set(key, UserDefaultsValue::Array(Vec::new()));
    }
}

/// In-memory `NSUserDefaults` implementation for pure-Rust state management
/// and deterministic testing.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InMemoryUserDefaults {
    entries: HashMap<String, UserDefaultsValue>,
}

impl InMemoryUserDefaults {
    /// Creates an empty user defaults store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of stored preference keys.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no preference keys are stored.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

impl UserDefaultsStore for InMemoryUserDefaults {
    fn get(&self, key: &str) -> Option<&UserDefaultsValue> {
        self.entries.get(key)
    }

    fn set(&mut self, key: &str, value: UserDefaultsValue) {
        self.entries.insert(key.to_owned(), value);
    }
}

/// Host abstraction representing `[super clearRecentDocuments:sender]` and
/// VLC interface debug logging (`msg_Dbg(getIntf(), ...)`).
pub trait RecentDocumentsHost {
    /// Emits a debug log line for the active VLC interface (`msg_Dbg`).
    fn log_debug(&mut self, message: &str);

    /// Clears the underlying OS / superclass recent-documents list
    /// (`[super clearRecentDocuments:sender]`).
    fn super_clear_recent_documents(&mut self, sender: Option<&str>) -> VlcResult<()>;
}

/// In-memory host capturing `msg_Dbg` messages and `[super clearRecentDocuments:]`
/// state transitions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InMemoryDocumentControllerHost {
    /// System recent document paths/MRLs managed by the superclass.
    pub system_recent_documents: Vec<String>,
    /// Recorded debug messages emitted via `log_debug`.
    pub debug_logs: Vec<String>,
    /// Senders passed to `super_clear_recent_documents`.
    pub cleared_by_senders: Vec<Option<String>>,
}

impl InMemoryDocumentControllerHost {
    /// Creates a new host pre-populated with system recent document entries.
    pub fn with_recent_documents(docs: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            system_recent_documents: docs.into_iter().map(Into::into).collect(),
            debug_logs: Vec::new(),
            cleared_by_senders: Vec::new(),
        }
    }
}

impl RecentDocumentsHost for InMemoryDocumentControllerHost {
    fn log_debug(&mut self, message: &str) {
        self.debug_logs.push(message.to_owned());
    }

    fn super_clear_recent_documents(&mut self, sender: Option<&str>) -> VlcResult<()> {
        self.system_recent_documents.clear();
        self.cleared_by_senders.push(sender.map(ToOwned::to_owned));
        Ok(())
    }
}

/// Kind of shared `NSDocumentController` registered for the application.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DocumentControllerKind {
    /// Custom `VLCDocumentController` installed before AppKit creates the default.
    CustomVlc,
    /// Fallback system `NSDocumentController`.
    DefaultSystem,
}

/// Models Cocoa's first-created-wins `NSDocumentController` shared singleton
/// lifecycle targeted by `+ (void)load` in `VLCDocumentController.m`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocumentControllerRegistry {
    active_kind: Option<DocumentControllerKind>,
    vlc_controller: Option<VlcDocumentController>,
}

impl DocumentControllerRegistry {
    /// Creates an uninitialized document controller registry.
    pub const fn new() -> Self {
        Self {
            active_kind: None,
            vlc_controller: None,
        }
    }

    /// Mirrors `+ (void)load`: instantiates `VLCDocumentController` early so it
    /// becomes the shared controller unless one was already registered first.
    ///
    /// Returns `true` if `VLCDocumentController` won registration as the shared
    /// application document controller.
    pub fn load_vlc_controller(&mut self) -> bool {
        if self.active_kind.is_some() {
            return matches!(self.active_kind, Some(DocumentControllerKind::CustomVlc));
        }
        self.active_kind = Some(DocumentControllerKind::CustomVlc);
        self.vlc_controller = Some(VlcDocumentController::load());
        true
    }

    /// Mirrors AppKit lazily creating the default `NSDocumentController` if no
    /// custom subclass was registered beforehand.
    pub fn ensure_default_controller(&mut self) -> DocumentControllerKind {
        *self.active_kind.get_or_insert(DocumentControllerKind::DefaultSystem)
    }

    /// Returns the currently registered shared controller kind, if initialized.
    pub const fn active_kind(&self) -> Option<DocumentControllerKind> {
        self.active_kind
    }

    /// Returns a reference to the active `VLCDocumentController`, if registered.
    pub const fn vlc_controller(&self) -> Option<&VlcDocumentController> {
        self.vlc_controller.as_ref()
    }
}

/// Pure-Rust representation of `VLCDocumentController` (`NSDocumentController`
/// subclass in `modules/gui/macosx/os-integration/VLCDocumentController.m`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcDocumentController {
    initialized: bool,
}

impl VlcDocumentController {
    /// Creates and initializes a `VLCDocumentController` (`[[VLCDocumentController alloc] init]`).
    pub const fn new() -> Self {
        Self { initialized: true }
    }

    /// Mirrors `+ (void)load`, creating an initialized controller instance.
    pub const fn load() -> Self {
        Self::new()
    }

    /// Returns `true` once `init` has completed.
    pub const fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// Ports `- (IBAction)clearRecentDocuments:(id)sender`.
    ///
    /// 1. Logs `"Clear recent items list and resume points"` (`msg_Dbg`).
    /// 2. Resets `"recentlyPlayedMedia"` to an empty dictionary.
    /// 3. Resets `"recentlyPlayedMediaList"` to an empty array.
    /// 4. Calls `[super clearRecentDocuments:sender]`.
    pub fn clear_recent_documents(
        &self,
        defaults: &mut dyn UserDefaultsStore,
        host: &mut dyn RecentDocumentsHost,
        sender: Option<&str>,
    ) -> VlcResult<()> {
        if !self.initialized {
            return Err(VlcError::NoObj);
        }

        host.log_debug(CLEAR_RECENT_DOCUMENTS_LOG_MSG);
        defaults.set_empty_dictionary(RECENTLY_PLAYED_MEDIA_KEY);
        defaults.set_empty_array(RECENTLY_PLAYED_MEDIA_LIST_KEY);
        host.super_clear_recent_documents(sender)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_registers_custom_controller_before_default() {
        let mut registry = DocumentControllerRegistry::new();
        assert_eq!(registry.active_kind(), None);

        assert!(registry.load_vlc_controller());
        assert_eq!(registry.active_kind(), Some(DocumentControllerKind::CustomVlc));
        assert!(registry.vlc_controller().is_some_and(VlcDocumentController::is_initialized));

        // Subsequent default creation keeps CustomVlc as the shared controller.
        assert_eq!(
            registry.ensure_default_controller(),
            DocumentControllerKind::CustomVlc
        );
    }

    #[test]
    fn late_load_does_not_override_existing_default_controller() {
        let mut registry = DocumentControllerRegistry::new();
        assert_eq!(
            registry.ensure_default_controller(),
            DocumentControllerKind::DefaultSystem
        );
        assert!(!registry.load_vlc_controller());
        assert_eq!(
            registry.active_kind(),
            Some(DocumentControllerKind::DefaultSystem)
        );
        assert_eq!(registry.vlc_controller(), None);
    }

    #[test]
    fn clear_recent_documents_resets_resume_points_list_and_super() {
        let controller = VlcDocumentController::load();
        let mut defaults = InMemoryUserDefaults::new();

        let mut resume_map = HashMap::new();
        resume_map.insert("file:///movie.mkv".to_owned(), VlcValue::Int(42_000));
        defaults.set(
            RECENTLY_PLAYED_MEDIA_KEY,
            UserDefaultsValue::Dictionary(resume_map),
        );
        defaults.set(
            RECENTLY_PLAYED_MEDIA_LIST_KEY,
            UserDefaultsValue::Array(vec![VlcValue::String("file:///movie.mkv".to_owned())]),
        );
        defaults.set(
            "unrelatedPreference",
            UserDefaultsValue::Scalar(VlcValue::Bool(true)),
        );

        let mut host = InMemoryDocumentControllerHost::with_recent_documents([
            "file:///movie.mkv",
            "file:///clip.mp4",
        ]);

        controller
            .clear_recent_documents(&mut defaults, &mut host, Some("ClearMenuAction"))
            .expect("clear_recent_documents should succeed");

        assert_eq!(
            defaults.get(RECENTLY_PLAYED_MEDIA_KEY),
            Some(&UserDefaultsValue::Dictionary(HashMap::new()))
        );
        assert_eq!(
            defaults.get(RECENTLY_PLAYED_MEDIA_LIST_KEY),
            Some(&UserDefaultsValue::Array(Vec::new()))
        );
        assert_eq!(
            defaults.get("unrelatedPreference"),
            Some(&UserDefaultsValue::Scalar(VlcValue::Bool(true)))
        );
        assert!(host.system_recent_documents.is_empty());
        assert_eq!(host.debug_logs, vec![CLEAR_RECENT_DOCUMENTS_LOG_MSG]);
        assert_eq!(
            host.cleared_by_senders,
            vec![Some("ClearMenuAction".to_owned())]
        );
    }

    #[test]
    fn clear_recent_documents_propagates_super_error_after_clearing_defaults() {
        struct FailingHost {
            logs: Vec<String>,
        }

        impl RecentDocumentsHost for FailingHost {
            fn log_debug(&mut self, message: &str) {
                self.logs.push(message.to_owned());
            }

            fn super_clear_recent_documents(&mut self, _sender: Option<&str>) -> VlcResult<()> {
                Err(VlcError::Generic("super clear failed".to_owned()))
            }
        }

        let controller = VlcDocumentController::new();
        let mut defaults = InMemoryUserDefaults::new();
        let mut host = FailingHost { logs: Vec::new() };

        let err = controller
            .clear_recent_documents(&mut defaults, &mut host, None)
            .expect_err("super failure should propagate");
        assert_eq!(err, VlcError::Generic("super clear failed".to_owned()));
        assert_eq!(host.logs, vec![CLEAR_RECENT_DOCUMENTS_LOG_MSG]);
        assert_eq!(
            defaults.get(RECENTLY_PLAYED_MEDIA_KEY),
            Some(&UserDefaultsValue::Dictionary(HashMap::new()))
        );
        assert_eq!(
            defaults.get(RECENTLY_PLAYED_MEDIA_LIST_KEY),
            Some(&UserDefaultsValue::Array(Vec::new()))
        );
    }
}
