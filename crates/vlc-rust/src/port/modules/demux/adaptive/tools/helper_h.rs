//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/tools/Helper.h`.
//!
//! Upstream copyright & license:
//! Copyright (C) 2010 - 2012 Klagenfurt University
//! Authors: Christopher Mueller <christopher.mueller@itec.uni-klu.ac.at>
//!          Christian Timmerer <christian.timmerer@itec.uni-klu.ac.at>
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Path, URI, and string manipulation helpers for the adaptive demuxer
/// (`adaptive::Helper` in `modules/demux/adaptive/tools/Helper.h`).
#[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
pub struct Helper;

impl Helper {
    /// Combines two path segments with a single `'/'` separator when both are non-empty.
    pub fn combine_paths(path1: &str, path2: &str) -> String {
        if path2.is_empty() {
            return path1.to_string();
        }
        if path1.is_empty() {
            return path2.to_string();
        }

        let path1_slash = path1.ends_with('/');
        let path2_slash = path2.starts_with('/');

        if path1_slash && path2_slash {
            format!("{}{}", path1, &path2[1..])
        } else if !path1_slash && !path2_slash {
            format!("{path1}/{path2}")
        } else {
            format!("{path1}{path2}")
        }
    }

    /// Returns the directory prefix before the last `'/'`, or `path` unchanged if none exists.
    pub fn get_directory_path(path: &str) -> String {
        match path.rfind('/') {
            Some(pos) => path[..pos].to_string(),
            None => path.to_string(),
        }
    }

    /// Extracts the file extension from a URI, ignoring query (`?`) and fragment (`#`) suffixes.
    pub fn get_file_extension(uri: &str) -> String {
        let base = match uri.find(['?', '#']) {
            Some(pos) => &uri[..pos],
            None => uri,
        };
        match base.rfind('.') {
            Some(pos) if base.len() - pos >= 2 => base[pos + 1..].to_string(),
            _ => String::new(),
        }
    }

    /// Case-insensitive (ASCII) equality check on two strings.
    pub fn icase_equals(str1: &str, str2: &str) -> bool {
        str1.eq_ignore_ascii_case(str2)
    }

    /// Case-insensitive (ASCII) substring search matching `std::search` semantics.
    pub fn ifind(haystack: &str, needle: &str) -> bool {
        let h = haystack.as_bytes();
        let n = needle.as_bytes();
        if n.is_empty() {
            return !h.is_empty();
        }
        h.windows(n.len()).any(|w| w.eq_ignore_ascii_case(n))
    }

    /// Splits `s` on every occurrence of `delim` (preserving empty segments).
    pub fn tokenize(s: &str, delim: char) -> Vec<String> {
        s.split(delim).map(str::to_string).collect()
    }

    /// Trims trailing characters contained in `chars` from `s` in place.
    pub fn rtrim<'a>(s: &'a mut String, chars: &str) -> &'a mut String {
        let trimmed_len = s.trim_end_matches(|c| chars.contains(c)).len();
        s.truncate(trimmed_len);
        s
    }

    /// Trims leading characters contained in `chars` from `s` in place.
    pub fn ltrim<'a>(s: &'a mut String, chars: &str) -> &'a mut String {
        let trimmed_start = s.len() - s.trim_start_matches(|c| chars.contains(c)).len();
        s.drain(..trimmed_start);
        s
    }

    /// Trims both leading and trailing characters contained in `chars` from `s` in place.
    pub fn trim<'a>(s: &'a mut String, chars: &str) -> &'a mut String {
        Self::ltrim(Self::rtrim(s, chars), chars)
    }

    /// Unescapes backslash sequences (`\x` -> `x`); a trailing lone `\` is dropped.
    pub fn unescape(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some(escaped) => out.push(escaped),
                    None => break,
                }
            } else {
                out.push(c);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::Helper;

    #[test]
    fn combine_paths_and_directory_path() {
        assert_eq!(Helper::combine_paths("http://host/dir", "seg.m4s"), "http://host/dir/seg.m4s");
        assert_eq!(Helper::combine_paths("http://host/dir/", "/seg.m4s"), "http://host/dir/seg.m4s");
        assert_eq!(Helper::combine_paths("http://host/dir/", "seg.m4s"), "http://host/dir/seg.m4s");
        assert_eq!(Helper::combine_paths("http://host/dir", "/seg.m4s"), "http://host/dir/seg.m4s");
        assert_eq!(Helper::combine_paths("", "seg.m4s"), "seg.m4s");
        assert_eq!(Helper::combine_paths("dir", ""), "dir");
        assert_eq!(Helper::combine_paths("/", "/"), "/");

        assert_eq!(Helper::get_directory_path("a/b/c.mpd"), "a/b");
        assert_eq!(Helper::get_directory_path("/root"), "");
        assert_eq!(Helper::get_directory_path("manifest.mpd"), "manifest.mpd");
    }

    #[test]
    fn file_extension_with_query_and_fragment() {
        assert_eq!(Helper::get_file_extension("https://cdn.example/video/init.mp4?token=abc#frag"), "mp4");
        assert_eq!(Helper::get_file_extension("playlist.m3u8#t=10"), "m3u8");
        assert_eq!(Helper::get_file_extension("trailing_dot."), "");
        assert_eq!(Helper::get_file_extension("no_extension?a=b.c"), "");
    }

    #[test]
    fn icase_equals_and_ifind() {
        assert!(Helper::icase_equals("Content-Type", "content-type"));
        assert!(!Helper::icase_equals("abc", "abcd"));

        assert!(Helper::ifind("MPEG-DASH Manifest", "dash"));
        assert!(!Helper::ifind("short", "longer_needle"));
        assert!(Helper::ifind("nonempty", ""));
        assert!(!Helper::ifind("", ""));
    }

    #[test]
    fn tokenize_trim_and_unescape() {
        assert_eq!(Helper::tokenize("a,,b,", ','), vec!["a", "", "b", ""]);
        assert_eq!(Helper::tokenize("", ','), vec![""]);

        let mut s = String::from(" \t\r\nhello world \n ");
        assert_eq!(Helper::trim(&mut s, " \t\r\n"), "hello world");

        let mut all_ws = String::from("   ");
        assert_eq!(Helper::rtrim(&mut all_ws, " "), "");
        let mut lead = String::from("xxabcxx");
        assert_eq!(Helper::ltrim(&mut lead, "x"), "abcxx");

        assert_eq!(Helper::unescape(r#"a\"b\\c\"#), r#"a"b\c"#);
        assert_eq!(Helper::unescape(r"\"), "");
    }
}
