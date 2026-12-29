//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/tools/Helper.cpp`
//! (and `modules/demux/adaptive/tools/Helper.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/adaptive/tools/Helper.cpp` (~153 LOC)
//! - Copyright (C) 2010 - 2012 Klagenfurt University
//! - Authors: Christopher Mueller, Christian Timmerer
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Adaptive streaming string, path, URI, and tokenization utilities
/// (`adaptive::Helper`).
pub struct Helper;

impl Helper {
    /// Combines two path segments with a single `'/'` separator, avoiding
    /// duplicate slashes and handling empty segments (`Helper::combinePaths`).
    pub fn combine_paths(path1: &str, path2: &str) -> String {
        if path2.is_empty() {
            return path1.to_owned();
        }
        if path1.is_empty() {
            return path2.to_owned();
        }

        let path1_ends_slash = path1.ends_with('/');
        let path2_starts_slash = path2.starts_with('/');

        if path1_ends_slash && path2_starts_slash {
            format!("{path1}{}", &path2[1..])
        } else if !path1_ends_slash && !path2_starts_slash {
            format!("{path1}/{path2}")
        } else {
            format!("{path1}{path2}")
        }
    }

    /// Returns the directory portion of `path` before the last `'/'`, or the
    /// full `path` if no `'/'` is present (`Helper::getDirectoryPath`).
    pub fn get_directory_path(path: &str) -> String {
        match path.rfind('/') {
            Some(pos) => path[..pos].to_owned(),
            None => path.to_owned(),
        }
    }

    /// Extracts the file extension from `uri`, stripping any `?query` or
    /// `#fragment` suffix first (`Helper::getFileExtension`).
    ///
    /// Returns an empty `String` when there is no `'.'` or when `'.'` is the
    /// final character before the query/fragment.
    pub fn get_file_extension(uri: &str) -> String {
        let base = match uri.find(['?', '#']) {
            Some(pos) => &uri[..pos],
            None => uri,
        };
        let filename = match base.rfind('/') {
            Some(pos) => &base[pos + 1..],
            None => base,
        };

        match filename.rfind('.') {
            Some(pos) if filename.len() - pos >= 2 => filename[pos + 1..].to_owned(),
            _ => String::new(),
        }
    }

    /// Case-insensitive ASCII equality comparison (`Helper::icaseEquals`).
    pub fn icase_equals(str1: &str, str2: &str) -> bool {
        str1.eq_ignore_ascii_case(str2)
    }

    /// Case-insensitive ASCII substring search (`Helper::ifind`).
    ///
    /// Matches C++ `std::search(..., toupper) != haystack.end()`, including
    /// returning `!haystack.is_empty()` when `needle` is empty.
    pub fn ifind(haystack: &str, needle: &str) -> bool {
        if needle.is_empty() {
            return !haystack.is_empty();
        }
        haystack
            .as_bytes()
            .windows(needle.len())
            .any(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
    }

    /// Splits `s` on every occurrence of `delim`, preserving empty segments
    /// (`Helper::tokenize`).
    pub fn tokenize(s: &str, delim: char) -> Vec<String> {
        s.split(delim).map(str::to_owned).collect()
    }

    /// Trims trailing characters found in `chars` from `s` in place
    /// (`Helper::rtrim`).
    pub fn rtrim<'a>(s: &'a mut String, chars: &str) -> &'a mut String {
        let trimmed_len = s.trim_end_matches(|c| chars.contains(c)).len();
        s.truncate(trimmed_len);
        s
    }

    /// Trims leading characters found in `chars` from `s` in place
    /// (`Helper::ltrim`).
    pub fn ltrim<'a>(s: &'a mut String, chars: &str) -> &'a mut String {
        let trimmed_len = s.trim_start_matches(|c| chars.contains(c)).len();
        let offset = s.len() - trimmed_len;
        if offset > 0 {
            s.drain(..offset);
        }
        s
    }

    /// Trims both leading and trailing characters found in `chars` from `s`
    /// in place (`Helper::trim`).
    pub fn trim<'a>(s: &'a mut String, chars: &str) -> &'a mut String {
        Self::ltrim(Self::rtrim(s, chars), chars)
    }

    /// Unescapes backslash sequences by stripping each `'\\'` and emitting the
    /// immediately following character literally (`Helper::unescape`).
    ///
    /// A trailing lone `'\\'` at the end of `s` is dropped.
    pub fn unescape(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        let mut chars = s.chars();
        while let Some(mut c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some(next) => c = next,
                    None => break,
                }
            }
            out.push(c);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::Helper;

    #[test]
    fn combine_paths_handles_slashes_and_empties() {
        assert_eq!(Helper::combine_paths("", "seg.m4s"), "seg.m4s");
        assert_eq!(Helper::combine_paths("/base", ""), "/base");
        assert_eq!(Helper::combine_paths("/base/", "/seg.m4s"), "/base/seg.m4s");
        assert_eq!(Helper::combine_paths("/base", "seg.m4s"), "/base/seg.m4s");
        assert_eq!(Helper::combine_paths("/base/", "seg.m4s"), "/base/seg.m4s");
        assert_eq!(Helper::combine_paths("/base", "/seg.m4s"), "/base/seg.m4s");
    }

    #[test]
    fn directory_and_extension_extraction() {
        assert_eq!(
            Helper::get_directory_path("https://example.com/a/b/manifest.mpd"),
            "https://example.com/a/b"
        );
        assert_eq!(Helper::get_directory_path("manifest.mpd"), "manifest.mpd");

        assert_eq!(
            Helper::get_file_extension("https://example.com/video.mp4?token=1.2#frag"),
            "mp4"
        );
        assert_eq!(Helper::get_file_extension("https://example.com/noext?a=b.c"), "");
        assert_eq!(Helper::get_file_extension("trailing_dot."), "");
    }

    #[test]
    fn case_insensitive_match_and_search() {
        assert!(Helper::icase_equals("MPEG-DASH", "mpeg-dash"));
        assert!(!Helper::icase_equals("dash", "dash2"));

        assert!(Helper::ifind("Content-Type: Application/Dash+XML", "application/dash"));
        assert!(!Helper::ifind("short", "longer_needle"));
        assert!(Helper::ifind("nonempty", ""));
        assert!(!Helper::ifind("", ""));
    }

    #[test]
    fn tokenize_preserves_empty_segments() {
        assert_eq!(Helper::tokenize("", ','), vec![""]);
        assert_eq!(
            Helper::tokenize("avc1,mp4a,,hev1,", ','),
            vec!["avc1", "mp4a", "", "hev1", ""]
        );
        assert_eq!(Helper::tokenize(",", ','), vec!["", ""]);
    }

    #[test]
    fn trim_and_unescape_behave_like_upstream() {
        let mut s = String::from("  \t\"hello\" \r\n");
        Helper::trim(&mut s, " \t\r\n");
        assert_eq!(s, "\"hello\"");

        let mut all_spaces = String::from("   ");
        Helper::trim(&mut all_spaces, " ");
        assert!(all_spaces.is_empty());

        assert_eq!(Helper::unescape(r#"a\"b\\c\n"#), "a\"b\\cn");
        assert_eq!(Helper::unescape(r"trailing\"), "trailing");
    }
}
