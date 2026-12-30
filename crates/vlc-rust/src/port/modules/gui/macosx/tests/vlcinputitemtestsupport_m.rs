//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/tests/VLCInputItemTestSupport.m`
//! (and declarations from `modules/gui/macosx/tests/VLCInputItemTestSupport.h`).
//!
//! Upstream provenance:
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with VLC / MediaStrike LGPL-2.1-or-later crate)
//!
//! Provides test-only AppKit / Cocoa and VLC interface stubs used by macOS input item tests
//! (`VLCLibraryController`, `VLCMain`, `VLCLibraryNameCache`, `NSWorkspace`, `NSImage`,
//! `getIntf`, `getThumbnailer`, and `VLCInputItemTest*` state helpers).

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;
use std::sync::{Mutex, OnceLock};

/// Upstream `const char vlc_module_name[] = "VLCMacOSXTests";`.
pub const VLC_MODULE_NAME: &str = "VLCMacOSXTests";

/// 2D floating-point size mirroring Cocoa `NSSize` (`NSMakeSize`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    /// Constructs a new `NsSize` (mirrors `NSMakeSize(width, height)`).
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Lightweight pure-Rust representation of Cocoa `NSURL`.
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct NsUrl {
    pub absolute_string: String,
}

impl NsUrl {
    /// Creates an `NsUrl` from a URL string.
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            absolute_string: url.into(),
        }
    }

    /// Creates a `file://` URL from a local path.
    pub fn file_url_with_path(path: impl AsRef<str>) -> Self {
        let p = path.as_ref();
        if p.starts_with("file://") {
            Self::new(p)
        } else {
            Self::new(format!("file://{p}"))
        }
    }
}

impl fmt::Display for NsUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.absolute_string)
    }
}

/// Lightweight pure-Rust representation of Cocoa `NSImage`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsImage {
    pub size: NsSize,
    pub label: Option<String>,
}

impl NsImage {
    /// Mirrors `[[NSImage alloc] initWithSize:size]`.
    pub fn with_size(size: NsSize) -> Self {
        Self { size, label: None }
    }

    /// Creates a tagged test image with a specific size and label.
    pub fn with_label(size: NsSize, label: impl Into<String>) -> Self {
        Self {
            size,
            label: Some(label.into()),
        }
    }

    /// Mirrors `+ (NSImage *)VLCNoArtImage` (`NSMakeSize(1., 1.)`).
    pub fn vlc_no_art_image() -> Self {
        Self::with_size(NsSize::new(1.0, 1.0))
    }

    /// Mirrors `+ (NSImage *)VLCSidebarMovieImage` (`NSMakeSize(16, 16)`).
    pub fn vlc_sidebar_movie_image() -> Self {
        Self::with_size(NsSize::new(16.0, 16.0))
    }

    /// Mirrors `+ (NSImage *)VLCSidebarMusicImage` (`NSMakeSize(16, 16)`).
    pub fn vlc_sidebar_music_image() -> Self {
        Self::with_size(NsSize::new(16.0, 16.0))
    }

    /// Mirrors `+ (void)quickLookPreviewForLocalPath:withSize:completionHandler:`.
    ///
    /// Immediately invokes `completion_handler` with the configured `sQuickLookImage`.
    pub fn quick_look_preview_for_local_path<F>(
        _path: &str,
        _size: NsSize,
        completion_handler: F,
    ) where
        F: FnOnce(Option<NsImage>),
    {
        let image = {
            let state = test_state().lock().unwrap_or_else(|e| e.into_inner());
            state.quick_look_image.clone()
        };
        completion_handler(image);
    }
}

/// Pure-Rust representation of `intf_thread_t` for macOS test stubs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IntfThread {
    pub id: u64,
    pub name: String,
    pub meta: VlcMeta,
}

impl IntfThread {
    /// Creates a new stub `IntfThread` handle.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            meta: VlcMeta::new(),
        }
    }
}

/// Opaque stub mirroring `vlc_preparser_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VlcPreparser;

/// Internal mutable state backing the `s*` static variables in `VLCInputItemTestSupport.m`.
#[derive(Debug, Default)]
struct TestAppKitState {
    quick_look_image: Option<NsImage>,
    workspace_image: Option<NsImage>,
    artist_name: Option<String>,
    did_reveal: bool,
    revealed_urls: Vec<NsUrl>,
    did_reload: bool,
    interface_thread: Option<IntfThread>,
}

fn test_state() -> &'static Mutex<TestAppKitState> {
    static STATE: OnceLock<Mutex<TestAppKitState>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(TestAppKitState::default()))
}

/// Stub for `@interface VLCLibraryController`.
#[derive(Debug, Default)]
pub struct VlcLibraryController {
    _private: (),
}

impl VlcLibraryController {
    /// Mirrors `- (void)reloadMediaLibraryFoldersForInputItems:(NSArray *)inputItems`.
    pub fn reload_media_library_folders_for_input_items<T>(&self, _input_items: &[T]) {
        let mut state = test_state().lock().unwrap_or_else(|e| e.into_inner());
        state.did_reload = true;
    }
}

/// Stub for `@interface VLCMain`.
#[derive(Debug, Default)]
pub struct VlcMain {
    _private: (),
}

impl VlcMain {
    /// Mirrors `+ (instancetype)sharedInstance`.
    pub fn shared_instance() -> &'static Self {
        static MAIN: OnceLock<VlcMain> = OnceLock::new();
        MAIN.get_or_init(VlcMain::default)
    }

    /// Mirrors `- (VLCLibraryController *)libraryController`.
    pub fn library_controller(&self) -> &'static VlcLibraryController {
        static CONTROLLER: OnceLock<VlcLibraryController> = OnceLock::new();
        CONTROLLER.get_or_init(VlcLibraryController::default)
    }
}

/// Stub for `@interface VLCLibraryNameCache`.
#[derive(Debug, Default)]
pub struct VlcLibraryNameCache {
    _private: (),
}

impl VlcLibraryNameCache {
    /// Mirrors `+ (instancetype)sharedInstance`.
    pub fn shared_instance() -> &'static Self {
        static CACHE: OnceLock<VlcLibraryNameCache> = OnceLock::new();
        CACHE.get_or_init(VlcLibraryNameCache::default)
    }

    /// Mirrors `- (NSString *)artistNameForID:(int64_t)artistID`.
    pub fn artist_name_for_id(&self, _artist_id: i64) -> Option<String> {
        let state = test_state().lock().unwrap_or_else(|e| e.into_inner());
        state.artist_name.clone()
    }
}

/// Stub for `@interface NSWorkspace (VLCInputItemTestSupport)`.
#[derive(Debug, Clone, Copy, Default)]
pub struct NsWorkspace;

impl NsWorkspace {
    /// Returns the shared `NsWorkspace` stub handle.
    pub const fn shared_workspace() -> Self {
        Self
    }

    /// Mirrors `- (NSImage *)iconForFile:(NSString *)fullPath`.
    pub fn icon_for_file(&self, _full_path: &str) -> Option<NsImage> {
        let state = test_state().lock().unwrap_or_else(|e| e.into_inner());
        state.workspace_image.clone()
    }

    /// Mirrors `- (void)activateFileViewerSelectingURLs:(NSArray<NSURL *> *)fileURLs`.
    pub fn activate_file_viewer_selecting_urls(&self, file_urls: &[NsUrl]) {
        let mut state = test_state().lock().unwrap_or_else(|e| e.into_inner());
        state.did_reveal = true;
        state.revealed_urls.extend(file_urls.iter().cloned());
    }
}

/// Mirrors `intf_thread_t *getIntf(void)`.
pub fn get_intf() -> Option<IntfThread> {
    let state = test_state().lock().unwrap_or_else(|e| e.into_inner());
    state.interface_thread.clone()
}

/// Mirrors `vlc_preparser_t *getThumbnailer(void)` (always returns `None` / `NULL` in test stubs).
pub const fn get_thumbnailer() -> Option<&'static VlcPreparser> {
    None
}

/// Mirrors `void VLCInputItemTestSetQuickLookImage(NSImage *image)`.
pub fn vlc_input_item_test_set_quick_look_image(image: Option<NsImage>) {
    let mut state = test_state().lock().unwrap_or_else(|e| e.into_inner());
    state.quick_look_image = image;
}

/// Mirrors `void VLCInputItemTestSetWorkspaceImage(NSImage *image)`.
pub fn vlc_input_item_test_set_workspace_image(image: Option<NsImage>) {
    let mut state = test_state().lock().unwrap_or_else(|e| e.into_inner());
    state.workspace_image = image;
}

/// Mirrors `void VLCInputItemTestSetArtistName(NSString *artistName)`.
pub fn vlc_input_item_test_set_artist_name(artist_name: Option<&str>) {
    let mut state = test_state().lock().unwrap_or_else(|e| e.into_inner());
    state.artist_name = artist_name.map(str::to_owned);
}

/// Mirrors `void VLCInputItemTestSetInterface(intf_thread_t *interfaceThread)`.
pub fn vlc_input_item_test_set_interface(interface_thread: Option<IntfThread>) {
    let mut state = test_state().lock().unwrap_or_else(|e| e.into_inner());
    state.interface_thread = interface_thread;
}

/// Mirrors `void VLCInputItemTestResetAppKitState(void)`.
///
/// Resets `quick_look_image`, `workspace_image`, `artist_name`, `did_reveal`,
/// `revealed_urls`, and `did_reload`, preserving `interface_thread` just as upstream does.
pub fn vlc_input_item_test_reset_appkit_state() {
    let mut state = test_state().lock().unwrap_or_else(|e| e.into_inner());
    state.quick_look_image = None;
    state.workspace_image = None;
    state.artist_name = None;
    state.did_reveal = false;
    state.revealed_urls.clear();
    state.did_reload = false;
}

/// Mirrors `BOOL VLCInputItemTestDidReveal(void)`.
pub fn vlc_input_item_test_did_reveal() -> bool {
    let state = test_state().lock().unwrap_or_else(|e| e.into_inner());
    state.did_reveal
}

/// Mirrors `NSArray<NSURL *> *VLCInputItemTestRevealedURLs(void)`.
pub fn vlc_input_item_test_revealed_urls() -> Vec<NsUrl> {
    let state = test_state().lock().unwrap_or_else(|e| e.into_inner());
    state.revealed_urls.clone()
}

/// Mirrors `BOOL VLCInputItemTestDidReload(void)`.
pub fn vlc_input_item_test_did_reload() -> bool {
    let state = test_state().lock().unwrap_or_else(|e| e.into_inner());
    state.did_reload
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    fn test_guard() -> std::sync::MutexGuard<'static, ()> {
        static TEST_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        TEST_LOCK
            .get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(|e| e.into_inner())
    }

    #[test]
    fn module_name_singletons_and_thumbnailer() {
        let _guard = test_guard();
        assert_eq!(VLC_MODULE_NAME, "VLCMacOSXTests");
        assert!(get_thumbnailer().is_none());

        let main_a = VlcMain::shared_instance();
        let main_b = VlcMain::shared_instance();
        assert!(ptr::eq(main_a, main_b));
        assert!(ptr::eq(main_a.library_controller(), main_b.library_controller()));

        let cache_a = VlcLibraryNameCache::shared_instance();
        let cache_b = VlcLibraryNameCache::shared_instance();
        assert!(ptr::eq(cache_a, cache_b));
    }

    #[test]
    fn ns_image_defaults_and_quick_look_callback() {
        let _guard = test_guard();
        vlc_input_item_test_reset_appkit_state();

        assert_eq!(NsImage::vlc_no_art_image().size, NsSize::new(1.0, 1.0));
        assert_eq!(NsImage::vlc_sidebar_movie_image().size, NsSize::new(16.0, 16.0));
        assert_eq!(NsImage::vlc_sidebar_music_image().size, NsSize::new(16.0, 16.0));

        let expected = NsImage::with_label(NsSize::new(128.0, 72.0), "quicklook");
        vlc_input_item_test_set_quick_look_image(Some(expected.clone()));

        let mut received = None;
        NsImage::quick_look_preview_for_local_path(
            "/tmp/video.mkv",
            NsSize::new(128.0, 72.0),
            |img| {
                received = img;
            },
        );
        assert_eq!(received, Some(expected));

        vlc_input_item_test_reset_appkit_state();
        let mut after_reset = Some(NsImage::vlc_no_art_image());
        NsImage::quick_look_preview_for_local_path(
            "/tmp/video.mkv",
            NsSize::new(128.0, 72.0),
            |img| {
                after_reset = img;
            },
        );
        assert!(after_reset.is_none());
    }

    #[test]
    fn workspace_library_reload_and_artist_name_cache() {
        let _guard = test_guard();
        vlc_input_item_test_reset_appkit_state();

        let ws_img = NsImage::with_label(NsSize::new(32.0, 32.0), "workspace-icon");
        vlc_input_item_test_set_workspace_image(Some(ws_img.clone()));
        assert_eq!(
            NsWorkspace::shared_workspace().icon_for_file("/tmp/sample.mp4"),
            Some(ws_img)
        );

        let urls = vec![
            NsUrl::file_url_with_path("/tmp/a.mp3"),
            NsUrl::file_url_with_path("/tmp/b.mp3"),
        ];
        NsWorkspace::shared_workspace().activate_file_viewer_selecting_urls(&urls);
        assert!(vlc_input_item_test_did_reveal());
        assert_eq!(vlc_input_item_test_revealed_urls(), urls);

        assert!(!vlc_input_item_test_did_reload());
        VlcMain::shared_instance()
            .library_controller()
            .reload_media_library_folders_for_input_items(&["item1", "item2"]);
        assert!(vlc_input_item_test_did_reload());

        vlc_input_item_test_set_artist_name(Some("VideoLAN Orchestra"));
        assert_eq!(
            VlcLibraryNameCache::shared_instance().artist_name_for_id(42),
            Some("VideoLAN Orchestra".to_string())
        );

        vlc_input_item_test_reset_appkit_state();
    }

    #[test]
    fn reset_appkit_state_preserves_interface_thread() {
        let _guard = test_guard();
        vlc_input_item_test_reset_appkit_state();

        let intf = IntfThread::new(7, "macosx");
        vlc_input_item_test_set_interface(Some(intf.clone()));
        vlc_input_item_test_set_artist_name(Some("Artist"));
        NsWorkspace::shared_workspace()
            .activate_file_viewer_selecting_urls(&[NsUrl::file_url_with_path("/tmp/movie.mov")]);
        VlcMain::shared_instance()
            .library_controller()
            .reload_media_library_folders_for_input_items(&[1u32]);

        vlc_input_item_test_reset_appkit_state();

        assert!(!vlc_input_item_test_did_reveal());
        assert!(vlc_input_item_test_revealed_urls().is_empty());
        assert!(!vlc_input_item_test_did_reload());
        assert!(VlcLibraryNameCache::shared_instance().artist_name_for_id(1).is_none());
        assert_eq!(get_intf(), Some(intf));

        vlc_input_item_test_set_interface(None);
        assert!(get_intf().is_none());
    }
}
