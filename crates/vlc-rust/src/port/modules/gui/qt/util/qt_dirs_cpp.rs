//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/qt_dirs.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/qt/util/qt_dirs.cpp`
//! - Copyright (C) 2010 the VideoLAN team
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later tree)
//!
//! Provides Qt directory/path-to-URI helpers (`toURI` / `to_uri`), backed by a
//! pure-Rust implementation of `vlc_path2uri` semantics (`src/text/url.c`).

#[allow(unused_imports)]
use crate::prelude::*;

const URI_HEX: &[u8; 16] = b"0123456789ABCDEF";

/// Returns `true` for RFC 3986 section 2.3 unreserved characters (`ALPHA / DIGIT / "-" / "." / "_" / "~"`).
#[inline]
const fn is_uri_safe(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~')
}

/// Percent-encodes a single URI path component according to VLC's `encode_URI_bytes`.
///
/// Unreserved RFC 3986 bytes are kept verbatim; all other bytes (including spaces,
/// `%`, `?`, `#`, and UTF-8 multibyte sequences) are emitted as uppercase `%XX`.
pub fn encode_uri_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        if is_uri_safe(b) {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(URI_HEX[(b >> 4) as usize] as char);
            out.push(URI_HEX[(b & 0x0f) as usize] as char);
        }
    }
    out
}

fn append_encoded_segments(uri: &mut String, tail: &str, split_backslash: bool) {
    let segments: Vec<&str> = if split_backslash {
        tail.split(&['/', '\\'][..]).collect()
    } else {
        tail.split('/').collect()
    };

    for segment in segments {
        uri.push('/');
        uri.push_str(&encode_uri_component(segment));
    }
}

/// Pure-Rust equivalent of `vlc_path2uri(path, scheme)` using an explicit
/// working directory fallback for relative paths.
fn path_to_uri_with_cwd(
    path: &str,
    scheme: Option<&str>,
    cwd: Option<&str>,
) -> VlcResult<String> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg("empty path".to_string()));
    }

    if scheme.is_none() && path == "-" {
        return Ok("fd://0".to_string());
    }

    let effective_scheme = scheme.unwrap_or("file");
    let bytes = path.as_bytes();

    // Windows drive-letter path (e.g. `C:\...` or `C:/...`).
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let drive = bytes[0] as char;
        let rest = &path[2..];
        if !rest.starts_with('\\') && !rest.starts_with('/') {
            return Err(VlcError::Unsupported(
                "drive-letter-relative paths are not supported".to_string(),
            ));
        }
        let mut uri = format!("{effective_scheme}:///{drive}:");
        append_encoded_segments(&mut uri, &rest[1..], true);
        return Ok(uri);
    }

    // Windows UNC path (`\\host\share\...` -> `file://host/share/...`).
    if let Some(after_unc) = path.strip_prefix("\\\\") {
        if let Some(sep_idx) = after_unc.find(&['\\', '/'][..]) {
            let host = &after_unc[..sep_idx];
            let tail = &after_unc[sep_idx + 1..];
            let mut uri = format!("{effective_scheme}://{host}");
            append_encoded_segments(&mut uri, tail, true);
            return Ok(uri);
        }
        return Ok(format!("{effective_scheme}://{after_unc}"));
    }

    // Absolute POSIX path (`/dir/file`) or single-leading-backslash root path (`\dir\file`).
    if let Some(tail) = path.strip_prefix('/') {
        let mut uri = format!("{effective_scheme}://");
        append_encoded_segments(&mut uri, tail, false);
        return Ok(uri);
    }
    if let Some(tail) = path.strip_prefix('\\') {
        let mut uri = format!("{effective_scheme}://");
        append_encoded_segments(&mut uri, tail, true);
        return Ok(uri);
    }

    // Relative path: resolve against the supplied or process current working directory.
    let base = match cwd {
        Some(dir) if !dir.is_empty() => dir.to_string(),
        _ => {
            return Err(VlcError::InvalidArg(
                "cannot resolve relative path without an absolute working directory".to_string(),
            ));
        }
    };

    let sep = if base.contains('\\') { '\\' } else { '/' };
    let joined = if base.ends_with('/') || base.ends_with('\\') {
        format!("{base}{path}")
    } else {
        format!("{base}{sep}{path}")
    };

    path_to_uri_with_cwd(&joined, scheme, None)
}

/// Converts a local filesystem path to a percent-encoded URI (`vlc_path2uri`).
///
/// Relative paths are resolved against `std::env::current_dir()`.
pub fn path_to_uri(path: &str, scheme: Option<&str>) -> VlcResult<String> {
    let cwd = std::env::current_dir()
        .ok()
        .map(|p| p.to_string_lossy().into_owned());
    path_to_uri_with_cwd(path, scheme, cwd.as_deref())
}

/// Converts a path or URI string into a URI (`toURI` in `qt_dirs.cpp`).
///
/// - If `s` already contains `"://"`, it is returned unchanged.
/// - Otherwise, `s` is converted via [`path_to_uri`]`(s, None)`; if conversion
///   fails (e.g. an empty string or unsupported drive-relative path), an empty
///   `String` is returned, matching upstream `toURI`.
pub fn to_uri(s: &str) -> String {
    if s.contains("://") {
        return s.to_string();
    }

    path_to_uri(s, None).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_existing_uris_verbatim() {
        assert_eq!(to_uri("https://example.org/stream.m3u8"), "https://example.org/stream.m3u8");
        assert_eq!(to_uri("file:///C:/Videos/clip.mp4"), "file:///C:/Videos/clip.mp4");
        assert_eq!(to_uri("rtsp://127.0.0.1:8554/live"), "rtsp://127.0.0.1:8554/live");
    }

    #[test]
    fn converts_posix_and_stdin_paths() {
        assert_eq!(to_uri("-"), "fd://0");
        assert_eq!(to_uri("/"), "file:///");
        assert_eq!(
            to_uri("/home/user/My Videos/test #1.mkv"),
            "file:///home/user/My%20Videos/test%20%231.mkv"
        );
        assert_eq!(to_uri("/tmp/folder/"), "file:///tmp/folder/");
    }

    #[test]
    fn converts_windows_drive_and_unc_paths() {
        assert_eq!(
            to_uri(r"C:\Users\Neil\My Music\track 01.flac"),
            "file:///C:/Users/Neil/My%20Music/track%2001.flac"
        );
        assert_eq!(to_uri(r"D:\"), "file:///D:/");
        assert_eq!(
            to_uri(r"\\fileserver\media share\demo.mp4"),
            "file://fileserver/media%20share/demo.mp4"
        );
        assert_eq!(to_uri(r"\\fileserver"), "file://fileserver");
    }

    #[test]
    fn handles_invalid_and_relative_paths() {
        assert_eq!(to_uri(""), "");
        assert_eq!(to_uri("C:relative.mp4"), "");

        let resolved = path_to_uri_with_cwd("clips/intro 1.mp4", None, Some("/var/media"))
            .expect("relative path with absolute cwd should succeed");
        assert_eq!(resolved, "file:///var/media/clips/intro%201.mp4");

        let resolved_win =
            path_to_uri_with_cwd(r"clips\intro 1.mp4", Some("smb"), Some(r"E:\Media"))
                .expect("relative path with Windows cwd should succeed");
        assert_eq!(resolved_win, "smb:///E:/Media/clips/intro%201.mp4");
    }
}
