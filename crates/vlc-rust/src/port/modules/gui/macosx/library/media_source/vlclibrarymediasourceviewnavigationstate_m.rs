//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/library/media-source/VLCLibraryMediaSourceViewNavigationState.m`
//! (with its corresponding interface declarations from `VLCLibraryMediaSourceViewNavigationState.h`).
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <claudio.cambra@gmail.com>
//! - Licensed under the GNU General Public License as published by the Free Software Foundation;
//!   either version 2 of the License, or (at your option) any later version (GPL-2.0-or-later).

use crate::prelude::*;

/// Self-contained representation of a VLC media-source tree node (`VLCInputNode`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputNode {
    pub id: String,
    pub name: String,
    pub uri: String,
    pub meta: VlcMeta,
}

impl VlcInputNode {
    /// Creates a new input node with the given identifier, display name, and URI.
    pub fn new(id: impl Into<String>, name: impl Into<String>, uri: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            uri: uri.into(),
            meta: VlcMeta::new(),
        }
    }

    /// Attaches a metadata entry to this input node.
    pub fn with_meta(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.meta.set(key, value);
        self
    }

    /// Validates that the node has a non-empty identifier or URI.
    pub fn validate(&self) -> VlcResult<()> {
        if self.id.is_empty() && self.uri.is_empty() {
            return Err(VlcError::InvalidArg(
                "input node must have a non-empty id or uri".to_string(),
            ));
        }
        Ok(())
    }
}

/// Self-contained representation of a breadcrumb path-control item (`VLCInputNodePathControlItem`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcInputNodePathControlItem {
    pub input_node: VlcInputNode,
    pub image_name: Option<String>,
}

impl VlcInputNodePathControlItem {
    /// Creates a new path-control breadcrumb item bound to `input_node`.
    pub fn new(input_node: VlcInputNode) -> Self {
        Self {
            input_node,
            image_name: None,
        }
    }

    /// Creates a path-control breadcrumb item with an associated icon/image name.
    pub fn with_image(input_node: VlcInputNode, image_name: impl Into<String>) -> Self {
        Self {
            input_node,
            image_name: Some(image_name.into()),
        }
    }

    /// Returns the display title for this breadcrumb item.
    pub fn title(&self) -> &str {
        if self.input_node.name.is_empty() {
            &self.input_node.uri
        } else {
            &self.input_node.name
        }
    }
}

/// Self-contained representation of `VLCMediaSourceDataSource` containing the active
/// media source descriptor and the currently targeted `node_to_display`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMediaSourceDataSource {
    pub source_name: String,
    pub node_to_display: VlcInputNode,
    pub has_displayed_items: bool,
}

impl VlcMediaSourceDataSource {
    /// Creates a media source data source with a source name and initial `node_to_display`.
    pub fn new(source_name: impl Into<String>, node_to_display: VlcInputNode) -> Self {
        Self {
            source_name: source_name.into(),
            node_to_display,
            has_displayed_items: false,
        }
    }

    /// Returns the node currently configured to be displayed by this data source.
    pub fn node_to_display(&self) -> &VlcInputNode {
        &self.node_to_display
    }

    /// Updates `node_to_display` on this data source.
    pub fn set_node_to_display(&mut self, node: VlcInputNode) {
        self.node_to_display = node;
    }
}

/// Captures a navigation state snapshot in the macOS library media-source view
/// (`VLCLibraryMediaSourceViewNavigationState`).
///
/// Mirrors the Objective-C properties:
/// - `currentMediaSource` (readonly after initialization)
/// - `currentNodeDisplayed` (readwrite, initialized from `mediaSourceDataSource.nodeToDisplay`)
/// - `pathControlItems` (readwrite, optional breadcrumb snapshot for exact back/forward rebuilds)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryMediaSourceViewNavigationState {
    current_media_source: VlcMediaSourceDataSource,
    current_node_displayed: VlcInputNode,
    path_control_items: Option<Vec<VlcInputNodePathControlItem>>,
}

impl VlcLibraryMediaSourceViewNavigationState {
    /// Port of `-[VLCLibraryMediaSourceViewNavigationState initFromMediaSourceDataSource:]`.
    ///
    /// Captures `media_source_data_source` as `current_media_source`, initializes
    /// `current_node_displayed` from `media_source_data_source.node_to_display`,
    /// and leaves `path_control_items` unset (`None`) until populated by the path control.
    pub fn from_media_source_data_source(
        media_source_data_source: VlcMediaSourceDataSource,
    ) -> Self {
        let current_node_displayed = media_source_data_source.node_to_display.clone();
        Self {
            current_media_source: media_source_data_source,
            current_node_displayed,
            path_control_items: None,
        }
    }

    /// Fallible constructor that validates the underlying node before capturing navigation state.
    pub fn try_from_media_source_data_source(
        media_source_data_source: VlcMediaSourceDataSource,
    ) -> VlcResult<Self> {
        media_source_data_source.node_to_display.validate()?;
        Ok(Self::from_media_source_data_source(media_source_data_source))
    }

    /// Readonly accessor matching `@property (readonly) VLCMediaSourceDataSource *currentMediaSource`.
    pub fn current_media_source(&self) -> &VlcMediaSourceDataSource {
        &self.current_media_source
    }

    /// Accessor matching `@property (readwrite) VLCInputNode *currentNodeDisplayed`.
    pub fn current_node_displayed(&self) -> &VlcInputNode {
        &self.current_node_displayed
    }

    /// Mutator matching `@property (readwrite) VLCInputNode *currentNodeDisplayed`.
    pub fn set_current_node_displayed(&mut self, node: VlcInputNode) {
        self.current_node_displayed = node;
    }

    /// Accessor matching `@property (readwrite, nullable) NSArray<VLCInputNodePathControlItem *> *pathControlItems`.
    pub fn path_control_items(&self) -> Option<&[VlcInputNodePathControlItem]> {
        self.path_control_items.as_deref()
    }

    /// Mutator matching `@property (readwrite, nullable) NSArray<VLCInputNodePathControlItem *> *pathControlItems`.
    pub fn set_path_control_items(&mut self, items: Option<Vec<VlcInputNodePathControlItem>>) {
        self.path_control_items = items;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_from_media_source_data_source_copies_node_to_display() {
        let root_node = VlcInputNode::new("root-1", "Local Network", "smb://")
            .with_meta("protocol", "smb");
        let mut data_source = VlcMediaSourceDataSource::new("LAN Discovery", root_node.clone());
        data_source.has_displayed_items = true;

        let state = VlcLibraryMediaSourceViewNavigationState::from_media_source_data_source(
            data_source.clone(),
        );

        assert_eq!(state.current_media_source(), &data_source);
        assert_eq!(state.current_node_displayed(), &root_node);
        assert!(state.path_control_items().is_none());
    }

    #[test]
    fn mutating_current_node_and_path_control_items_preserves_media_source() {
        let root_node = VlcInputNode::new("node-0", "Media Servers", "upnp://");
        let data_source = VlcMediaSourceDataSource::new("UPnP", root_node.clone());
        let mut state =
            VlcLibraryMediaSourceViewNavigationState::from_media_source_data_source(data_source);

        let child_node = VlcInputNode::new("node-1", "NAS Movies", "upnp://nas/movies");
        state.set_current_node_displayed(child_node.clone());

        let breadcrumbs = vec![
            VlcInputNodePathControlItem::with_image(root_node, "NSNetwork"),
            VlcInputNodePathControlItem::new(child_node.clone()),
        ];
        state.set_path_control_items(Some(breadcrumbs));

        assert_eq!(state.current_media_source().source_name, "UPnP");
        assert_eq!(state.current_node_displayed(), &child_node);
        let items = state.path_control_items().expect("breadcrumbs should be set");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title(), "Media Servers");
        assert_eq!(items[1].title(), "NAS Movies");

        state.set_path_control_items(None);
        assert!(state.path_control_items().is_none());
    }

    #[test]
    fn try_from_rejects_empty_node_and_accepts_valid_node() {
        let empty_ds = VlcMediaSourceDataSource::new("Empty", VlcInputNode::default());
        let err = VlcLibraryMediaSourceViewNavigationState::try_from_media_source_data_source(
            empty_ds,
        )
        .expect_err("empty node should return InvalidArg");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let valid_ds = VlcMediaSourceDataSource::new(
            "Files",
            VlcInputNode::new("", "", "file:///Users/demo/Music"),
        );
        let state = VlcLibraryMediaSourceViewNavigationState::try_from_media_source_data_source(
            valid_ds,
        )
        .expect("node with URI should be accepted");
        let item = VlcInputNodePathControlItem::new(state.current_node_displayed().clone());
        assert_eq!(item.title(), "file:///Users/demo/Music");
    }
}
