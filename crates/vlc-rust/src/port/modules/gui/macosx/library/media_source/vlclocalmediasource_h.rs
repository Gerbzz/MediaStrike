//! Pure-Rust port of `modules/gui/macosx/library/media-source/VLCLocalMediaSource.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/media-source/VLCLocalMediaSource.h`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra `<developer@claudiocambra.com>`
//! - License: GPL-2.0-or-later (as declared in the upstream header)
//!
//! In upstream VLC, `VLCLocalMediaSource.h` imports `VLCMediaSource.h` and declares
//! `@interface VLCLocalMediaSource : VLCMediaSource` inside
//! `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END`. This module faithfully
//! preserves the class/inheritance contract, non-null surface types, and local
//! media source semantics in safe, self-contained pure Rust.

use std::fs;
use std::path::{Path, PathBuf};

use crate::prelude::*;

/// Upstream Objective-C class name declared by `VLCLocalMediaSource.h`.
pub const VLC_LOCAL_MEDIA_SOURCE_CLASS: &str = "VLCLocalMediaSource";

/// Upstream Objective-C superclass imported via `#import "VLCMediaSource.h"`.
pub const VLC_LOCAL_MEDIA_SOURCE_SUPERCLASS: &str = "VLCMediaSource";

/// Mirrors `NS_ASSUME_NONNULL_BEGIN` / `NS_ASSUME_NONNULL_END` in the header.
pub const NONNULL_ASSUMED: bool = true;

/// Services discovery category mirroring `enum services_discovery_category_e`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ServicesDiscoveryCategory {
    Disc,
    Devices,
    Lan,
    Podcasts,
    #[default]
    LocalDirs,
}

impl ServicesDiscoveryCategory {
    /// Human-readable category description matching `VLCMediaSource.categoryDescription`.
    pub const fn description(self) -> &'static str {
        match self {
            Self::Disc => "Discs",
            Self::Devices => "Devices",
            Self::Lan => "Local Network",
            Self::Podcasts => "Podcasts",
            Self::LocalDirs => "My Folders",
        }
    }
}

/// Change notification event mirroring `VLCMediaSourceNodeChange`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MediaSourceNodeChange {
    ChildrenUpdated,
    Invalidated,
}

/// Non-null input node descriptor mirroring `VLCInputNode` referenced by `VLCMediaSource`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LocalInputNode {
    pub mrl: String,
    pub title: String,
    pub is_directory: bool,
    pub children: Vec<LocalInputNode>,
    pub meta: VlcMeta,
}

impl LocalInputNode {
    /// Creates a new non-null `LocalInputNode` for the given MRL and title.
    pub fn new(mrl: impl Into<String>, title: impl Into<String>, is_directory: bool) -> Self {
        Self {
            mrl: mrl.into(),
            title: title.into(),
            is_directory,
            children: Vec::new(),
            meta: VlcMeta::new(),
        }
    }

    /// Returns `true` when the node's MRL uses the `file://` scheme.
    pub fn is_file_url(&self) -> bool {
        is_file_mrl(&self.mrl)
    }

    /// Extracts a local filesystem [`PathBuf`] if the MRL is a `file://` URL.
    pub fn file_path(&self) -> Option<PathBuf> {
        file_mrl_to_path(&self.mrl)
    }

    /// Appends a child node to this input node.
    pub fn add_child(&mut self, child: LocalInputNode) {
        self.children.push(child);
    }

    /// Removes all child nodes from this input node.
    pub fn clear_children(&mut self) {
        self.children.clear();
    }
}

/// Base interface contract inherited from `VLCMediaSource` (`#import "VLCMediaSource.h"`).
pub trait VlcMediaSource {
    /// Returns the human-readable media source description.
    fn media_source_description(&self) -> &str;

    /// Returns the root input node of this media source.
    fn root_node(&self) -> &LocalInputNode;

    /// Returns a mutable reference to the root input node.
    fn root_node_mut(&mut self) -> &mut LocalInputNode;

    /// Returns the services discovery category for this media source.
    fn category(&self) -> ServicesDiscoveryCategory;

    /// Returns the human-readable category description.
    fn category_description(&self) -> &'static str {
        self.category().description()
    }

    /// Counts direct children of `node`, returning `Ok(None)` when this source
    /// cannot count children directly (matching `VLCMediaSource.h` contract).
    fn child_count_for_input_node(&self, node: &LocalInputNode) -> VlcResult<Option<usize>>;

    /// Clears cached child nodes for the given node.
    fn clear_child_nodes_for_node(&self, node: &mut LocalInputNode) {
        node.clear_children();
    }

    /// Validates that `node` can be preparsed within this media source's tree.
    fn preparse_input_node_within_tree(&self, node: &LocalInputNode) -> VlcResult<()>;
}

/// Shared base state representing the `VLCMediaSource` superclass fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMediaSourceBase {
    pub description: String,
    pub category: ServicesDiscoveryCategory,
    pub root_node: LocalInputNode,
    pub preparser_attached: bool,
}

impl Default for VlcMediaSourceBase {
    fn default() -> Self {
        Self {
            description: String::from("Local Media Source"),
            category: ServicesDiscoveryCategory::LocalDirs,
            root_node: LocalInputNode::new("file:///", "Root", true),
            preparser_attached: false,
        }
    }
}

/// Pure-Rust representation of `@interface VLCLocalMediaSource : VLCMediaSource`.
///
/// Subclasses `VLCMediaSource` to support local filesystem-backed media trees,
/// file URL inspection, and non-hidden directory child enumeration.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcLocalMediaSource {
    base: VlcMediaSourceBase,
}

impl VlcLocalMediaSource {
    /// Creates a `VLCLocalMediaSource` from explicit base state.
    pub fn with_base(base: VlcMediaSourceBase) -> Self {
        Self { base }
    }

    /// Mirrors `-[VLCMediaSource initForLocalDevices:]`.
    pub fn for_local_devices(preparser_attached: bool) -> Self {
        Self {
            base: VlcMediaSourceBase {
                description: String::from("Local Devices"),
                category: ServicesDiscoveryCategory::Devices,
                root_node: LocalInputNode::new("file:///", "Local Devices", true),
                preparser_attached,
            },
        }
    }

    /// Mirrors `-[VLCMediaSource initMyFoldersMediaSourceWithPreparser:]`.
    pub fn my_folders(preparser_attached: bool) -> Self {
        Self {
            base: VlcMediaSourceBase {
                description: String::from("My Folders"),
                category: ServicesDiscoveryCategory::LocalDirs,
                root_node: LocalInputNode::new("file:///", "My Folders", true),
                preparser_attached,
            },
        }
    }

    /// Mirrors `-[VLCMediaSource initWithFolderMrl:andPreparser:]`.
    pub fn with_folder_mrl(mrl: impl Into<String>, preparser_attached: bool) -> VlcResult<Self> {
        let mrl_string = mrl.into();
        if mrl_string.trim().is_empty() {
            return Err(VlcError::InvalidArg(String::from("folder MRL must not be empty")));
        }
        let title = path_title_from_mrl(&mrl_string);
        Ok(Self {
            base: VlcMediaSourceBase {
                description: title.clone(),
                category: ServicesDiscoveryCategory::LocalDirs,
                root_node: LocalInputNode::new(mrl_string, title, true),
                preparser_attached,
            },
        })
    }

    /// Returns a reference to the underlying `VLCMediaSource` base state.
    pub fn as_base(&self) -> &VlcMediaSourceBase {
        &self.base
    }

    /// Returns a mutable reference to the underlying `VLCMediaSource` base state.
    pub fn as_base_mut(&mut self) -> &mut VlcMediaSourceBase {
        &mut self.base
    }

    /// Returns the upstream Objective-C class metadata `(class, superclass)`.
    pub const fn objc_hierarchy() -> (&'static str, &'static str) {
        (VLC_LOCAL_MEDIA_SOURCE_CLASS, VLC_LOCAL_MEDIA_SOURCE_SUPERCLASS)
    }

    /// Returns `true` if `node` is eligible for local filesystem observation.
    pub fn can_observe_node(&self, node: &LocalInputNode) -> bool {
        node.is_file_url()
    }
}

impl VlcMediaSource for VlcLocalMediaSource {
    fn media_source_description(&self) -> &str {
        &self.base.description
    }

    fn root_node(&self) -> &LocalInputNode {
        &self.base.root_node
    }

    fn root_node_mut(&mut self) -> &mut LocalInputNode {
        &mut self.base.root_node
    }

    fn category(&self) -> ServicesDiscoveryCategory {
        self.base.category
    }

    fn child_count_for_input_node(&self, node: &LocalInputNode) -> VlcResult<Option<usize>> {
        let Some(path) = node.file_path() else {
            // Non-file URLs delegate to the superclass contract, which returns nil without error.
            return Ok(None);
        };

        if !path.exists() {
            return Err(VlcError::NotFound(path.display().to_string()));
        }

        let entries = fs::read_dir(&path).map_err(|err| VlcError::Io(err.to_string()))?;
        let mut count = 0usize;
        for entry_res in entries {
            let entry = entry_res.map_err(|err| VlcError::Io(err.to_string()))?;
            if is_hidden_entry_name(&entry.file_name().to_string_lossy()) {
                continue;
            }
            let entry_path = entry.path();
            if entry_path.is_dir() || is_playable_media_path(&entry_path) {
                count += 1;
            }
        }
        Ok(Some(count))
    }

    fn preparse_input_node_within_tree(&self, node: &LocalInputNode) -> VlcResult<()> {
        if node.mrl.trim().is_empty() {
            return Err(VlcError::InvalidArg(String::from("input node MRL is empty")));
        }
        if !self.base.preparser_attached {
            return Err(VlcError::NoObj);
        }
        Ok(())
    }
}

/// Returns `true` when `mrl` is a `file://` URL.
pub fn is_file_mrl(mrl: &str) -> bool {
    mrl.starts_with("file://")
}

/// Converts a `file://` MRL into a local [`PathBuf`], decoding common percent-escapes.
pub fn file_mrl_to_path(mrl: &str) -> Option<PathBuf> {
    let rest = mrl.strip_prefix("file://")?;
    let path_part = if let Some(after_localhost) = rest.strip_prefix("localhost/") {
        format!("/{after_localhost}")
    } else {
        rest.to_string()
    };
    let decoded = percent_decode_utf8(&path_part);
    if decoded.is_empty() {
        return None;
    }
    Some(PathBuf::from(strip_windows_drive_leading_slash(&decoded)))
}

fn strip_windows_drive_leading_slash(path: &str) -> &str {
    let bytes = path.as_bytes();
    if bytes.len() >= 3
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
    {
        &path[1..]
    } else {
        path
    }
}

/// Converts a local filesystem [`Path`] into a `file://` MRL.
pub fn path_to_file_mrl(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    if raw.starts_with('/') {
        format!("file://{raw}")
    } else {
        format!("file:///{raw}")
    }
}

fn is_hidden_entry_name(name: &str) -> bool {
    name.starts_with('.')
}

fn is_playable_media_path(path: &Path) -> bool {
    const PLAYABLE_EXTS: &[&str] = &[
        "aac", "ac3", "aiff", "alac", "ape", "asf", "avi", "dts", "flac", "flv", "m2ts", "m4a",
        "m4v", "mka", "mkv", "mov", "mp2", "mp3", "mp4", "mpeg", "mpg", "mts", "ogg", "ogm",
        "ogv", "opus", "rm", "rmvb", "ts", "vob", "wav", "webm", "wma", "wmv",
    ];
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let lower = ext.to_ascii_lowercase();
    PLAYABLE_EXTS.contains(&lower.as_str())
}

fn path_title_from_mrl(mrl: &str) -> String {
    if let Some(path) = file_mrl_to_path(mrl) {
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if !name.is_empty() {
                return name.to_string();
            }
        }
    }
    mrl.to_string()
}

fn percent_decode_utf8(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = hex_val(bytes[i + 1]);
            let lo = hex_val(bytes[i + 2]);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempTestDir {
        path: PathBuf,
    }

    impl TempTestDir {
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "mediastrike_vlc_local_media_source_{}_{}",
                std::process::id(),
                tag
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create temp test dir");
            Self { path }
        }
    }

    impl Drop for TempTestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn header_hierarchy_and_nonnull_constants() {
        assert_eq!(
            VlcLocalMediaSource::objc_hierarchy(),
            ("VLCLocalMediaSource", "VLCMediaSource")
        );
        assert!(NONNULL_ASSUMED);

        let src = VlcLocalMediaSource::my_folders(true);
        assert_eq!(src.category(), ServicesDiscoveryCategory::LocalDirs);
        assert_eq!(src.category_description(), "My Folders");
        assert_eq!(src.media_source_description(), "My Folders");
    }

    #[test]
    fn folder_mrl_validation_and_file_url_parsing() {
        assert!(VlcLocalMediaSource::with_folder_mrl("   ", true).is_err());

        let src = VlcLocalMediaSource::with_folder_mrl("file:///Users/vlc/My%20Music", true)
            .expect("valid folder MRL");
        assert_eq!(src.media_source_description(), "My Music");
        assert!(src.can_observe_node(src.root_node()));
        assert_eq!(
            src.root_node().file_path(),
            Some(PathBuf::from("/Users/vlc/My Music"))
        );
        assert_eq!(
            file_mrl_to_path("file:///C:/Media/Clips"),
            Some(PathBuf::from("C:/Media/Clips"))
        );

        let remote_node = LocalInputNode::new("smb://nas.local/media", "NAS", true);
        assert!(!src.can_observe_node(&remote_node));
        assert_eq!(src.child_count_for_input_node(&remote_node), Ok(None));
    }

    #[test]
    fn child_count_filters_hidden_and_non_media_entries() {
        let dir = TempTestDir::new("counts");
        fs::create_dir(dir.path.join("Subfolder")).expect("create subdir");
        fs::write(dir.path.join("track.mp3"), b"mp3").expect("write mp3");
        fs::write(dir.path.join(".hidden.mp3"), b"hidden").expect("write hidden");
        fs::write(dir.path.join("notes.txt"), b"txt").expect("write txt");

        let mrl = path_to_file_mrl(&dir.path);
        let node = LocalInputNode::new(mrl, "TestDir", true);
        let src = VlcLocalMediaSource::default();

        // Only Subfolder + track.mp3 should be counted; .hidden.mp3 and notes.txt are excluded.
        assert_eq!(src.child_count_for_input_node(&node), Ok(Some(2)));

        let missing = LocalInputNode::new(
            path_to_file_mrl(&dir.path.join("does_not_exist")),
            "Missing",
            true,
        );
        assert!(matches!(
            src.child_count_for_input_node(&missing),
            Err(VlcError::NotFound(_))
        ));
    }

    #[test]
    fn preparse_and_clear_child_nodes_behavior() {
        let mut node = LocalInputNode::new("file:///tmp/video.mkv", "video.mkv", false);
        node.add_child(LocalInputNode::new("file:///tmp/sub.srt", "sub.srt", false));
        assert_eq!(node.children.len(), 1);

        let without_preparser = VlcLocalMediaSource::for_local_devices(false);
        assert_eq!(
            without_preparser.preparse_input_node_within_tree(&node),
            Err(VlcError::NoObj)
        );
        without_preparser.clear_child_nodes_for_node(&mut node);
        assert!(node.children.is_empty());

        let with_preparser = VlcLocalMediaSource::for_local_devices(true);
        assert_eq!(with_preparser.preparse_input_node_within_tree(&node), Ok(()));
    }
}
