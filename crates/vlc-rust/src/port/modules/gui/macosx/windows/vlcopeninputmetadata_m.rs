//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/VLCOpenInputMetadata.m`
//! (and its companion interface `VLCOpenInputMetadata.h`, using `vlc_path2uri` semantics
//! from `src/text/url.c`).
//!
//! Upstream copyright & license provenance:
//! - `modules/gui/macosx/windows/VLCOpenInputMetadata.m` / `.h`:
//!   Copyright (C) 2019 VLC authors and VideoLAN, licensed under GPL-2.0-or-later.
//! - `src/text/url.c` (`vlc_path2uri`):
//!   Copyright (C) 2006-2012 VLC authors and VideoLAN, licensed under LGPL-2.1-or-later.

use crate::prelude::*;
use std::fmt::Write as _;

const URI_HEX: &[u8; 16] = b"0123456789ABCDEF";

/// Metadata describing an input item to be opened from the macOS interface.
///
/// Mirrors `VLCOpenInputMetadata` from
/// `modules/gui/macosx/windows/VLCOpenInputMetadata.h` and `.m`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcOpenInputMetadata {
    /// MRL of the future input item defining where to search for media
    /// (`@property (readwrite, copy) NSString *MRLString`).
    pub mrl_string: String,
    /// Optional human-readable display name for the item
    /// (`@property (readwrite, copy) NSString *itemName`).
    pub item_name: Option<String>,
    /// Optional custom playback options passed to the input item
    /// (`@property (readwrite, copy) NSArray<NSString *> *playbackOptions`).
    pub playback_options: Vec<String>,
}

/// Objective-C name alias for `VlcOpenInputMetadata`.
#[allow(non_camel_case_types)]
pub type VLCOpenInputMetadata = VlcOpenInputMetadata;

impl VlcOpenInputMetadata {
    /// Creates a new metadata descriptor directly from an MRL string.
    pub fn new(mrl_string: impl Into<String>) -> Self {
        Self {
            mrl_string: mrl_string.into(),
            item_name: None,
            playback_options: Vec::new(),
        }
    }

    /// Creates a new `VlcOpenInputMetadata` with the given file path.
    ///
    /// Mirrors `+[VLCOpenInputMetadata inputMetaWithPath:]`.
    pub fn input_meta_with_path(path: &str) -> VlcResult<Self> {
        Self::with_path(path)
    }

    /// Initializes a new `VlcOpenInputMetadata` with the `mrl_string` referring to
    /// the file given by `path`.
    ///
    /// Mirrors `-[VLCOpenInputMetadata initWithPath:]`. Note that existence of the
    /// file on disk is not checked; any valid path string succeeds regardless of
    /// whether the file is present.
    pub fn with_path(path: &str) -> VlcResult<Self> {
        let mrl = vlc_path2uri(path, Some("file"))?;
        Ok(Self {
            mrl_string: mrl,
            item_name: None,
            playback_options: Vec::new(),
        })
    }

    /// Optional-input variant of [`Self::with_path`] mirroring passing a nullable
    /// `NSString *` to `-[VLCOpenInputMetadata initWithPath:]`.
    pub fn with_optional_path(path: Option<&str>) -> VlcResult<Self> {
        match path {
            Some(p) => Self::with_path(p),
            None => Err(VlcError::InvalidArg("path must not be nil".to_string())),
        }
    }

    /// Returns the MRL string (`MRLString`).
    pub fn mrl_string(&self) -> &str {
        &self.mrl_string
    }

    /// Updates the MRL string (`MRLString`).
    pub fn set_mrl_string(&mut self, mrl: impl Into<String>) {
        self.mrl_string = mrl.into();
    }

    /// Returns the optional item display name (`itemName`).
    pub fn item_name(&self) -> Option<&str> {
        self.item_name.as_deref()
    }

    /// Sets or clears the optional item display name (`itemName`).
    pub fn set_item_name(&mut self, name: Option<String>) {
        self.item_name = name;
    }

    /// Returns the custom playback options slice (`playbackOptions`).
    pub fn playback_options(&self) -> &[String] {
        &self.playback_options
    }

    /// Replaces the custom playback options list (`playbackOptions`).
    pub fn set_playback_options(&mut self, options: Vec<String>) {
        self.playback_options = options;
    }

    /// Appends a single playback option to `playback_options`.
    pub fn add_playback_option(&mut self, option: impl Into<String>) {
        self.playback_options.push(option.into());
    }
}

/// Returns `true` if `byte` is an RFC 3986 §2.3 unreserved URI character.
#[inline]
const fn is_uri_safe(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
}

/// Percent-encodes a single URI component per RFC 3986 §2.3 (`encode_URI_bytes`).
pub fn vlc_uri_encode(component: &str) -> String {
    let bytes = component.as_bytes();
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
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

/// Appends `/<encoded_segment>` components from a slash/separator-delimited tail.
fn append_encoded_segments(uri: &mut String, mut rest: &str, sep: char) {
    loop {
        let rest_bytes = rest.strip_prefix(sep).unwrap_or(rest);
        match rest_bytes.find(sep) {
            Some(idx) => {
                let (seg, tail) = rest_bytes.split_at(idx);
                uri.push('/');
                uri.push_str(&vlc_uri_encode(seg));
                rest = tail;
            }
            None => {
                uri.push('/');
                uri.push_str(&vlc_uri_encode(rest_bytes));
                break;
            }
        }
    }
}

/// Converts a local UTF-8 file path to a URI using `scheme` (defaults to `"file"`).
///
/// Mirrors `vlc_path2uri(const char *path, const char *scheme)` from `src/text/url.c`
/// as invoked by `-[VLCOpenInputMetadata initWithPath:]`.
pub fn vlc_path2uri(path: &str, scheme: Option<&str>) -> VlcResult<String> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg("path must not be empty".to_string()));
    }

    if scheme.is_none() && path == "-" {
        return Ok("fd://0".to_string());
    }

    let scheme_str = scheme.unwrap_or("file");
    let bytes = path.as_bytes();

    // Windows drive-letter path (e.g. `C:\dir\file` or `C:/dir/file`)
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        let drive = bytes[0] as char;
        let tail = &path[2..];
        let sep = if tail.starts_with('\\') {
            '\\'
        } else if tail.starts_with('/') {
            '/'
        } else {
            return Err(VlcError::Unsupported(
                "drive-relative paths are not supported".to_string(),
            ));
        };
        let mut uri = format!("{scheme_str}:///{drive}:");
        append_encoded_segments(&mut uri, tail, sep);
        return Ok(uri);
    }

    // Windows UNC path (`\\host\share\path` -> `file://host/share/path`)
    if let Some(unc_rest) = path.strip_prefix("\\\\") {
        let host_end = unc_rest.find('\\').unwrap_or(unc_rest.len());
        let (host, tail) = unc_rest.split_at(host_end);
        let mut uri = String::new();
        let _ = write!(&mut uri, "file://{host}");
        if !tail.is_empty() {
            append_encoded_segments(&mut uri, tail, '\\');
        }
        return Ok(uri);
    }

    // POSIX / macOS absolute path (`/dir/file` -> `file:///dir/file`)
    if path.starts_with('/') {
        let mut uri = format!("{scheme_str}://");
        append_encoded_segments(&mut uri, path, '/');
        return Ok(uri);
    }

    // Relative path: resolve against the current working directory.
    let cwd = std::env::current_dir()
        .map_err(|e| VlcError::Io(format!("failed to determine current directory: {e}")))?;
    let joined = cwd.join(path);
    let joined_str = joined.to_str().ok_or_else(|| {
        VlcError::InvalidArg("resolved path is not valid UTF-8".to_string())
    })?;
    vlc_path2uri(joined_str, Some(scheme_str))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_posix_path_encodes_spaces_and_special_chars() {
        let meta = VlcOpenInputMetadata::input_meta_with_path(
            "/Users/alice/Movies/My Clip #1 (100%).mkv",
        )
        .expect("valid POSIX path should build metadata");

        assert_eq!(
            meta.mrl_string(),
            "file:///Users/alice/Movies/My%20Clip%20%231%20%28100%25%29.mkv"
        );
        assert_eq!(meta.item_name(), None);
        assert!(meta.playback_options().is_empty());
    }

    #[test]
    fn init_with_root_and_utf8_paths() {
        let root = VlcOpenInputMetadata::with_path("/").expect("root path should succeed");
        assert_eq!(root.mrl_string(), "file:///");

        let utf8 = VlcOpenInputMetadata::with_path("/tmp/café.mp4")
            .expect("UTF-8 path should percent-encode non-ASCII bytes");
        assert_eq!(utf8.mrl_string(), "file:///tmp/caf%C3%A9.mp4");
    }

    #[test]
    fn empty_or_nil_path_returns_invalid_arg() {
        assert!(matches!(
            VlcOpenInputMetadata::with_path(""),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcOpenInputMetadata::with_optional_path(None),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn optional_properties_and_windows_drive_paths() {
        let mut meta = VlcOpenInputMetadata::with_path("C:\\Media\\Test Video.mp4")
            .expect("drive path should convert to file URI");
        assert_eq!(meta.mrl_string(), "file:///C:/Media/Test%20Video.mp4");

        meta.set_item_name(Some("Test Video".to_string()));
        meta.add_playback_option(":no-audio");
        meta.add_playback_option(":start-time=12.5");

        assert_eq!(meta.item_name(), Some("Test Video"));
        assert_eq!(
            meta.playback_options(),
            &[":no-audio".to_string(), ":start-time=12.5".to_string()]
        );
    }

    #[test]
    fn relative_path_resolves_to_file_uri() {
        let meta = VlcOpenInputMetadata::with_path("sample_clip.mp4")
            .expect("relative path should resolve against cwd");
        assert!(meta.mrl_string().starts_with("file:///"));
        assert!(meta.mrl_string().ends_with("/sample_clip.mp4"));
    }
}
