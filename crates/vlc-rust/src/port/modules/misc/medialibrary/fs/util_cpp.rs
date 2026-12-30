//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/fs/util.cpp`
//! (`vlc::medialibrary::utils`).
//!
//! Upstream provenance:
//! - `modules/misc/medialibrary/fs/util.cpp`: Copyright (C) 2019 VLC authors and VideoLAN,
//!   licensed under GPL-2.0-or-later.
//! - `modules/misc/medialibrary/fs/util.h`: Copyright (C) 2018 VLC authors, VideoLAN and VideoLabs,
//!   licensed under LGPL-2.1-or-later.

#[allow(unused_imports)]
use crate::prelude::*;

/// Platform-specific directory separator characters (`DIR_SEPARATORS`).
#[cfg(windows)]
pub const DIR_SEPARATORS: &str = "\\/";
/// Platform-specific directory separator characters (`DIR_SEPARATORS`).
#[cfg(not(windows))]
pub const DIR_SEPARATORS: &str = "/";

#[inline]
fn find_last_separator(file_path: &str, separators: &str) -> Option<usize> {
    file_path.rfind(|c: char| separators.contains(c))
}

#[inline]
fn split_at_last_separator<'a>(file_path: &'a str, separators: &str) -> Option<(&'a str, &'a str)> {
    let pos = find_last_separator(file_path, separators)?;
    let sep_len = file_path[pos..].chars().next()?.len_utf8();
    Some((&file_path[..pos], &file_path[pos + sep_len..]))
}

/// Extracts the file extension (without the leading `'.'`) from `file_name`.
///
/// Returns an empty `String` if no `'.'` is present.
pub fn extension(file_name: &str) -> String {
    match file_name.rfind('.') {
        // `'.'` is 1-byte ASCII, so `pos + 1` is always a valid UTF-8 boundary.
        Some(pos) => file_name[pos + 1..].to_string(),
        None => String::new(),
    }
}

/// Extracts the trailing file name component from `file_path`.
///
/// Returns `file_path` unchanged if no directory separator is present.
pub fn file_name(file_path: &str) -> String {
    match split_at_last_separator(file_path, DIR_SEPARATORS) {
        Some((_, name)) => name.to_string(),
        None => file_path.to_string(),
    }
}

/// C++ symbol alias for [`file_name`] (`vlc::medialibrary::utils::fileName`).
#[allow(non_snake_case)]
pub fn fileName(file_path: &str) -> String {
    file_name(file_path)
}

/// Extracts the parent directory prefix from `file_path` (excluding the trailing separator).
///
/// Returns `file_path` unchanged if no directory separator is present.
pub fn directory(file_path: &str) -> String {
    match split_at_last_separator(file_path, DIR_SEPARATORS) {
        Some((dir, _)) => dir.to_string(),
        None => file_path.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_handles_dots_and_unicode() {
        assert_eq!(extension(""), "");
        assert_eq!(extension("noext"), "");
        assert_eq!(extension("movie.mkv"), "mkv");
        assert_eq!(extension("archive.tar.gz"), "gz");
        assert_eq!(extension(".hidden"), "hidden");
        assert_eq!(extension("trailing."), "");
        assert_eq!(extension("音楽.flac"), "flac");
    }

    #[test]
    fn file_name_and_directory_posix_paths() {
        assert_eq!(file_name(""), "");
        assert_eq!(directory(""), "");

        assert_eq!(file_name("track.mp3"), "track.mp3");
        assert_eq!(directory("track.mp3"), "track.mp3");

        assert_eq!(file_name("/media/music/track.mp3"), "track.mp3");
        assert_eq!(fileName("/media/music/track.mp3"), "track.mp3");
        assert_eq!(directory("/media/music/track.mp3"), "/media/music");

        assert_eq!(file_name("/rootfile"), "rootfile");
        assert_eq!(directory("/rootfile"), "");

        assert_eq!(file_name("/media/dir/"), "");
        assert_eq!(directory("/media/dir/"), "/media/dir");
    }

    #[test]
    fn dir_separators_platform_semantics() {
        if cfg!(windows) {
            assert_eq!(DIR_SEPARATORS, "\\/");
            assert_eq!(file_name("C:\\Media\\sub/clip.mp4"), "clip.mp4");
            assert_eq!(directory("C:\\Media\\sub/clip.mp4"), "C:\\Media\\sub");
            assert_eq!(file_name("C:\\Media\\clip.mp4"), "clip.mp4");
            assert_eq!(directory("C:\\Media\\clip.mp4"), "C:\\Media");
        } else {
            assert_eq!(DIR_SEPARATORS, "/");
            assert_eq!(file_name("dir\\file.mp4"), "dir\\file.mp4");
            assert_eq!(directory("dir\\file.mp4"), "dir\\file.mp4");
        }
    }

    #[test]
    fn split_helper_handles_mixed_separators() {
        assert_eq!(
            split_at_last_separator("C:\\Videos/2026\\sample.ts", "\\/"),
            Some(("C:\\Videos/2026", "sample.ts"))
        );
        assert_eq!(split_at_last_separator("plain", "\\/"), None);
    }
}
