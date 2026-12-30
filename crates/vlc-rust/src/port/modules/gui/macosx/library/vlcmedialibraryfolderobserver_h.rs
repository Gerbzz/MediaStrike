//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/library/VLCMediaLibraryFolderObserver.h`
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2025 VLC authors and VideoLAN
//! Author: Claudio Cambra <developer@claudiocambra.com>
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later).

use crate::prelude::*;

/// Notification name posted when an observed media library folder emits a
/// filesystem event (`VLCMediaLibraryFolderFSEvent`).
pub const VLC_MEDIA_LIBRARY_FOLDER_FS_EVENT: &str = "VLCMediaLibraryFolderFSEvent";

/// Upstream Objective-C symbol alias for [`VLC_MEDIA_LIBRARY_FOLDER_FS_EVENT`].
#[allow(non_upper_case_globals)]
pub const VLCMediaLibraryFolderFSEvent: &str = VLC_MEDIA_LIBRARY_FOLDER_FS_EVENT;

/// Pure-Rust representation of the `VLCMediaLibraryFolderFSEvent` notification
/// payload dispatched for an observed folder URL.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct FolderFsEventNotification {
    pub name: &'static str,
    pub url: String,
}

impl FolderFsEventNotification {
    /// Creates a notification payload for the given observed folder URL.
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            name: VLC_MEDIA_LIBRARY_FOLDER_FS_EVENT,
            url: url.into(),
        }
    }
}

/// Pure-Rust port of the `VLCMediaLibraryFolderObserver` interface.
///
/// Mirrors `@interface VLCMediaLibraryFolderObserver : NSObject`, holding the
/// read-only observed folder `url` provided to `initWithURL:`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct VLCMediaLibraryFolderObserver {
    url: String,
}

impl VLCMediaLibraryFolderObserver {
    /// Initializes a folder observer for the specified non-empty URL
    /// (`- (instancetype)initWithURL:(NSURL *)url`).
    pub fn init_with_url(url: impl Into<String>) -> VlcResult<Self> {
        let url = url.into();
        if url.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "VLCMediaLibraryFolderObserver requires a non-empty URL".to_string(),
            ));
        }
        Ok(Self { url })
    }

    /// Idiomatic Rust constructor delegating to [`Self::init_with_url`].
    pub fn new(url: impl Into<String>) -> VlcResult<Self> {
        Self::init_with_url(url)
    }

    /// Returns the observed folder URL (`@property (readonly) NSURL *url`).
    pub fn url(&self) -> &str {
        &self.url
    }

    /// Extracts the filesystem path component if the stored URL uses the
    /// `file://` scheme, or returns the raw string when already path-like.
    pub fn fs_path(&self) -> Option<&str> {
        if let Some(stripped) = self.url.strip_prefix("file://") {
            if stripped.is_empty() {
                None
            } else {
                Some(stripped)
            }
        } else if self.url.contains("://") {
            None
        } else {
            Some(&self.url)
        }
    }

    /// Returns the notification identifier associated with folder FS events.
    pub const fn event_name(&self) -> &'static str {
        VLC_MEDIA_LIBRARY_FOLDER_FS_EVENT
    }

    /// Builds a [`FolderFsEventNotification`] targeting this observer's URL.
    pub fn create_notification(&self) -> FolderFsEventNotification {
        FolderFsEventNotification::new(self.url.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_constant_matches_upstream_name() {
        assert_eq!(
            VLC_MEDIA_LIBRARY_FOLDER_FS_EVENT,
            "VLCMediaLibraryFolderFSEvent"
        );
        assert_eq!(VLCMediaLibraryFolderFSEvent, VLC_MEDIA_LIBRARY_FOLDER_FS_EVENT);
    }

    #[test]
    fn init_with_url_stores_readonly_url_and_creates_notification() {
        let observer = VLCMediaLibraryFolderObserver::init_with_url("file:///Users/vlc/Movies")
            .expect("valid URL should initialize observer");
        assert_eq!(observer.url(), "file:///Users/vlc/Movies");
        assert_eq!(observer.fs_path(), Some("/Users/vlc/Movies"));
        assert_eq!(observer.event_name(), VLC_MEDIA_LIBRARY_FOLDER_FS_EVENT);

        let note = observer.create_notification();
        assert_eq!(note.name, "VLCMediaLibraryFolderFSEvent");
        assert_eq!(note.url, "file:///Users/vlc/Movies");
    }

    #[test]
    fn init_with_empty_url_returns_invalid_arg() {
        let err_empty = VLCMediaLibraryFolderObserver::init_with_url("").unwrap_err();
        assert!(matches!(err_empty, VlcError::InvalidArg(_)));

        let err_blank = VLCMediaLibraryFolderObserver::new("   ").unwrap_err();
        assert!(matches!(err_blank, VlcError::InvalidArg(_)));
    }

    #[test]
    fn fs_path_handles_plain_and_non_file_urls() {
        let plain = VLCMediaLibraryFolderObserver::new("/media/library").unwrap();
        assert_eq!(plain.fs_path(), Some("/media/library"));

        let remote = VLCMediaLibraryFolderObserver::new("smb://nas.local/media").unwrap();
        assert_eq!(remote.fs_path(), None);

        let bare_scheme = VLCMediaLibraryFolderObserver::new("file://").unwrap();
        assert_eq!(bare_scheme.fs_path(), None);
    }
}
