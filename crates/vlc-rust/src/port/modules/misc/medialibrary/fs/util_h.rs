//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/fs/util.h`
//! (and its inline/companion utility helpers from `modules/misc/medialibrary/fs/util.cpp`).
//!
//! Upstream copyright:
//! - `modules/misc/medialibrary/fs/util.h`: Copyright (C) 2018 VLC authors, VideoLAN and VideoLabs
//!   (LGPL-2.1-or-later)
//! - Companion implementation: Copyright (C) 2019 VLC authors and VideoLAN
//!   (GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Platform directory separators used by the medialibrary filesystem utilities (`DIR_SEPARATORS`).
#[cfg(windows)]
pub const DIR_SEPARATORS: &[char] = &['\\', '/'];

/// Platform directory separators used by the medialibrary filesystem utilities (`DIR_SEPARATORS`).
#[cfg(not(windows))]
pub const DIR_SEPARATORS: &[char] = &['/'];

/// Returns the filename component of `file_path` (`vlc::medialibrary::utils::fileName`).
///
/// Mirrors upstream `filePath.find_last_of(DIR_SEPARATORS)`: if no directory
/// separator is found, returns `file_path` unchanged; otherwise returns the
/// substring immediately following the last separator.
pub fn file_name(file_path: &str) -> String {
    match file_path.rfind(|c: char| DIR_SEPARATORS.contains(&c)) {
        Some(pos) => file_path[pos + 1..].to_owned(),
        None => file_path.to_owned(),
    }
}

/// Returns the file extension of `file_name` without the leading dot
/// (`vlc::medialibrary::utils::extension`).
///
/// Mirrors upstream `fileName.find_last_of('.')`: returns an empty string when
/// no `'.'` is present, or the substring immediately following the last `'.'`.
pub fn extension(file_name: &str) -> String {
    match file_name.rfind('.') {
        Some(pos) => file_name[pos + 1..].to_owned(),
        None => String::new(),
    }
}

/// Returns the directory portion of `file_path` (`vlc::medialibrary::utils::directory`).
///
/// Mirrors upstream `filePath.find_last_of(DIR_SEPARATORS)`: if no directory
/// separator is found, returns `file_path` unchanged; otherwise returns the
/// prefix before the last separator.
pub fn directory(file_path: &str) -> String {
    match file_path.rfind(|c: char| DIR_SEPARATORS.contains(&c)) {
        Some(pos) => file_path[..pos].to_owned(),
        None => file_path.to_owned(),
    }
}

/// Namespace-mirrored re-exports matching `vlc::medialibrary::utils`.
pub mod utils {
    pub use super::{directory, extension, file_name};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_file_name() {
        assert_eq!(file_name("/media/movies/clip.mkv"), "clip.mkv");
        assert_eq!(file_name("clip.mkv"), "clip.mkv");
        assert_eq!(file_name("/media/movies/"), "");
        assert_eq!(file_name(""), "");
        #[cfg(windows)]
        assert_eq!(file_name(r"C:\Media\Movies\clip.mkv"), "clip.mkv");
    }

    #[test]
    fn test_extension() {
        assert_eq!(extension("clip.mkv"), "mkv");
        assert_eq!(extension("archive.tar.gz"), "gz");
        assert_eq!(extension("no_extension"), "");
        assert_eq!(extension(".hidden"), "hidden");
        assert_eq!(extension("trailing."), "");
        assert_eq!(extension(""), "");
    }

    #[test]
    fn test_directory() {
        assert_eq!(directory("/media/movies/clip.mkv"), "/media/movies");
        assert_eq!(directory("/clip.mkv"), "");
        assert_eq!(directory("clip.mkv"), "clip.mkv");
        assert_eq!(directory("/media/movies/"), "/media/movies");
        assert_eq!(directory(""), "");
        #[cfg(windows)]
        assert_eq!(directory(r"C:\Media\Movies\clip.mkv"), r"C:\Media\Movies");
    }

    #[test]
    fn test_utils_namespace_and_utf8() {
        let path = "/music/日本語/track.01.flac";
        let name = utils::file_name(path);
        assert_eq!(name, "track.01.flac");
        assert_eq!(utils::extension(&name), "flac");
        assert_eq!(utils::directory(path), "/music/日本語");
    }
}
