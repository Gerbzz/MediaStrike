//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/qt_dirs.hpp`.
//!
//! String directory and URI helpers for the Qt interface (`toNativeSeparators`,
//! `removeTrailingSlash`, `toNativeSepNoSlash`, `colon_escape`, `colon_unescape`,
//! and `toURI`).
//!
//! Upstream provenance: `modules/gui/qt/util/qt_dirs.hpp`
//! License: GPL-2.0-or-later / LGPL-2.1-or-later (VideoLAN team, 2006–2010).

use std::fmt::Write as _;
use std::path::MAIN_SEPARATOR;

use crate::prelude::*;

/// Converts forward slashes (`'/'`) to the native path separator
/// (`'\\'` on Windows, `'/'` on Unix), matching `QDir::toNativeSeparators`.
///
/// Upstream macro: `toNativeSeparators( s )`
pub fn to_native_separators(s: &str) -> String {
    to_native_separators_with(s, MAIN_SEPARATOR)
}

/// Converts forward slashes (`'/'`) to an explicit separator `native_sep`.
pub fn to_native_separators_with(s: &str, native_sep: char) -> String {
    if native_sep == '/' {
        s.to_owned()
    } else {
        s.replace('/', &native_sep.to_string())
    }
}

/// Removes a single trailing `'/'` if the string length exceeds 1 character,
/// preserving a root `"/"` path.
///
/// Upstream function: `removeTrailingSlash( QString&& s )`
pub fn remove_trailing_slash(s: &str) -> String {
    let mut out = s.to_owned();
    if out.chars().count() > 1 && out.ends_with('/') {
        out.pop();
    }
    out
}

/// Removes a single trailing `'/'` (when length > 1) and converts forward
/// slashes to native path separators.
///
/// Upstream macro: `toNativeSepNoSlash( a )`
pub fn to_native_sep_no_slash(s: &str) -> String {
    to_native_separators(&remove_trailing_slash(s))
}

/// Variant of [`to_native_sep_no_slash`] with an explicit separator.
pub fn to_native_sep_no_slash_with(s: &str, native_sep: char) -> String {
    to_native_separators_with(&remove_trailing_slash(s), native_sep)
}

/// Escapes every `':'` character as `"\\:"`.
///
/// Upstream function: `colon_escape( QString s )`
pub fn colon_escape(s: &str) -> String {
    s.replace(':', "\\:")
}

/// Unescapes every `"\\:"` sequence back to `':'` and trims leading/trailing
/// whitespace (`QString::trimmed()`).
///
/// Upstream function: `colon_unescape( QString s )`
pub fn colon_unescape(s: &str) -> String {
    s.replace("\\:", ":").trim().to_owned()
}

/// Converts a path or MRL string to a URI string, matching `toURI( const QString& s )`.
///
/// If `s` already contains `"://"`, it is returned unchanged. Otherwise, an
/// absolute local or UNC path is converted into a `file://` URI; empty or
/// invalid relative paths yield an empty string `""`.
///
/// Upstream declaration: `QString toURI( const QString& s );`
pub fn to_uri(s: &str) -> String {
    try_to_uri(s).unwrap_or_default()
}

/// Fallible counterpart to [`to_uri`] returning a [`VlcResult`].
pub fn try_to_uri(s: &str) -> VlcResult<String> {
    if s.contains("://") {
        return Ok(s.to_owned());
    }
    if s.is_empty() {
        return Err(VlcError::InvalidArg("empty path cannot be converted to URI".to_owned()));
    }

    let bytes = s.as_bytes();

    // UNC path: `\\server\share\...` or `//server/share/...`
    if bytes.len() >= 2
        && ((bytes[0] == b'\\' && bytes[1] == b'\\') || (bytes[0] == b'/' && bytes[1] == b'/'))
    {
        let rest = &s[2..];
        let mut out = String::from("file://");
        percent_encode_path(rest, &mut out);
        return Ok(out);
    }

    // Windows drive path: `C:\...` or `C:/...`
    if bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && (bytes[2] == b'\\' || bytes[2] == b'/')
    {
        let drive = bytes[0] as char;
        let rest = &s[2..];
        let mut out = String::with_capacity(8 + s.len());
        out.push_str("file:///");
        out.push(drive);
        out.push(':');
        percent_encode_path(rest, &mut out);
        return Ok(out);
    }

    // POSIX absolute path: `/...`
    if bytes[0] == b'/' {
        let mut out = String::with_capacity(7 + s.len());
        out.push_str("file://");
        percent_encode_path(s, &mut out);
        return Ok(out);
    }

    Err(VlcError::InvalidArg(format!(
        "relative path without scheme cannot be converted to URI: {s}"
    )))
}

fn percent_encode_path(path: &str, out: &mut String) {
    for &b in path.as_bytes() {
        match b {
            b'\\' | b'/' => out.push('/'),
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char);
            }
            _ => {
                let _ = write!(out, "%{b:02X}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_trailing_slash_preserves_root_and_strips_one_slash() {
        assert_eq!(remove_trailing_slash(""), "");
        assert_eq!(remove_trailing_slash("/"), "/");
        assert_eq!(remove_trailing_slash("/foo/bar/"), "/foo/bar");
        assert_eq!(remove_trailing_slash("/foo/bar//"), "/foo/bar/");
        assert_eq!(remove_trailing_slash("/foo/bar"), "/foo/bar");
    }

    #[test]
    fn native_separators_and_no_slash_behave_consistently() {
        assert_eq!(to_native_separators_with("a/b/c/", '\\'), "a\\b\\c\\");
        assert_eq!(to_native_separators_with("a/b/c/", '/'), "a/b/c/");
        assert_eq!(to_native_sep_no_slash_with("/foo/bar/", '\\'), "\\foo\\bar");
        assert_eq!(to_native_sep_no_slash_with("/", '\\'), "\\");
        assert_eq!(to_native_sep_no_slash_with("/foo/bar/", '/'), "/foo/bar");
    }

    #[test]
    fn colon_escape_and_unescape_roundtrip_and_trim() {
        assert_eq!(colon_escape("C:\\media:01"), "C\\:\\media\\:01");
        assert_eq!(colon_unescape("  C\\:\\media\\:01 \n\t "), "C:\\media:01");
        assert_eq!(colon_unescape(&colon_escape("a:b:c")), "a:b:c");
    }

    #[test]
    fn to_uri_handles_schemes_paths_and_errors() {
        assert_eq!(
            to_uri("https://example.com/a b.mkv"),
            "https://example.com/a b.mkv"
        );
        assert_eq!(to_uri("/home/user/my video.mp4"), "file:///home/user/my%20video.mp4");
        assert_eq!(
            to_uri("C:\\Users\\vlc\\clip #1.mkv"),
            "file:///C:/Users/vlc/clip%20%231.mkv"
        );
        assert_eq!(
            to_uri("\\\\nas\\media\\film.mp4"),
            "file://nas/media/film.mp4"
        );
        assert_eq!(to_uri(""), "");
        assert_eq!(to_uri("relative/file.mp4"), "");
        assert!(matches!(try_to_uri("relative/file.mp4"), Err(VlcError::InvalidArg(_))));
    }
}
