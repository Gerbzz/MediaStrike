//! Pure-Rust port of `videolan/vlc` header `modules/gui/macosx/extensions/NSView+VLCAdditions.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/extensions/NSView+VLCAdditions.h`
//! - Copyright (C) 2013-2019 VLC authors and VideoLAN
//! - Authors: David Fuhrmann, Felix Paul Kühne
//! - License: GPL-2.0-or-later

use crate::prelude::*;

/// Layout edge anchor corresponding to AppKit `NSLayoutAnchor` edges used by `NSView (VLCAdditions)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcLayoutAnchorEdge {
    Leading,
    Trailing,
    Top,
    Bottom,
}

/// Pure-Rust representation of an `NSLayoutConstraint` pinning one view edge to another.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLayoutConstraint {
    pub first_view_id: u64,
    pub first_anchor: VlcLayoutAnchorEdge,
    pub second_view_id: u64,
    pub second_anchor: VlcLayoutAnchorEdge,
    pub constant: f64,
    pub multiplier: f64,
    pub active: bool,
}

impl VlcLayoutConstraint {
    /// Creates an equality constraint between matching edges on two views.
    pub const fn equal_edge(
        first_view_id: u64,
        second_view_id: u64,
        edge: VlcLayoutAnchorEdge,
        active: bool,
    ) -> Self {
        Self {
            first_view_id,
            first_anchor: edge,
            second_view_id,
            second_anchor: edge,
            constant: 0.0,
            multiplier: 1.0,
            active,
        }
    }

    /// Marks this constraint as active.
    pub fn activate(&mut self) {
        self.active = true;
    }

    /// Marks this constraint as inactive.
    pub fn deactivate(&mut self) {
        self.active = false;
    }
}

/// Effective macOS appearance mode mapped for `shouldShowDarkAppearance`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcAppearanceMode {
    #[default]
    Light,
    Dark,
}

impl VlcAppearanceMode {
    /// Returns `true` when the dark appearance is active.
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }
}

/// Semantic control text color toggled by `enableSubviews:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcControlTextColor {
    #[default]
    ControlText,
    DisabledControlText,
}

/// Backing layer clipping state configured by `vlc_clipToRoundedCornersWithRadius:`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct VlcViewLayerState {
    pub wants_layer: bool,
    pub corner_radius: f64,
    pub masks_to_bounds: bool,
}

/// Descriptor capturing the Nib instantiation parameters of `fromNibNamed:withClass:withOwner:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcNibDescriptor {
    pub nib_name: String,
    pub view_class: String,
    pub owner: Option<String>,
}

/// Pure-Rust interface mirroring the Objective-C category `NSView (VLCAdditions)`.
pub trait NsViewVlcAdditions {
    /// Instantiates a view from the named nib, verifying class match (`+fromNibNamed:withClass:withOwner:`).
    fn from_nib_named(
        nib_name: &str,
        view_class: &str,
        owner: Option<&str>,
    ) -> VlcResult<Self>
    where
        Self: Sized;

    /// Instantiates a view using its class name as the nib name (`+fromNibWithOwner:`).
    fn from_nib_with_owner(owner: Option<&str>) -> VlcResult<Self>
    where
        Self: Sized;

    /// Returns whether the view should render using dark appearance (`shouldShowDarkAppearance`).
    fn should_show_dark_appearance(&self) -> bool;

    /// Recursively enables or disables subviews and updates control text colors (`-enableSubviews:`).
    fn enable_subviews(&mut self, enabled: bool);

    /// Enables a backing layer and clips the view to rounded corners (`-vlc_clipToRoundedCornersWithRadius:`).
    fn vlc_clip_to_rounded_corners_with_radius(&mut self, radius: f64) -> VlcResult<()>;

    /// Builds leading, trailing, top, and bottom fill constraints against `view_id` (`-constraintsToFillView:activate:`).
    fn constraints_to_fill_view(
        &mut self,
        view_id: u64,
        activate: bool,
    ) -> Vec<VlcLayoutConstraint>;

    /// Builds and activates fill constraints against this view's superview (`-applyConstraintsToFillSuperview`).
    fn apply_constraints_to_fill_superview(&mut self) -> VlcResult<Vec<VlcLayoutConstraint>>;
}

/// Pure-Rust view node implementing [`NsViewVlcAdditions`].
#[derive(Debug, Clone, PartialEq)]
pub struct VlcViewNode {
    pub id: u64,
    pub class_name: String,
    pub nib_source: Option<VlcNibDescriptor>,
    pub appearance: VlcAppearanceMode,
    pub is_control: bool,
    pub enabled: bool,
    pub has_text_color: bool,
    pub text_color: VlcControlTextColor,
    pub layer: VlcViewLayerState,
    pub superview_id: Option<u64>,
    pub subviews: Vec<VlcViewNode>,
    pub active_constraints: Vec<VlcLayoutConstraint>,
}

impl VlcViewNode {
    /// Default Objective-C class name mirrored by [`VlcViewNode`].
    pub const DEFAULT_CLASS_NAME: &'static str = "NSView";

    /// Creates a new view node with the specified identifier and class name.
    pub fn new(id: u64, class_name: impl Into<String>) -> Self {
        Self {
            id,
            class_name: class_name.into(),
            nib_source: None,
            appearance: VlcAppearanceMode::Light,
            is_control: false,
            enabled: true,
            has_text_color: false,
            text_color: VlcControlTextColor::ControlText,
            layer: VlcViewLayerState::default(),
            superview_id: None,
            subviews: Vec::new(),
            active_constraints: Vec::new(),
        }
    }

    /// Attaches a child subview and records this node as its superview.
    pub fn add_subview(&mut self, mut child: VlcViewNode) {
        child.superview_id = Some(self.id);
        self.subviews.push(child);
    }

    /// Generates the four edge constraints pinning `first_view_id` to `second_view_id`.
    pub fn fill_edge_constraints(
        first_view_id: u64,
        second_view_id: u64,
        activate: bool,
    ) -> Vec<VlcLayoutConstraint> {
        const EDGES: [VlcLayoutAnchorEdge; 4] = [
            VlcLayoutAnchorEdge::Leading,
            VlcLayoutAnchorEdge::Trailing,
            VlcLayoutAnchorEdge::Top,
            VlcLayoutAnchorEdge::Bottom,
        ];
        EDGES
            .into_iter()
            .map(|edge| {
                VlcLayoutConstraint::equal_edge(first_view_id, second_view_id, edge, activate)
            })
            .collect()
    }
}

impl NsViewVlcAdditions for VlcViewNode {
    fn from_nib_named(
        nib_name: &str,
        view_class: &str,
        owner: Option<&str>,
    ) -> VlcResult<Self> {
        if nib_name.trim().is_empty() {
            return Err(VlcError::InvalidArg("nib_name must not be empty".to_owned()));
        }
        if view_class.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "view_class must not be empty".to_owned(),
            ));
        }

        let mut node = Self::new(1, view_class);
        node.nib_source = Some(VlcNibDescriptor {
            nib_name: nib_name.to_owned(),
            view_class: view_class.to_owned(),
            owner: owner.map(str::to_owned),
        });
        Ok(node)
    }

    fn from_nib_with_owner(owner: Option<&str>) -> VlcResult<Self> {
        Self::from_nib_named(Self::DEFAULT_CLASS_NAME, Self::DEFAULT_CLASS_NAME, owner)
    }

    fn should_show_dark_appearance(&self) -> bool {
        self.appearance.is_dark()
    }

    fn enable_subviews(&mut self, enabled: bool) {
        for view in &mut self.subviews {
            view.enable_subviews(enabled);
            if view.is_control {
                view.enabled = enabled;
            }
            if view.has_text_color {
                view.text_color = if enabled {
                    VlcControlTextColor::ControlText
                } else {
                    VlcControlTextColor::DisabledControlText
                };
            }
        }
    }

    fn vlc_clip_to_rounded_corners_with_radius(&mut self, radius: f64) -> VlcResult<()> {
        if !radius.is_finite() || radius < 0.0 {
            return Err(VlcError::InvalidArg(
                "corner radius must be finite and non-negative".to_owned(),
            ));
        }
        self.layer.wants_layer = true;
        self.layer.corner_radius = radius;
        self.layer.masks_to_bounds = true;
        Ok(())
    }

    fn constraints_to_fill_view(
        &mut self,
        view_id: u64,
        activate: bool,
    ) -> Vec<VlcLayoutConstraint> {
        let constraints = Self::fill_edge_constraints(self.id, view_id, activate);
        if activate {
            self.active_constraints.extend(constraints.iter().cloned());
        }
        constraints
    }

    fn apply_constraints_to_fill_superview(&mut self) -> VlcResult<Vec<VlcLayoutConstraint>> {
        let superview_id = self.superview_id.ok_or(VlcError::NoObj)?;
        let constraints = Self::fill_edge_constraints(superview_id, self.id, true);
        self.active_constraints.extend(constraints.iter().cloned());
        Ok(constraints)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nib_instantiation_validates_inputs_and_sets_descriptor() {
        let view = VlcViewNode::from_nib_named("VLCControlBar", "VLCControlBarView", Some("App"))
            .expect("valid nib instantiation");
        assert_eq!(view.class_name, "VLCControlBarView");
        assert_eq!(
            view.nib_source,
            Some(VlcNibDescriptor {
                nib_name: "VLCControlBar".to_owned(),
                view_class: "VLCControlBarView".to_owned(),
                owner: Some("App".to_owned()),
            })
        );

        let default_view = VlcViewNode::from_nib_with_owner(None).expect("default nib");
        assert_eq!(default_view.class_name, VlcViewNode::DEFAULT_CLASS_NAME);
        assert!(matches!(
            VlcViewNode::from_nib_named("", "NSView", None),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn enable_subviews_recurses_and_updates_controls_and_text() {
        let mut root = VlcViewNode::new(1, "Container");
        let mut nested_group = VlcViewNode::new(2, "Group");

        let mut control = VlcViewNode::new(3, "NSButton");
        control.is_control = true;

        let mut label = VlcViewNode::new(4, "NSTextField");
        label.has_text_color = true;

        nested_group.add_subview(control);
        nested_group.add_subview(label);
        root.add_subview(nested_group);

        root.enable_subviews(false);
        assert!(!root.subviews[0].subviews[0].enabled);
        assert_eq!(
            root.subviews[0].subviews[1].text_color,
            VlcControlTextColor::DisabledControlText
        );

        root.enable_subviews(true);
        assert!(root.subviews[0].subviews[0].enabled);
        assert_eq!(
            root.subviews[0].subviews[1].text_color,
            VlcControlTextColor::ControlText
        );
    }

    #[test]
    fn rounded_corners_and_dark_appearance_state() {
        let mut view = VlcViewNode::new(10, "NSView");
        assert!(!view.should_show_dark_appearance());

        view.appearance = VlcAppearanceMode::Dark;
        assert!(view.should_show_dark_appearance());

        view.vlc_clip_to_rounded_corners_with_radius(8.5)
            .expect("valid radius");
        assert!(view.layer.wants_layer);
        assert!(view.layer.masks_to_bounds);
        assert_eq!(view.layer.corner_radius, 8.5);

        assert!(matches!(
            view.vlc_clip_to_rounded_corners_with_radius(-1.0),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn fill_constraints_and_superview_guard() {
        let mut orphan = VlcViewNode::new(20, "NSView");
        assert_eq!(orphan.apply_constraints_to_fill_superview(), Err(VlcError::NoObj));

        let inactive = orphan.constraints_to_fill_view(99, false);
        assert_eq!(inactive.len(), 4);
        assert!(inactive.iter().all(|c| !c.active));
        assert!(orphan.active_constraints.is_empty());

        orphan.superview_id = Some(5);
        let active = orphan
            .apply_constraints_to_fill_superview()
            .expect("superview present");
        assert_eq!(active.len(), 4);
        assert!(active.iter().all(|c| c.active && c.first_view_id == 5 && c.second_view_id == 20));
        assert_eq!(orphan.active_constraints.len(), 4);
    }
}
