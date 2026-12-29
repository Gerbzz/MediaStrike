//! Pure-Rust port of `videolan/vlc` `src/misc/mime.c` (MIME type recognition).
//!
//! Upstream provenance:
//! - File: `src/misc/mime.c` (and `include/vlc_mime.h`)
//! - Copyright (C) 2004-2012 VLC authors and VideoLAN
//! - Copyright (C) 2004-2007 Rémi Denis-Courmont
//! - Authors: Laurent Aimar, Rémi Denis-Courmont
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Fallback MIME type returned when no file extension matches.
pub const DEFAULT_MIME_TYPE: &str = "application/octet-stream";

/// Mapping from a lowercase dotted file extension to its MIME content type.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct MimeMapping {
    pub ext: &'static str,
    pub mime: &'static str,
}

/// Static extension-to-MIME table matching `ext_mime` in `src/misc/mime.c`.
pub const EXT_MIME: &[MimeMapping] = &[
    // text mime
    MimeMapping { ext: ".htm", mime: "text/html" },
    MimeMapping { ext: ".html", mime: "text/html" },
    MimeMapping { ext: ".txt", mime: "text/plain" },
    MimeMapping { ext: ".xml", mime: "text/xml" },
    MimeMapping { ext: ".dtd", mime: "text/dtd" },
    MimeMapping { ext: ".css", mime: "text/css" },
    // image mime
    MimeMapping { ext: ".gif", mime: "image/gif" },
    MimeMapping { ext: ".jpe", mime: "image/jpeg" },
    MimeMapping { ext: ".jpg", mime: "image/jpeg" },
    MimeMapping { ext: ".jpeg", mime: "image/jpeg" },
    MimeMapping { ext: ".png", mime: "image/png" },
    MimeMapping { ext: ".qoi", mime: "image/qoi" },
    MimeMapping { ext: ".pct", mime: "image/x-pict" },
    // same as modules/mux/mpjpeg.c here:
    MimeMapping {
        ext: ".mpjpeg",
        mime: "multipart/x-mixed-replace; boundary=7b3cc56e5f51db803f790dad720ed50a",
    },
    // media mime
    MimeMapping { ext: ".avi", mime: "video/avi" },
    MimeMapping { ext: ".asf", mime: "video/x-ms-asf" },
    MimeMapping { ext: ".m1a", mime: "audio/mpeg" },
    MimeMapping { ext: ".m2a", mime: "audio/mpeg" },
    MimeMapping { ext: ".m1v", mime: "video/mpeg" },
    MimeMapping { ext: ".m2v", mime: "video/mpeg" },
    MimeMapping { ext: ".mp2", mime: "audio/mpeg" },
    MimeMapping { ext: ".mp3", mime: "audio/mpeg" },
    MimeMapping { ext: ".mpa", mime: "audio/mpeg" },
    MimeMapping { ext: ".mpg", mime: "video/mpeg" },
    MimeMapping { ext: ".mpeg", mime: "video/mpeg" },
    MimeMapping { ext: ".mpe", mime: "video/mpeg" },
    MimeMapping { ext: ".mov", mime: "video/quicktime" },
    MimeMapping { ext: ".moov", mime: "video/quicktime" },
    MimeMapping { ext: ".oga", mime: "audio/ogg" },
    MimeMapping { ext: ".ogg", mime: "application/ogg" },
    MimeMapping { ext: ".ogm", mime: "application/ogg" },
    MimeMapping { ext: ".ogv", mime: "video/ogg" },
    MimeMapping { ext: ".ogx", mime: "application/ogg" },
    MimeMapping { ext: ".opus", mime: "audio/ogg; codecs=opus" },
    MimeMapping { ext: ".qoa", mime: "audio/qoa" },
    MimeMapping { ext: ".spx", mime: "audio/ogg" },
    MimeMapping { ext: ".wav", mime: "audio/wav" },
    MimeMapping { ext: ".wma", mime: "audio/x-ms-wma" },
    MimeMapping { ext: ".wmv", mime: "video/x-ms-wmv" },
    MimeMapping { ext: ".webm", mime: "video/webm" },
    MimeMapping { ext: ".mp4", mime: "video/mp4" },
];

/// Returns the MIME type associated with the file extension at the end of `url`,
/// performing an ASCII case-insensitive match on the substring starting at the
/// final `'.'`, or `"application/octet-stream"` if none matches.
///
/// Mirrors `vlc_mime_Ext2Mime` from `src/misc/mime.c`.
pub fn vlc_mime_ext2mime(url: &str) -> &'static str {
    if let Some(dot_idx) = url.rfind('.') {
        let ext = &url[dot_idx..];
        for entry in EXT_MIME {
            if entry.ext.eq_ignore_ascii_case(ext) {
                return entry.mime;
            }
        }
    }
    DEFAULT_MIME_TYPE
}

/// Upstream C symbol name alias for [`vlc_mime_ext2mime`].
#[allow(non_snake_case)]
#[inline]
pub fn vlc_mime_Ext2Mime(url: &str) -> &'static str {
    vlc_mime_ext2mime(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_extensions_and_case_insensitivity() {
        assert_eq!(vlc_mime_ext2mime("index.html"), "text/html");
        assert_eq!(vlc_mime_ext2mime("INDEX.HTM"), "text/html");
        assert_eq!(vlc_mime_ext2mime("/var/media/song.Mp3"), "audio/mpeg");
        assert_eq!(vlc_mime_ext2mime("http://example.org/video.MP4"), "video/mp4");
        assert_eq!(vlc_mime_ext2mime("track.OPUS"), "audio/ogg; codecs=opus");
        assert_eq!(
            vlc_mime_Ext2Mime("stream.mpjpeg"),
            "multipart/x-mixed-replace; boundary=7b3cc56e5f51db803f790dad720ed50a"
        );
    }

    #[test]
    fn uses_last_dot_like_strrchr() {
        assert_eq!(vlc_mime_ext2mime("archive.mp4.txt"), "text/plain");
        assert_eq!(vlc_mime_ext2mime("my.movie.webm"), "video/webm");
        assert_eq!(vlc_mime_ext2mime("file.mp4/extra"), DEFAULT_MIME_TYPE);
    }

    #[test]
    fn unknown_and_edge_inputs_return_octet_stream() {
        assert_eq!(vlc_mime_ext2mime(""), DEFAULT_MIME_TYPE);
        assert_eq!(vlc_mime_ext2mime("no_extension"), DEFAULT_MIME_TYPE);
        assert_eq!(vlc_mime_ext2mime("trailingdot."), DEFAULT_MIME_TYPE);
        assert_eq!(vlc_mime_ext2mime("unknown.xyz"), DEFAULT_MIME_TYPE);
        assert_eq!(vlc_mime_ext2mime("http://host/path?x=1.2"), DEFAULT_MIME_TYPE);
    }

    #[test]
    fn table_completeness() {
        assert_eq!(EXT_MIME.len(), 41);
        assert!(EXT_MIME.iter().all(|m| m.ext.starts_with('.') && !m.mime.is_empty()));
    }
}
