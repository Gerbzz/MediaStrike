//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/VLCInputNodePathControlItem.m`
//! (and its companion declaration in `VLCInputNodePathControlItem.h`).
//!
//! Copyright (C) 2023 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! Preserves upstream GPL-2.0-or-later / LGPL-2.1-or-later provenance.
//!
//! Represents an `NSPathControlItem` backed by a `VLCInputNode`, copying the
//! system folder icon and encoding the input item's filesystem path in the
//! image's `accessibilityDescription` so clicked path control copies can be
//! correlated back to their originating node.

#[allow(unused_imports)]
use crate::prelude::*;
use std::fmt;

/// Default localized prefix used for the path control item's image
/// accessibility description (`_NS("Thumbnail for media location")`).
pub const ACCESSIBILITY_DESCRIPTION_PREFIX: &str = "Thumbnail for media location";

/// AppKit system folder image identifier (`NSImageNameFolder`).
pub const NS_IMAGE_NAME_FOLDER: &str = "NSFolder";

/// Warning emitted when `init_with_input_node` receives a `None` input node.
pub const WARN_NIL_INPUT_NODE: &str =
    "WARNING: Received nil input node, cannot create VLCInputNodePathControlItem";

/// Warning emitted when `init_with_input_node` receives an input node whose `input_item` is `None`.
pub const WARN_NIL_INPUT_ITEM: &str =
    "WARNING: Received nil input node's input item, cannot create VLCInputNodePathControlItem";

/// Lightweight pure-Rust representation of `VLCInputItem` fields used by
/// `VLCInputNodePathControlItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputItem {
    pub name: String,
    pub path: String,
    pub mrl: String,
}

impl VlcInputItem {
    /// Creates a new `VlcInputItem` with the given display `name` and filesystem `path`.
    pub fn new(name: impl Into<String>, path: impl Into<String>) -> Self {
        let name = name.into();
        let path = path.into();
        Self {
            name,
            path,
            mrl: String::new(),
        }
    }

    /// Creates a new `VlcInputItem` with `name`, `path`, and `mrl`.
    pub fn with_mrl(
        name: impl Into<String>,
        path: impl Into<String>,
        mrl: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            path: path.into(),
            mrl: mrl.into(),
        }
    }
}

/// Lightweight pure-Rust representation of `VLCInputNode`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputNode {
    pub input_item: Option<VlcInputItem>,
    pub children: Vec<VlcInputNode>,
}

impl VlcInputNode {
    /// Creates a `VlcInputNode` wrapping an optional `VlcInputItem`.
    pub fn new(input_item: Option<VlcInputItem>) -> Self {
        Self {
            input_item,
            children: Vec::new(),
        }
    }

    /// Returns the number of direct child nodes.
    pub fn number_of_children(&self) -> usize {
        self.children.len()
    }
}

/// Pure-Rust representation of an `NSImage` copy attached to a path control item.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PathControlImage {
    pub image_name: String,
    pub accessibility_description: Option<String>,
}

impl PathControlImage {
    /// Equivalent to `[NSImage imageNamed:NSImageNameFolder].copy`.
    pub fn folder_copy() -> Self {
        Self {
            image_name: NS_IMAGE_NAME_FOLDER.to_string(),
            accessibility_description: None,
        }
    }
}

/// Pure-Rust port of `VLCInputNodePathControlItem` (`NSPathControlItem` subclass).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputNodePathControlItem {
    input_node: Option<VlcInputNode>,
    pub title: String,
    pub image: Option<PathControlImage>,
    last_warning: Option<&'static str>,
}

impl VlcInputNodePathControlItem {
    /// Returns the accessibility description prefix string:
    /// `"Thumbnail for media location"`.
    pub const fn accessibility_description_prefix() -> &'static str {
        ACCESSIBILITY_DESCRIPTION_PREFIX
    }

    /// Formats the image accessibility description for a given media location `path`
    /// (`"<prefix>: <path>"`).
    pub fn format_accessibility_description(path: &str) -> String {
        format!("{}: {}", Self::accessibility_description_prefix(), path)
    }

    /// Extracts the encoded input item path from an image accessibility description
    /// produced by `VlcInputNodePathControlItem`, if it matches the expected prefix.
    pub fn parse_path_from_accessibility_description(description: &str) -> Option<&str> {
        let prefix = Self::accessibility_description_prefix();
        description
            .strip_prefix(prefix)
            .and_then(|rest| rest.strip_prefix(": "))
    }

    /// Fallible constructor returning `VlcResult<Self>` when initializing from a `VlcInputNode`.
    ///
    /// Mirrors `initWithInputNode:` validation while surfacing invalid/missing input items
    /// as `VlcError::InvalidArg`.
    pub fn try_new(input_node: VlcInputNode) -> VlcResult<Self> {
        if input_node.input_item.is_none() {
            return Err(VlcError::InvalidArg(WARN_NIL_INPUT_ITEM.to_string()));
        }
        Ok(Self::init_with_input_node(Some(input_node)))
    }

    /// Mirrors Objective-C `-(instancetype)initWithInputNode:(VLCInputNode *)inputNode`.
    ///
    /// When `input_node` and its `input_item` are present, populates `input_node`,
    /// sets `title` to `input_item.name`, creates a copied folder `image`, and sets
    /// `image.accessibility_description` to `"Thumbnail for media location: <path>"`.
    /// When `input_node` is `None` or lacks an `input_item`, returns an empty item
    /// with the corresponding diagnostic warning recorded.
    pub fn init_with_input_node(input_node: Option<VlcInputNode>) -> Self {
        match input_node {
            Some(node) => match node.input_item.as_ref() {
                Some(input_item) => {
                    let title = input_item.name.clone();
                    let mut image = PathControlImage::folder_copy();
                    image.accessibility_description =
                        Some(Self::format_accessibility_description(&input_item.path));

                    Self {
                        input_node: Some(node),
                        title,
                        image: Some(image),
                        last_warning: None,
                    }
                }
                None => Self {
                    input_node: None,
                    title: String::new(),
                    image: None,
                    last_warning: Some(WARN_NIL_INPUT_ITEM),
                },
            },
            None => Self {
                input_node: None,
                title: String::new(),
                image: None,
                last_warning: Some(WARN_NIL_INPUT_NODE),
            },
        }
    }

    /// Returns the underlying `VlcInputNode`, if initialization succeeded.
    pub fn input_node(&self) -> Option<&VlcInputNode> {
        self.input_node.as_ref()
    }

    /// Returns the warning message captured during initialization, if any.
    pub fn last_warning(&self) -> Option<&'static str> {
        self.last_warning
    }

    /// Mirrors Objective-C `-(NSString *)description`.
    pub fn description(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for VlcInputNodePathControlItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(input_item) = self
            .input_node
            .as_ref()
            .and_then(|node| node.input_item.as_ref())
        {
            write!(f, "path: {}", input_item.path)
        } else {
            write!(f, "no input node")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initializes_valid_input_node_and_sets_accessibility_identifier() {
        let item = VlcInputItem::new("Movies", "/Users/vlc/Movies");
        let node = VlcInputNode::new(Some(item));

        let control_item = VlcInputNodePathControlItem::try_new(node).expect("valid node");

        assert_eq!(control_item.title, "Movies");
        assert!(control_item.input_node().is_some());
        assert!(control_item.last_warning().is_none());

        let image = control_item.image.as_ref().expect("folder image copy");
        assert_eq!(image.image_name, NS_IMAGE_NAME_FOLDER);
        let desc = image
            .accessibility_description
            .as_deref()
            .expect("accessibility description");
        assert_eq!(desc, "Thumbnail for media location: /Users/vlc/Movies");
        assert_eq!(
            VlcInputNodePathControlItem::parse_path_from_accessibility_description(desc),
            Some("/Users/vlc/Movies")
        );
        assert_eq!(control_item.description(), "path: /Users/vlc/Movies");
    }

    #[test]
    fn handles_nil_input_node_gracefully() {
        let control_item = VlcInputNodePathControlItem::init_with_input_node(None);

        assert!(control_item.input_node().is_none());
        assert!(control_item.title.is_empty());
        assert!(control_item.image.is_none());
        assert_eq!(control_item.last_warning(), Some(WARN_NIL_INPUT_NODE));
        assert_eq!(control_item.description(), "no input node");
    }

    #[test]
    fn handles_node_with_nil_input_item() {
        let node = VlcInputNode::new(None);
        let err = VlcInputNodePathControlItem::try_new(node.clone())
            .expect_err("node without input_item must error in try_new");
        assert_eq!(err, VlcError::InvalidArg(WARN_NIL_INPUT_ITEM.to_string()));

        let control_item = VlcInputNodePathControlItem::init_with_input_node(Some(node));
        assert!(control_item.input_node().is_none());
        assert!(control_item.image.is_none());
        assert_eq!(control_item.last_warning(), Some(WARN_NIL_INPUT_ITEM));
        assert_eq!(control_item.description(), "no input node");
    }

    #[test]
    fn parses_accessibility_description_prefix_strictly() {
        assert_eq!(
            VlcInputNodePathControlItem::accessibility_description_prefix(),
            "Thumbnail for media location"
        );
        assert_eq!(
            VlcInputNodePathControlItem::parse_path_from_accessibility_description(
                "Other prefix: /tmp"
            ),
            None
        );
        assert_eq!(
            VlcInputNodePathControlItem::parse_path_from_accessibility_description(
                "Thumbnail for media location: "
            ),
            Some("")
        );
    }
}
