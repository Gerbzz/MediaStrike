//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/fs/file.cpp`
//! (and its companion declaration `modules/misc/medialibrary/fs/file.h`).
//!
//! Upstream provenance:
//! - Source: `modules/misc/medialibrary/fs/file.cpp` ("Media library network file")
//! - Copyright (C) 2018 VLC authors, VideoLAN and VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Kind of auxiliary file linked to a media library [`IFile`].
///
/// Mirrors `medialibrary::fs::IFile::LinkedFileType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LinkedFileType {
    /// No linked file.
    #[default]
    None,
    /// Subtitle track associated with the media file.
    Subtitles,
    /// External audio/soundtrack associated with the media file.
    Soundtrack,
    /// External thumbnail image associated with the media file.
    Thumbnail,
}

/// Abstract media library filesystem file interface (`medialibrary::fs::IFile`).
pub trait IFile {
    /// Returns the full Media Resource Locator (MRL) of the file.
    fn mrl(&self) -> &str;
    /// Returns the file name component extracted from the MRL.
    fn name(&self) -> &str;
    /// Returns the file extension (without the leading `.`), or `""` if none.
    fn extension(&self) -> &str;
    /// Returns the MRL of the file this entry is linked with, or `""` if unlinked.
    fn linked_with(&self) -> &str;
    /// Returns the relationship type for [`Self::linked_with`].
    fn linked_type(&self) -> LinkedFileType;
    /// Returns `true` if the MRL does not start with `"file://"`.
    fn is_network(&self) -> bool;
    /// Returns the file size in bytes.
    fn size(&self) -> u64;
    /// Returns the last modification timestamp (`time_t`, seconds since Unix epoch).
    fn last_modification_date(&self) -> i64;
}

/// Service-discovery / network media library file (`vlc::medialibrary::SDFile`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SdFile {
    mrl: String,
    name: String,
    extension: String,
    linked_file: String,
    linked_type: LinkedFileType,
    is_network: bool,
    size: u64,
    last_modification_time: i64,
}

/// Upstream C++ class name alias for [`SdFile`].
pub type SDFile = SdFile;

impl SdFile {
    /// Constructs an unlinked `SDFile` from an MRL, byte size, and modification timestamp.
    pub fn new(mrl: impl Into<String>, size: u64, last_modification_date: i64) -> Self {
        Self::with_linked_file(mrl, LinkedFileType::None, "", size, last_modification_date)
    }

    /// Constructs a `SDFile` linked to an auxiliary file (e.g., subtitles or soundtrack).
    pub fn with_linked_file(
        mrl: impl Into<String>,
        linked_type: LinkedFileType,
        linked_file: impl Into<String>,
        size: u64,
        last_modification_date: i64,
    ) -> Self {
        let mrl = mrl.into();
        let name = extract_file_name(&mrl).to_owned();
        let extension = extract_extension(&mrl).to_owned();
        let is_network = !mrl.starts_with("file://");
        Self {
            mrl,
            name,
            extension,
            linked_file: linked_file.into(),
            linked_type,
            is_network,
            size,
            last_modification_time: last_modification_date,
        }
    }

    /// Returns the full MRL of the file.
    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    /// Returns the file name component extracted from the MRL.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the file extension (without `.`), or `""` if absent.
    pub fn extension(&self) -> &str {
        &self.extension
    }

    /// Returns the last modification timestamp (`time_t`, seconds since Unix epoch).
    pub fn last_modification_date(&self) -> i64 {
        self.last_modification_time
    }

    /// Returns the last modification timestamp converted to [`VlcTick`].
    pub fn last_modification_tick(&self) -> VlcTick {
        vlc_tick_from_sec(self.last_modification_time)
    }

    /// Returns `true` when the file is accessed over a network scheme (`!mrl.starts_with("file://")`).
    pub fn is_network(&self) -> bool {
        self.is_network
    }

    /// Returns the file size in bytes.
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Returns the linked file relationship type.
    pub fn linked_type(&self) -> LinkedFileType {
        self.linked_type
    }

    /// Returns the MRL of the linked file, or `""` if none.
    pub fn linked_with(&self) -> &str {
        &self.linked_file
    }
}

impl IFile for SdFile {
    fn mrl(&self) -> &str {
        self.mrl()
    }

    fn name(&self) -> &str {
        self.name()
    }

    fn extension(&self) -> &str {
        self.extension()
    }

    fn linked_with(&self) -> &str {
        self.linked_with()
    }

    fn linked_type(&self) -> LinkedFileType {
        self.linked_type()
    }

    fn is_network(&self) -> bool {
        self.is_network()
    }

    fn size(&self) -> u64 {
        self.size()
    }

    fn last_modification_date(&self) -> i64 {
        self.last_modification_date()
    }
}

/// Extracts the final path component (`utils::fileName` in `modules/misc/medialibrary/fs/util.cpp`).
fn extract_file_name(file_path: &str) -> &str {
    let pos = if cfg!(windows) {
        file_path.rfind(['\\', '/'])
    } else {
        file_path.rfind('/')
    };
    match pos {
        Some(idx) => &file_path[idx + 1..],
        None => file_path,
    }
}

/// Extracts the substring after the last `'.'` (`utils::extension` in `modules/misc/medialibrary/fs/util.cpp`).
fn extract_extension(file_name: &str) -> &str {
    match file_name.rfind('.') {
        Some(idx) => &file_name[idx + 1..],
        None => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_file_mrl_parses_metadata_and_is_not_network() {
        let f = SDFile::new("file:///media/videos/sample.mkv", 4096, 1_700_000_000);
        assert_eq!(f.mrl(), "file:///media/videos/sample.mkv");
        assert_eq!(f.name(), "sample.mkv");
        assert_eq!(f.extension(), "mkv");
        assert!(!f.is_network());
        assert_eq!(f.size(), 4096);
        assert_eq!(f.last_modification_date(), 1_700_000_000);
        assert_eq!(f.last_modification_tick(), vlc_tick_from_sec(1_700_000_000));
        assert_eq!(f.linked_type(), LinkedFileType::None);
        assert_eq!(f.linked_with(), "");
    }

    #[test]
    fn network_mrl_sets_is_network_only_when_not_file_scheme_prefix() {
        let smb = SdFile::new("smb://nas/movies/clip.mp4", 1_048_576, 42);
        assert!(smb.is_network());
        assert_eq!(smb.name(), "clip.mp4");
        assert_eq!(smb.extension(), "mp4");

        // Upstream checks `m_mrl.find("file://") != 0`, so `"file://"` mid-string is still network.
        let embedded = SdFile::new("http://proxy/file://nested.ts", 100, 1);
        assert!(embedded.is_network());
    }

    #[test]
    fn linked_file_constructor_preserves_link_type_and_target() {
        let f = SdFile::with_linked_file(
            "smb://server/shows/ep01.mkv",
            LinkedFileType::Subtitles,
            "smb://server/shows/ep01.srt",
            8_192,
            123_456,
        );
        let iface: &dyn IFile = &f;
        assert_eq!(iface.mrl(), "smb://server/shows/ep01.mkv");
        assert_eq!(iface.name(), "ep01.mkv");
        assert_eq!(iface.extension(), "mkv");
        assert_eq!(iface.linked_type(), LinkedFileType::Subtitles);
        assert_eq!(iface.linked_with(), "smb://server/shows/ep01.srt");
        assert!(iface.is_network());
        assert_eq!(iface.size(), 8_192);
        assert_eq!(iface.last_modification_date(), 123_456);
    }

    #[test]
    fn edge_cases_without_extension_or_separator() {
        let bare = SdFile::new("readme", 0, 0);
        assert_eq!(bare.name(), "readme");
        assert_eq!(bare.extension(), "");
        assert!(bare.is_network());

        let trailing_dot = SdFile::new("file:///tmp/archive.", 12, 99);
        assert_eq!(trailing_dot.name(), "archive.");
        assert_eq!(trailing_dot.extension(), "");
        assert!(!trailing_dot.is_network());

        let empty = SdFile::new("", 0, 0);
        assert_eq!(empty.name(), "");
        assert_eq!(empty.extension(), "");
        assert!(empty.is_network());
    }
}
