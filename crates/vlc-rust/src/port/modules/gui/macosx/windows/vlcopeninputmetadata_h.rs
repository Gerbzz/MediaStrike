//! Pure-Rust port of `modules/gui/macosx/windows/VLCOpenInputMetadata.h`
//! from `videolan/vlc`.
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2019 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne # videolan dot org>
//! Licensed under the GNU General Public License as published by the Free
//! Software Foundation; either version 2 of the License, or (at your option)
//! any later version (GPL-2.0-or-later).

use crate::prelude::*;
use std::fmt;

/// Metadata describing an input item to be opened by the VLC macOS interface.
///
/// Mirrors `@interface VLCOpenInputMetadata : NSObject` from
/// `modules/gui/macosx/windows/VLCOpenInputMetadata.h`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcOpenInputMetadata {
    /// MRL of the future input item defining where to search for media.
    ///
    /// Upstream property: `MRLString`.
    /// This is the only required property; if unset or empty, the player does
    /// not know what to play.
    pub mrl_string: String,

    /// Optional property to define the display name of the input item.
    ///
    /// Upstream property: `itemName`.
    /// If `None`, the MRL or (if suitable) a file name will be displayed to
    /// the user.
    pub item_name: Option<String>,

    /// Optional property to define custom playback options.
    ///
    /// Upstream property: `playbackOptions`.
    /// This typically relies on VLC's private API and shall be considered
    /// potentially unstable.
    pub playback_options: Option<Vec<String>>,
}

impl VlcOpenInputMetadata {
    /// Creates a new `VlcOpenInputMetadata` directly from an MRL string.
    pub fn new(mrl_string: impl Into<String>) -> Self {
        Self {
            mrl_string: mrl_string.into(),
            item_name: None,
            playback_options: None,
        }
    }

    /// Creates a new `VlcOpenInputMetadata` with the given file path.
    ///
    /// Mirrors `+ (instancetype)inputMetaWithPath:(NSString *)path;`.
    /// See [`Self::init_with_path`] for details.
    pub fn input_meta_with_path(path: &str) -> VlcResult<Self> {
        Self::init_with_path(path)
    }

    /// Initializes a `VlcOpenInputMetadata` with the given file path.
    ///
    /// Mirrors `- (instancetype)initWithPath:(NSString *)path;`.
    /// Initializes the metadata with `mrl_string` referring to the file given
    /// by `path`. It is not verified that the file actually exists on disk, so
    /// this succeeds regardless of the presence of the file (unless `path` is
    /// empty or contains an interior NUL byte).
    pub fn init_with_path(path: &str) -> VlcResult<Self> {
        let mrl = path_to_file_uri(path)?;
        Ok(Self::new(mrl))
    }

    /// Returns the MRL string (`MRLString`).
    pub fn mrl_string(&self) -> &str {
        &self.mrl_string
    }

    /// Sets the MRL string (`MRLString`).
    pub fn set_mrl_string(&mut self, mrl_string: impl Into<String>) {
        self.mrl_string = mrl_string.into();
    }

    /// Builder-style setter for `mrl_string`.
    pub fn with_mrl_string(mut self, mrl_string: impl Into<String>) -> Self {
        self.mrl_string = mrl_string.into();
        self
    }

    /// Returns the optional item display name (`itemName`).
    pub fn item_name(&self) -> Option<&str> {
        self.item_name.as_deref()
    }

    /// Sets or clears the optional item display name (`itemName`).
    pub fn set_item_name(&mut self, item_name: Option<String>) {
        self.item_name = item_name;
    }

    /// Builder-style setter for `item_name`.
    pub fn with_item_name(mut self, item_name: impl Into<String>) -> Self {
        self.item_name = Some(item_name.into());
        self
    }

    /// Returns the optional list of custom playback options (`playbackOptions`).
    pub fn playback_options(&self) -> Option<&[String]> {
        self.playback_options.as_deref()
    }

    /// Sets or clears the custom playback options (`playbackOptions`).
    pub fn set_playback_options(&mut self, playback_options: Option<Vec<String>>) {
        self.playback_options = playback_options;
    }

    /// Builder-style setter for `playback_options`.
    pub fn with_playback_options<I, S>(mut self, options: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.playback_options = Some(options.into_iter().map(Into::into).collect());
        self
    }

    /// Appends a single custom playback option, initializing the list if `None`.
    pub fn add_playback_option(&mut self, option: impl Into<String>) {
        self.playback_options
            .get_or_insert_with(Vec::new)
            .push(option.into());
    }

    /// Returns `true` if the required `mrl_string` property is non-empty.
    pub fn is_valid(&self) -> bool {
        !self.mrl_string.is_empty()
    }

    /// Resolves the user-facing display name according to the `itemName` contract:
    /// returns `item_name` if present and non-empty; otherwise returns a suitable
    /// trailing file name from `mrl_string` or falls back to the full MRL.
    pub fn resolved_display_name(&self) -> Option<&str> {
        if let Some(name) = self.item_name.as_deref().filter(|s| !s.is_empty()) {
            return Some(name);
        }
        if self.mrl_string.is_empty() {
            return None;
        }
        let after_scheme = match self.mrl_string.split_once("://") {
            Some((_, rest)) => rest,
            None => self.mrl_string.as_str(),
        };
        if let Some((_, file_name)) = after_scheme.rsplit_once('/')
            && !file_name.is_empty()
        {
            return Some(file_name);
        }
        Some(&self.mrl_string)
    }

    /// Converts the available fields into a [`VlcMeta`] map.
    pub fn to_vlc_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        if !self.mrl_string.is_empty() {
            meta.set("mrl", self.mrl_string.clone());
        }
        if let Some(name) = self.item_name.as_deref().filter(|s| !s.is_empty()) {
            meta.set("title", name);
        }
        meta
    }
}

impl fmt::Display for VlcOpenInputMetadata {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.resolved_display_name() {
            Some(name) => write!(f, "{name}"),
            None => write!(f, "<empty VLCOpenInputMetadata>"),
        }
    }
}

/// Converts a local filesystem path into a `file://` URI, matching the behavior
/// of `vlc_path2uri(path, "file")` used by `-[VLCOpenInputMetadata initWithPath:]`.
pub fn path_to_file_uri(path: &str) -> VlcResult<String> {
    if path.is_empty() {
        return Err(VlcError::InvalidArg("path must not be empty".to_string()));
    }
    if path.as_bytes().contains(&0) {
        return Err(VlcError::InvalidArg(
            "path must not contain NUL bytes".to_string(),
        ));
    }

    let bytes = path.as_bytes();
    let is_unc = path.starts_with("\\\\");
    let is_drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    let is_posix_abs = path.starts_with('/');

    let mut uri = String::from("file://");
    if is_unc {
        let normalized = path[2..].replace('\\', "/");
        encode_uri_path(&normalized, false, &mut uri);
    } else if is_posix_abs {
        encode_uri_path(path, false, &mut uri);
    } else if is_drive {
        uri.push('/');
        let normalized = path.replace('\\', "/");
        encode_uri_path(&normalized, true, &mut uri);
    } else {
        let cwd = std::env::current_dir().map_err(|e| VlcError::Io(e.to_string()))?;
        let joined = cwd.join(path);
        let joined_str = joined
            .to_str()
            .ok_or_else(|| VlcError::InvalidArg("path is not valid UTF-8".to_string()))?;
        let normalized = joined_str.replace('\\', "/");
        if !normalized.starts_with('/') {
            uri.push('/');
        }
        let j_bytes = normalized.as_bytes();
        let joined_has_drive =
            j_bytes.len() >= 2 && j_bytes[0].is_ascii_alphabetic() && j_bytes[1] == b':';
        encode_uri_path(&normalized, joined_has_drive, &mut uri);
    }

    Ok(uri)
}

fn encode_uri_path(path: &str, preserve_drive_colon: bool, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for (idx, &b) in path.as_bytes().iter().enumerate() {
        let is_unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~');
        let is_drive_colon = preserve_drive_colon && idx == 1 && b == b':';
        if is_unreserved || b == b'/' || is_drive_colon {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_init_with_posix_path_encodes_file_mrl() {
        let meta =
            VlcOpenInputMetadata::input_meta_with_path("/Users/fkuehne/Movies/clip #1 (test).mp4")
                .expect("non-existent POSIX path should succeed");
        assert_eq!(
            meta.mrl_string(),
            "file:///Users/fkuehne/Movies/clip%20%231%20%28test%29.mp4"
        );
        assert_eq!(meta.item_name(), None);
        assert_eq!(meta.playback_options(), None);
        assert!(meta.is_valid());
    }

    #[test]
    fn test_init_with_windows_and_unc_paths() {
        let local = VlcOpenInputMetadata::init_with_path(r"C:\Media\100% clip.mkv")
            .expect("Windows drive path should succeed");
        assert_eq!(local.mrl_string(), "file:///C:/Media/100%25%20clip.mkv");

        let unc = VlcOpenInputMetadata::init_with_path(r"\\nas\videos\concert.ts")
            .expect("UNC path should succeed");
        assert_eq!(unc.mrl_string(), "file://nas/videos/concert.ts");
    }

    #[test]
    fn test_invalid_paths_return_error() {
        assert!(matches!(
            VlcOpenInputMetadata::init_with_path(""),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            VlcOpenInputMetadata::input_meta_with_path("/tmp/bad\0path.mp4"),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_optional_properties_display_name_and_vlc_meta() {
        let mut meta = VlcOpenInputMetadata::new("https://streams.videolan.org/live/demo.m3u8");
        assert_eq!(meta.resolved_display_name(), Some("demo.m3u8"));

        meta.set_item_name(Some("VideoLAN Live Demo".to_string()));
        meta.add_playback_option(":network-caching=1000");
        meta.add_playback_option(":no-audio");

        assert_eq!(meta.resolved_display_name(), Some("VideoLAN Live Demo"));
        assert_eq!(meta.to_string(), "VideoLAN Live Demo");
        assert_eq!(
            meta.playback_options(),
            Some(
                [
                    ":network-caching=1000".to_string(),
                    ":no-audio".to_string()
                ]
                .as_slice()
            )
        );

        let vlc_meta = meta.to_vlc_meta();
        assert_eq!(
            vlc_meta.get("mrl"),
            Some("https://streams.videolan.org/live/demo.m3u8")
        );
        assert_eq!(vlc_meta.get("title"), Some("VideoLAN Live Demo"));

        let root_mrl = VlcOpenInputMetadata::new("https://example.org");
        assert_eq!(root_mrl.resolved_display_name(), Some("https://example.org"));
    }
}
