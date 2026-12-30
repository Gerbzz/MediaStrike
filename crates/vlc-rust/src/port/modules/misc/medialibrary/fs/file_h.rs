//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/fs/file.h`.
//!
//! Upstream provenance:
//! - File: `modules/misc/medialibrary/fs/file.h` (Media library network file)
//! - Copyright (C) 2018 VLC authors, VideoLAN and VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Relationship of a secondary media-library file to a primary media item
/// (mirrors `medialibrary::fs::IFile::LinkedFileType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LinkedFileType {
    #[default]
    None,
    Subtitles,
    Soundtrack,
    Thumbnail,
}

/// Abstract media-library file interface (mirrors `medialibrary::fs::IFile`).
pub trait IFile {
    /// Full Media Resource Locator (`mrl()`).
    fn mrl(&self) -> &str;

    /// File base name extracted from the MRL (`name()`).
    fn name(&self) -> &str;

    /// File extension without leading dot (`extension()`).
    fn extension(&self) -> &str;

    /// Associated primary MRL if this is a linked file (`linkedWith()`).
    fn linked_with(&self) -> &str;

    /// Link relationship type (`linkedType()`).
    fn linked_type(&self) -> LinkedFileType;

    /// Whether the MRL refers to a non-local resource (`isNetwork()`).
    fn is_network(&self) -> bool;

    /// File size in bytes (`size()`).
    fn size(&self) -> u64;

    /// Last modification timestamp in Unix seconds (`lastModificationDate()`).
    fn last_modification_date(&self) -> i64;
}

/// Media-library stream/network file descriptor (`vlc::medialibrary::SDFile`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SDFile {
    mrl: String,
    name: String,
    extension: String,
    linked_file: String,
    linked_type: LinkedFileType,
    is_network: bool,
    size: u64,
    last_modification_time: i64,
}

impl SDFile {
    /// Constructs a standalone `SDFile` from its MRL, byte size, and modification timestamp.
    pub fn new(mrl: impl Into<String>, size: u64, last_modification_date: i64) -> Self {
        Self::with_linked_file(
            mrl,
            LinkedFileType::None,
            String::new(),
            size,
            last_modification_date,
        )
    }

    /// Constructs a linked `SDFile` (e.g., subtitles or soundtrack) associated with `linked_file`.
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

    /// Returns the full MRL.
    pub fn mrl(&self) -> &str {
        &self.mrl
    }

    /// Returns the base file name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the file extension (without leading `.`).
    pub fn extension(&self) -> &str {
        &self.extension
    }

    /// Returns the linked primary file MRL, or `""` when unlinked.
    pub fn linked_with(&self) -> &str {
        &self.linked_file
    }

    /// Returns the linked file type.
    pub fn linked_type(&self) -> LinkedFileType {
        self.linked_type
    }

    /// Returns `true` if the MRL is a network resource (not prefixed with `file://`).
    pub fn is_network(&self) -> bool {
        self.is_network
    }

    /// Returns the file size in bytes.
    pub fn size(&self) -> u64 {
        self.size
    }

    /// Returns the last modification timestamp (`time_t` seconds).
    pub fn last_modification_date(&self) -> i64 {
        self.last_modification_time
    }
}

impl IFile for SDFile {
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

fn extract_file_name(file_path: &str) -> &str {
    let is_sep = |c: char| c == '/' || (cfg!(windows) && c == '\\');
    file_path.rsplit_once(is_sep).map_or(file_path, |(_, name)| name)
}

fn extract_extension(file_name: &str) -> &str {
    file_name.rsplit_once('.').map_or("", |(_, ext)| ext)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_network_file_fields() {
        let f = SDFile::new("smb://nas/movies/clip.mkv", 4096, 1_700_000_000);
        assert_eq!(f.mrl(), "smb://nas/movies/clip.mkv");
        assert_eq!(f.name(), "clip.mkv");
        assert_eq!(f.extension(), "mkv");
        assert!(f.is_network());
        assert_eq!(f.linked_type(), LinkedFileType::None);
        assert_eq!(f.linked_with(), "");
        assert_eq!(f.size(), 4096);
        assert_eq!(f.last_modification_date(), 1_700_000_000);
    }

    #[test]
    fn local_file_mrl_is_not_network() {
        let f = SDFile::new("file:///media/audio.flac", 1024, 42);
        assert!(!f.is_network());
        assert_eq!(f.name(), "audio.flac");
        assert_eq!(f.extension(), "flac");
    }

    #[test]
    fn linked_file_metadata_and_trait_object() {
        let f = SDFile::with_linked_file(
            "http://host/sub.srt",
            LinkedFileType::Subtitles,
            "http://host/video.mp4",
            512,
            99,
        );
        let iface: &dyn IFile = &f;
        assert_eq!(iface.mrl(), "http://host/sub.srt");
        assert_eq!(iface.name(), "sub.srt");
        assert_eq!(iface.extension(), "srt");
        assert_eq!(iface.linked_type(), LinkedFileType::Subtitles);
        assert_eq!(iface.linked_with(), "http://host/video.mp4");
        assert!(iface.is_network());
        assert_eq!(iface.size(), 512);
        assert_eq!(iface.last_modification_date(), 99);
    }

    #[test]
    fn edge_cases_no_extension_and_trailing_dot() {
        let no_ext = SDFile::new("file:///dir/readme", 0, 0);
        assert_eq!(no_ext.name(), "readme");
        assert_eq!(no_ext.extension(), "");
        assert!(!no_ext.is_network());

        let trailing_dot = SDFile::new("ftp://host/archive.", 128, -1);
        assert_eq!(trailing_dot.name(), "archive.");
        assert_eq!(trailing_dot.extension(), "");
        assert!(trailing_dot.is_network());
        assert_eq!(trailing_dot.last_modification_date(), -1);
    }
}
