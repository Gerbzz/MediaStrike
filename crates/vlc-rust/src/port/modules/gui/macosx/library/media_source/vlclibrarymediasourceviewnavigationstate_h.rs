//! Pure-Rust port of `modules/gui/macosx/library/media-source/VLCLibraryMediaSourceViewNavigationState.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/media-source/VLCLibraryMediaSourceViewNavigationState.h`
//! - Copyright (C) 2022 VLC authors and VideoLAN
//! - Authors: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (compatible with upstream VLC GPL-2.0-or-later / LGPL-2.1-or-later provenance)

use crate::prelude::*;

/// Self-contained pure-Rust representation of upstream forward-declared `VLCInputNode`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputNode {
    pub name: String,
    pub mrl: String,
    pub is_leaf: bool,
    pub meta: VlcMeta,
}

impl VlcInputNode {
    /// Creates a new input node with a display name and MRL.
    pub fn new(name: impl Into<String>, mrl: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            mrl: mrl.into(),
            is_leaf: false,
            meta: VlcMeta::new(),
        }
    }

    /// Marks whether this input node is a leaf item rather than a browsable directory.
    pub fn with_leaf(mut self, is_leaf: bool) -> Self {
        self.is_leaf = is_leaf;
        self
    }

    /// Returns the node's display name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the node's media resource locator (MRL).
    pub fn mrl(&self) -> &str {
        &self.mrl
    }
}

/// Self-contained pure-Rust representation of upstream forward-declared `VLCInputNodePathControlItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcInputNodePathControlItem {
    pub title: String,
    pub node: VlcInputNode,
    pub image_name: Option<String>,
}

impl VlcInputNodePathControlItem {
    /// Creates a path control breadcrumb item from an input node, using the node's name as title.
    pub fn new(node: VlcInputNode) -> Self {
        let title = node.name.clone();
        Self {
            title,
            node,
            image_name: None,
        }
    }

    /// Creates a path control breadcrumb item with an explicit title override.
    pub fn from_node_with_title(node: VlcInputNode, title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            node,
            image_name: None,
        }
    }

    /// Attaches an icon/image identifier to this breadcrumb item.
    pub fn with_image_name(mut self, image_name: impl Into<String>) -> Self {
        self.image_name = Some(image_name.into());
        self
    }
}

/// Self-contained pure-Rust representation of upstream forward-declared `VLCMediaSourceDataSource`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcMediaSourceDataSource {
    pub source_name: String,
    pub node_to_display: VlcInputNode,
    pub has_displayed_items: bool,
}

impl VlcMediaSourceDataSource {
    /// Creates a media source data source anchored at `node_to_display`.
    pub fn new(source_name: impl Into<String>, node_to_display: VlcInputNode) -> Self {
        Self {
            source_name: source_name.into(),
            node_to_display,
            has_displayed_items: false,
        }
    }

    /// Returns the currently targeted `nodeToDisplay`.
    pub fn node_to_display(&self) -> &VlcInputNode {
        &self.node_to_display
    }

    /// Updates `nodeToDisplay`.
    pub fn set_node_to_display(&mut self, node: VlcInputNode) {
        self.node_to_display = node;
    }
}

/// Pure-Rust port of `@interface VLCLibraryMediaSourceViewNavigationState : NSObject`.
///
/// Captures a snapshot of a media source navigation state—specifically the owning
/// `VLCMediaSourceDataSource` (readonly), the currently displayed `VLCInputNode`
/// (readwrite), and an optional breadcrumb snapshot (`pathControlItems`, readwrite/nullable)
/// so the path control can be rebuilt accurately when navigating back or forward.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcLibraryMediaSourceViewNavigationState {
    /// `@property (readonly) VLCMediaSourceDataSource *currentMediaSource;`
    current_media_source: VlcMediaSourceDataSource,
    /// `@property (readwrite) VLCInputNode *currentNodeDisplayed;`
    pub current_node_displayed: VlcInputNode,
    /// Snapshot of the full breadcrumb shown while this state was current, so the
    /// path control can be rebuilt exactly when navigating back or forward to it.
    ///
    /// `@property (readwrite, nullable) NSArray<VLCInputNodePathControlItem *> *pathControlItems;`
    pub path_control_items: Option<Vec<VlcInputNodePathControlItem>>,
}

impl VlcLibraryMediaSourceViewNavigationState {
    /// Ports `- (instancetype)initFromMediaSourceDataSource:(VLCMediaSourceDataSource *)mediaSourceDataSource;`.
    ///
    /// Initializes `currentMediaSource` to the provided data source, sets
    /// `currentNodeDisplayed` from `mediaSourceDataSource.nodeToDisplay`, and leaves
    /// `pathControlItems` as `None` (`nil`).
    pub fn init_from_media_source_data_source(
        media_source_data_source: VlcMediaSourceDataSource,
    ) -> Self {
        let current_node_displayed = media_source_data_source.node_to_display().clone();
        Self {
            current_media_source: media_source_data_source,
            current_node_displayed,
            path_control_items: None,
        }
    }

    /// Idiomatic Rust alias for [`Self::init_from_media_source_data_source`].
    pub fn from_media_source_data_source(
        media_source_data_source: VlcMediaSourceDataSource,
    ) -> Self {
        Self::init_from_media_source_data_source(media_source_data_source)
    }

    /// Readonly accessor for `@property (readonly) VLCMediaSourceDataSource *currentMediaSource;`.
    pub fn current_media_source(&self) -> &VlcMediaSourceDataSource {
        &self.current_media_source
    }

    /// Accessor for `@property (readwrite) VLCInputNode *currentNodeDisplayed;`.
    pub fn current_node_displayed(&self) -> &VlcInputNode {
        &self.current_node_displayed
    }

    /// Mutator for `@property (readwrite) VLCInputNode *currentNodeDisplayed;`.
    pub fn set_current_node_displayed(&mut self, node: VlcInputNode) {
        self.current_node_displayed = node;
    }

    /// Accessor for `@property (readwrite, nullable) NSArray<VLCInputNodePathControlItem *> *pathControlItems;`.
    pub fn path_control_items(&self) -> Option<&[VlcInputNodePathControlItem]> {
        self.path_control_items.as_deref()
    }

    /// Mutator for `@property (readwrite, nullable) NSArray<VLCInputNodePathControlItem *> *pathControlItems;`.
    pub fn set_path_control_items(&mut self, items: Option<Vec<VlcInputNodePathControlItem>>) {
        self.path_control_items = items;
    }

    /// Captures a cloned snapshot of breadcrumb items so back/forward navigation
    /// restores the exact path control state.
    pub fn snapshot_breadcrumb(&mut self, items: &[VlcInputNodePathControlItem]) {
        self.path_control_items = Some(items.to_vec());
    }

    /// Clears the stored breadcrumb snapshot (`pathControlItems = nil`).
    pub fn clear_path_control_items(&mut self) {
        self.path_control_items = None;
    }

    /// Returns the breadcrumb titles if a snapshot is present.
    pub fn breadcrumb_titles(&self) -> Option<Vec<&str>> {
        self.path_control_items
            .as_ref()
            .map(|items| items.iter().map(|item| item.title.as_str()).collect())
    }

    /// Validates that the navigation state references a named media source and displayed node.
    pub fn validate(&self) -> VlcResult<()> {
        if self.current_media_source.source_name.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "currentMediaSource source_name must not be empty".to_string(),
            ));
        }
        if self.current_node_displayed.name.trim().is_empty()
            && self.current_node_displayed.mrl.trim().is_empty()
        {
            return Err(VlcError::InvalidArg(
                "currentNodeDisplayed must have a name or MRL".to_string(),
            ));
        }
        Ok(())
    }
}

/// Upstream Objective-C symbol aliases for source-level parity.
pub type VLCLibraryMediaSourceViewNavigationState = VlcLibraryMediaSourceViewNavigationState;
pub type VLCMediaSourceDataSource = VlcMediaSourceDataSource;
pub type VLCInputNode = VlcInputNode;
pub type VLCInputNodePathControlItem = VlcInputNodePathControlItem;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_from_media_source_data_source_sets_initial_properties() {
        let root_node = VlcInputNode::new("Local Network", "smb://");
        let data_source = VlcMediaSourceDataSource::new("LAN Discovery", root_node.clone());

        let state = VLCLibraryMediaSourceViewNavigationState::init_from_media_source_data_source(
            data_source.clone(),
        );

        assert_eq!(state.current_media_source(), &data_source);
        assert_eq!(state.current_node_displayed(), &root_node);
        assert!(state.path_control_items().is_none());
        assert!(state.validate().is_ok());
    }

    #[test]
    fn readwrite_node_and_breadcrumb_snapshot_roundtrip() {
        let root_node = VlcInputNode::new("UPnP", "upnp://");
        let data_source = VlcMediaSourceDataSource::new("UPnP Media", root_node.clone());
        let mut state =
            VlcLibraryMediaSourceViewNavigationState::from_media_source_data_source(data_source);

        let music_node = VlcInputNode::new("Music", "upnp://nas/music");
        state.set_current_node_displayed(music_node.clone());
        assert_eq!(state.current_node_displayed(), &music_node);

        let mut live_breadcrumbs = vec![
            VlcInputNodePathControlItem::new(root_node).with_image_name("NSNetwork"),
            VlcInputNodePathControlItem::new(music_node),
        ];
        state.snapshot_breadcrumb(&live_breadcrumbs);

        // Mutating the caller's temporary Vec must not affect the stored snapshot.
        live_breadcrumbs.clear();

        assert_eq!(state.breadcrumb_titles(), Some(vec!["UPnP", "Music"]));
        assert_eq!(
            state
                .path_control_items()
                .and_then(|items| items[0].image_name.as_deref()),
            Some("NSNetwork")
        );

        state.clear_path_control_items();
        assert!(state.path_control_items().is_none());
    }

    #[test]
    fn validate_rejects_empty_source_or_blank_node() {
        let empty_source = VlcMediaSourceDataSource::new("", VlcInputNode::new("Root", "file:///"));
        let bad_source_state =
            VlcLibraryMediaSourceViewNavigationState::from_media_source_data_source(empty_source);
        assert!(matches!(bad_source_state.validate(), Err(VlcError::InvalidArg(_))));

        let valid_source =
            VlcMediaSourceDataSource::new("Files", VlcInputNode::new("Home", "file:///home"));
        let mut bad_node_state =
            VlcLibraryMediaSourceViewNavigationState::from_media_source_data_source(valid_source);
        bad_node_state.set_current_node_displayed(VlcInputNode::default());
        assert!(matches!(bad_node_state.validate(), Err(VlcError::InvalidArg(_))));
    }
}
