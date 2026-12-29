//! Pure-Rust port of `videolan/vlc` `include/vlc_mime.h` (MIME type recognition helpers).
//!
//! Upstream provenance:
//! - File: `include/vlc_mime.h` (backed by `src/misc/mime.c`)
//! - Copyright (C) 2012 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#![allow(non_snake_case)]

use crate::prelude::*;

/// Fallback MIME type returned when no extension matches.
pub const VLC_MIME_DEFAULT: &str = "application/octet-stream";

/// Mapping entry between a lowercase file extension (including leading `.`) and its MIME type.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MimeExtMapping {
    pub ext: &'static str,
    pub mime: &'static str,
}

/// Canonical VLC extension-to-MIME table matching upstream `src/misc/mime.c`.
pub const EXT_MIME_TABLE: &[MimeExtMapping] = &[
    MimeExtMapping { ext: ".htm", mime: "text/html" },
    MimeExtMapping { ext: ".html", mime: "text/html" },
    MimeExtMapping { ext: ".txt", mime: "text/plain" },
    MimeExtMapping { ext: ".xml", mime: "text/xml" },
    MimeExtMapping { ext: ".dtd", mime: "text/dtd" },
    MimeExtMapping { ext: ".css", mime: "text/css" },
    // image mime
    MimeExtMapping { ext: ".gif", mime: "image/gif" },
    MimeExtMapping { ext: ".jpe", mime: "image/jpeg" },
    MimeExtMapping { ext: ".jpg", mime: "image/jpeg" },
    MimeExtMapping { ext: ".jpeg", mime: "image/jpeg" },
    MimeExtMapping { ext: ".png", mime: "image/png" },
    MimeExtMapping { ext: ".qoi", mime: "image/qoi" },
    MimeExtMapping { ext: ".pct", mime: "image/x-pict" },
    // same as modules/mux/mpjpeg.c
    MimeExtMapping {
        ext: ".mpjpeg",
        mime: "multipart/x-mixed-replace; boundary=7b3cc56e5f51db803f790dad720ed50a",
    },
    // media mime
    MimeExtMapping { ext: ".avi", mime: "video/avi" },
    MimeExtMapping { ext: ".asf", mime: "video/x-ms-asf" },
    MimeExtMapping { ext: ".m1a", mime: "audio/mpeg" },
    MimeExtMapping { ext: ".m2a", mime: "audio/mpeg" },
    MimeExtMapping { ext: ".m1v", mime: "video/mpeg" },
    MimeExtMapping { ext: ".m2v", mime: "video/mpeg" },
    MimeExtMapping { ext: ".mp2", mime: "audio/mpeg" },
    MimeExtMapping { ext: ".mp3", mime: "audio/mpeg" },
    MimeExtMapping { ext: ".mpa", mime: "audio/mpeg" },
    MimeExtMapping { ext: ".mpg", mime: "video/mpeg" },
    MimeExtMapping { ext: ".mpeg", mime: "video/mpeg" },
    MimeExtMapping { ext: ".mpe", mime: "video/mpeg" },
    MimeExtMapping { ext: ".mov", mime: "video/quicktime" },
    MimeExtMapping { ext: ".moov", mime: "video/quicktime" },
    MimeExtMapping { ext: ".oga", mime: "audio/ogg" },
    MimeExtMapping { ext: ".ogg", mime: "application/ogg" },
    MimeExtMapping { ext: ".ogm", mime: "application/ogg" },
    MimeExtMapping { ext: ".ogv", mime: "video/ogg" },
    MimeExtMapping { ext: ".ogx", mime: "application/ogg" },
    MimeExtMapping { ext: ".opus", mime: "audio/ogg; codecs=opus" },
    MimeExtMapping { ext: ".qoa", mime: "audio/qoa" },
    MimeExtMapping { ext: ".spx", mime: "audio/ogg" },
    MimeExtMapping { ext: ".wav", mime: "audio/wav" },
    MimeExtMapping { ext: ".wma", mime: "audio/x-ms-wma" },
    MimeExtMapping { ext: ".wmv", mime: "video/x-ms-wmv" },
    MimeExtMapping { ext: ".webm", mime: "video/webm" },
    MimeExtMapping { ext: ".mp4", mime: "video/mp4" },
];

/// Resolves a URL or filename extension to a static MIME type string.
///
/// Mirrors `vlc_mime_Ext2Mime(const char *psz_url)` from `include/vlc_mime.h`:
/// locates the last `'.'` in `psz_url` and performs an ASCII case-insensitive lookup
/// against [`EXT_MIME_TABLE`], falling back to `"application/octet-stream"`.
pub fn vlc_mime_Ext2Mime(psz_url: &str) -> &'static str {
    if let Some(dot_idx) = psz_url.rfind('.') {
        let ext = &psz_url[dot_idx..];
        for entry in EXT_MIME_TABLE {
            if entry.ext.eq_ignore_ascii_case(ext) {
                return entry.mime;
            }
        }
    }
    VLC_MIME_DEFAULT
}

/// Idiomatic Rust alias for [`vlc_mime_Ext2Mime`].
#[inline]
pub fn ext_to_mime(url: &str) -> &'static str {
    vlc_mime_Ext2Mime(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_extensions_match_upstream_mime_types() {
        assert_eq!(vlc_mime_Ext2Mime("index.html"), "text/html");
        assert_eq!(vlc_mime_Ext2Mime("cover.png"), "image/png");
        assert_eq!(
            vlc_mime_Ext2Mime("stream.mpjpeg"),
            "multipart/x-mixed-replace; boundary=7b3cc56e5f51db803f790dad720ed50a"
        );
        assert_eq!(vlc_mime_Ext2Mime("track.opus"), "audio/ogg; codecs=opus");
        assert_eq!(vlc_mime_Ext2Mime("audio.qoa"), "audio/qoa");
        assert_eq!(vlc_mime_Ext2Mime("movie.mp4"), "video/mp4");
        assert_eq!(ext_to_mime("clip.webm"), "video/webm");
    }

    #[test]
    fn extension_lookup_is_ascii_case_insensitive() {
        assert_eq!(vlc_mime_Ext2Mime("https://example.org/VIDEO.MP4"), "video/mp4");
        assert_eq!(vlc_mime_Ext2Mime("photo.JpEg"), "image/jpeg");
        assert_eq!(vlc_mime_Ext2Mime("DOC.DTD"), "text/dtd");
        assert_eq!(vlc_mime_Ext2Mime("voice.OpUs"), "audio/ogg; codecs=opus");
    }

    #[test]
    fn unknown_or_missing_extension_returns_octet_stream() {
        assert_eq!(vlc_mime_Ext2Mime(""), VLC_MIME_DEFAULT);
        assert_eq!(vlc_mime_Ext2Mime("no_extension"), "application/octet-stream");
        assert_eq!(vlc_mime_Ext2Mime("archive.unknown"), "application/octet-stream");
        assert_eq!(vlc_mime_Ext2Mime("file."), "application/octet-stream");
    }

    #[test]
    fn uses_last_dot_matching_strrchr_semantics() {
        assert_eq!(vlc_mime_Ext2Mime("movie.mp4.txt"), "text/plain");
        assert_eq!(vlc_mime_Ext2Mime("dir.mp4/readme"), "application/octet-stream");
    }
}
