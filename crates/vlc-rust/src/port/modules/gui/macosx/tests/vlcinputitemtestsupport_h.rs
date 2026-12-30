//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/tests/VLCInputItemTestSupport.h`.
//!
//! Upstream source: `modules/gui/macosx/tests/VLCInputItemTestSupport.h`
//! Copyright (C) 2026 VLC authors and VideoLAN
//!
//! License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`),
//! matching upstream `VLCInputItemTestSupport.h` (dual-provenance compatible
//! with `LGPL-2.1-or-later` / `GPL-2.0-or-later` in MediaStrike).
//!
//! Provides Cocoa-independent pure-Rust declarations and thread-safe test
//! state corresponding to the `VLCInputItemTestSupport` test harness:
//! - `vlc_input_item_test_set_quick_look_image` (`VLCInputItemTestSetQuickLookImage`)
//! - `vlc_input_item_test_set_workspace_image` (`VLCInputItemTestSetWorkspaceImage`)
//! - `vlc_input_item_test_set_artist_name` (`VLCInputItemTestSetArtistName`)
//! - `vlc_input_item_test_set_interface` (`VLCInputItemTestSetInterface`)
//! - `vlc_input_item_test_reset_app_kit_state` (`VLCInputItemTestResetAppKitState`)
//! - `vlc_input_item_test_did_reveal` (`VLCInputItemTestDidReveal`)
//! - `vlc_input_item_test_revealed_urls` (`VLCInputItemTestRevealedURLs`)
//! - `vlc_input_item_test_did_reload` (`VLCInputItemTestDidReload`)

use std::sync::Mutex;

use crate::prelude::*;

/// Pure-Rust representation of an AppKit `NSImage` used in macOS input-item tests.
#[derive(Debug, Clone, PartialEq)]
pub struct NsImage {
    pub width: f64,
    pub height: f64,
    pub name: Option<String>,
}

impl NsImage {
    /// Creates an image descriptor with the given point dimensions.
    pub fn new(width: f64, height: f64) -> Self {
        Self {
            width,
            height,
            name: None,
        }
    }

    /// Creates a named image descriptor with the given point dimensions.
    pub fn named(name: impl Into<String>, width: f64, height: f64) -> Self {
        Self {
            width,
            height,
            name: Some(name.into()),
        }
    }
}

/// Pure-Rust representation of a Foundation `NSURL` used for revealed-item tracking.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct NsUrl {
    pub absolute_string: String,
}

impl NsUrl {
    /// Wraps a raw URL string.
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            absolute_string: url.into(),
        }
    }

    /// Constructs a `file://` URL from a local filesystem path string.
    pub fn file_url_with_path(path: impl AsRef<str>) -> Self {
        let p = path.as_ref();
        if p.starts_with("file://") {
            Self::new(p)
        } else {
            Self::new(format!("file://{p}"))
        }
    }

    /// Returns the URL string slice.
    pub fn as_str(&self) -> &str {
        &self.absolute_string
    }
}

/// Pure-Rust placeholder for VLC's `intf_thread_t` interface handle.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct IntfThread {
    pub id: u64,
    pub module_name: String,
    pub start_tick: VlcTick,
}

impl Default for IntfThread {
    fn default() -> Self {
        Self {
            id: 0,
            module_name: String::from("macosx"),
            start_tick: VLC_TICK_INVALID,
        }
    }
}

impl IntfThread {
    /// Creates a new interface thread descriptor.
    pub fn new(id: u64, module_name: impl Into<String>) -> Self {
        Self {
            id,
            module_name: module_name.into(),
            start_tick: VLC_TICK_0,
        }
    }
}

/// Encapsulated state for `VLCInputItem` macOS unit test stubs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcInputItemTestState {
    quick_look_image: Option<NsImage>,
    workspace_image: Option<NsImage>,
    artist_name: Option<String>,
    interface_thread: Option<IntfThread>,
    did_reveal: bool,
    revealed_urls: Vec<NsUrl>,
    did_reload: bool,
}

impl VlcInputItemTestState {
    /// Creates a fresh empty test support state.
    pub const fn new() -> Self {
        Self {
            quick_look_image: None,
            workspace_image: None,
            artist_name: None,
            interface_thread: None,
            did_reveal: false,
            revealed_urls: Vec::new(),
            did_reload: false,
        }
    }

    /// Sets or clears the stubbed QuickLook preview image.
    pub fn set_quick_look_image(&mut self, image: Option<NsImage>) {
        self.quick_look_image = image;
    }

    /// Returns the currently configured QuickLook preview image, if any.
    pub fn quick_look_image(&self) -> Option<&NsImage> {
        self.quick_look_image.as_ref()
    }

    /// Sets or clears the stubbed `NSWorkspace` file icon image.
    pub fn set_workspace_image(&mut self, image: Option<NsImage>) {
        self.workspace_image = image;
    }

    /// Returns the currently configured `NSWorkspace` file icon image, if any.
    pub fn workspace_image(&self) -> Option<&NsImage> {
        self.workspace_image.as_ref()
    }

    /// Sets or clears the stubbed `VLCLibraryNameCache` artist name.
    pub fn set_artist_name(&mut self, artist_name: Option<&str>) {
        self.artist_name = artist_name.map(str::to_owned);
    }

    /// Returns the currently configured artist name, if any.
    pub fn artist_name(&self) -> Option<&str> {
        self.artist_name.as_deref()
    }

    /// Sets or clears the stubbed `intf_thread_t` returned by `getIntf()`.
    pub fn set_interface(&mut self, interface_thread: Option<IntfThread>) {
        self.interface_thread = interface_thread;
    }

    /// Returns the currently configured interface thread, if any.
    pub fn interface(&self) -> Option<&IntfThread> {
        self.interface_thread.as_ref()
    }

    /// Resets AppKit-related stub state (`quick_look_image`, `workspace_image`,
    /// `artist_name`, `did_reveal`, `revealed_urls`, `did_reload`), preserving
    /// `interface_thread` to match upstream `VLCInputItemTestResetAppKitState`.
    pub fn reset_app_kit_state(&mut self) {
        self.quick_look_image = None;
        self.workspace_image = None;
        self.artist_name = None;
        self.did_reveal = false;
        self.revealed_urls.clear();
        self.did_reload = false;
    }

    /// Records a Finder/file-viewer reveal action with the given URLs.
    pub fn record_reveal(&mut self, urls: impl IntoIterator<Item = NsUrl>) {
        self.did_reveal = true;
        self.revealed_urls.extend(urls);
    }

    /// Records a media-library folder reload request.
    pub fn record_reload(&mut self) {
        self.did_reload = true;
    }

    /// Returns whether `activateFileViewerSelectingURLs:` was triggered since the last reset.
    pub fn did_reveal(&self) -> bool {
        self.did_reveal
    }

    /// Returns a cloned snapshot of URLs revealed since the last reset.
    pub fn revealed_urls(&self) -> Vec<NsUrl> {
        self.revealed_urls.clone()
    }

    /// Returns whether `reloadMediaLibraryFoldersForInputItems:` was triggered since the last reset.
    pub fn did_reload(&self) -> bool {
        self.did_reload
    }
}

static TEST_STATE: Mutex<VlcInputItemTestState> = Mutex::new(VlcInputItemTestState::new());

fn with_state<R>(f: impl FnOnce(&mut VlcInputItemTestState) -> R) -> R {
    let mut guard = TEST_STATE.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut guard)
}

/// Rust counterpart of `void VLCInputItemTestSetQuickLookImage(NSImage * _Nullable image)`.
pub fn vlc_input_item_test_set_quick_look_image(image: Option<NsImage>) {
    with_state(|state| state.set_quick_look_image(image));
}

/// Rust counterpart of `void VLCInputItemTestSetWorkspaceImage(NSImage * _Nullable image)`.
pub fn vlc_input_item_test_set_workspace_image(image: Option<NsImage>) {
    with_state(|state| state.set_workspace_image(image));
}

/// Rust counterpart of `void VLCInputItemTestSetArtistName(NSString * _Nullable artistName)`.
pub fn vlc_input_item_test_set_artist_name(artist_name: Option<&str>) {
    with_state(|state| state.set_artist_name(artist_name));
}

/// Rust counterpart of `void VLCInputItemTestSetInterface(intf_thread_t * _Nullable interfaceThread)`.
pub fn vlc_input_item_test_set_interface(interface_thread: Option<IntfThread>) {
    with_state(|state| state.set_interface(interface_thread));
}

/// Rust counterpart of `void VLCInputItemTestResetAppKitState(void)`.
pub fn vlc_input_item_test_reset_app_kit_state() {
    with_state(|state| state.reset_app_kit_state());
}

/// Rust counterpart of `BOOL VLCInputItemTestDidReveal(void)`.
pub fn vlc_input_item_test_did_reveal() -> bool {
    with_state(|state| state.did_reveal())
}

/// Rust counterpart of `NSArray<NSURL *> * _Nonnull VLCInputItemTestRevealedURLs(void)`.
pub fn vlc_input_item_test_revealed_urls() -> Vec<NsUrl> {
    with_state(|state| state.revealed_urls())
}

/// Rust counterpart of `BOOL VLCInputItemTestDidReload(void)`.
pub fn vlc_input_item_test_did_reload() -> bool {
    with_state(|state| state.did_reload())
}

/// Returns a full snapshot of the global test support state.
pub fn vlc_input_item_test_state_snapshot() -> VlcInputItemTestState {
    with_state(|state| state.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    static GLOBAL_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn state_setters_and_reset_preserve_interface() {
        let mut state = VlcInputItemTestState::new();
        let ql = NsImage::named("ql-thumb", 64.0, 64.0);
        let ws = NsImage::named("ws-icon", 32.0, 32.0);
        let intf = IntfThread::new(42, "VLCMacOSXTests");

        state.set_quick_look_image(Some(ql.clone()));
        state.set_workspace_image(Some(ws.clone()));
        state.set_artist_name(Some("Johann Sebastian Bach"));
        state.set_interface(Some(intf.clone()));
        state.record_reveal([NsUrl::file_url_with_path("/tmp/track.flac")]);
        state.record_reload();

        assert_eq!(state.quick_look_image(), Some(&ql));
        assert_eq!(state.workspace_image(), Some(&ws));
        assert_eq!(state.artist_name(), Some("Johann Sebastian Bach"));
        assert_eq!(state.interface(), Some(&intf));
        assert!(state.did_reveal());
        assert!(state.did_reload());
        assert_eq!(
            state.revealed_urls(),
            vec![NsUrl::new("file:///tmp/track.flac")]
        );

        state.reset_app_kit_state();

        assert_eq!(state.quick_look_image(), None);
        assert_eq!(state.workspace_image(), None);
        assert_eq!(state.artist_name(), None);
        assert!(!state.did_reveal());
        assert!(!state.did_reload());
        assert!(state.revealed_urls().is_empty());
        // Upstream VLCInputItemTestResetAppKitState intentionally retains interface_thread.
        assert_eq!(state.interface(), Some(&intf));
    }

    #[test]
    fn global_c_api_counterparts_roundtrip() {
        let _guard = GLOBAL_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());

        vlc_input_item_test_reset_app_kit_state();
        vlc_input_item_test_set_interface(None);

        let img = NsImage::new(128.0, 128.0);
        let intf = IntfThread::new(7, "macosx");

        vlc_input_item_test_set_quick_look_image(Some(img.clone()));
        vlc_input_item_test_set_workspace_image(Some(img.clone()));
        vlc_input_item_test_set_artist_name(Some("Test Artist"));
        vlc_input_item_test_set_interface(Some(intf.clone()));

        let snap = vlc_input_item_test_state_snapshot();
        assert_eq!(snap.quick_look_image(), Some(&img));
        assert_eq!(snap.workspace_image(), Some(&img));
        assert_eq!(snap.artist_name(), Some("Test Artist"));
        assert_eq!(snap.interface(), Some(&intf));
        assert!(!vlc_input_item_test_did_reveal());
        assert!(!vlc_input_item_test_did_reload());
        assert!(vlc_input_item_test_revealed_urls().is_empty());

        vlc_input_item_test_reset_app_kit_state();
        vlc_input_item_test_set_interface(None);

        let cleared = vlc_input_item_test_state_snapshot();
        assert_eq!(cleared, VlcInputItemTestState::new());
    }

    #[test]
    fn ns_url_file_url_normalizes_prefix() {
        let from_path = NsUrl::file_url_with_path("/Users/test/movie.mkv");
        let already_prefixed = NsUrl::file_url_with_path("file:///Users/test/movie.mkv");
        assert_eq!(from_path, already_prefixed);
        assert_eq!(from_path.as_str(), "file:///Users/test/movie.mkv");
    }
}
