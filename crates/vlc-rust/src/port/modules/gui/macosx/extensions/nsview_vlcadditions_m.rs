//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/extensions/NSView+VLCAdditions.m`.
//!
//! Upstream provenance:
//! - Source file: `modules/gui/macosx/extensions/NSView+VLCAdditions.m` (and `NSView+VLCAdditions.h`)
//! - Copyright (C) 2013-2019 VLC authors and VideoLAN
//! - Authors: David Fuhrmann, Felix Paul Kühne
//! - License: GPL-2.0-or-later (compatible with upstream VLC LGPL-2.1-or-later / GPL-2.0-or-later)

use std::collections::HashMap;

use crate::prelude::*;

/// Standard macOS `NSAppearanceName` variants recognized by `NSAppearance+VLCAdditions`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AppearanceName {
    #[default]
    Aqua,
    DarkAqua,
    VibrantLight,
    VibrantDark,
    AccessibilityHighContrastAqua,
    AccessibilityHighContrastDarkAqua,
    AccessibilityHighContrastVibrantLight,
    AccessibilityHighContrastVibrantDark,
    Custom(String),
}

impl AppearanceName {
    /// Returns `true` when the effective appearance corresponds to a dark macOS theme.
    pub fn should_show_dark_appearance(&self) -> bool {
        match self {
            Self::DarkAqua
            | Self::VibrantDark
            | Self::AccessibilityHighContrastDarkAqua
            | Self::AccessibilityHighContrastVibrantDark => true,
            Self::Custom(name) => matches!(
                name.as_str(),
                "NSAppearanceNameDarkAqua"
                    | "NSAppearanceNameVibrantDark"
                    | "NSAppearanceNameAccessibilityHighContrastDarkAqua"
                    | "NSAppearanceNameAccessibilityHighContrastVibrantDark"
            ),
            _ => false,
        }
    }
}

/// Semantic AppKit colors used when toggling enabled state on text-capable subviews.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NsColor {
    #[default]
    ControlText,
    DisabledControlText,
    Rgba {
        r: u8,
        g: u8,
        b: u8,
        a: u8,
    },
}

/// CoreAnimation layer properties configured by `vlc_clipToRoundedCornersWithRadius:`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CaLayer {
    pub corner_radius: f64,
    pub masks_to_bounds: bool,
}

/// Layout anchor edge on an `NsView` for Auto Layout constraints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LayoutAnchor {
    Leading,
    Trailing,
    Top,
    Bottom,
}

/// Relation between two layout anchors (`NSLayoutRelation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LayoutRelation {
    #[default]
    Equal,
    LessThanOrEqual,
    GreaterThanOrEqual,
}

/// Pure-Rust representation of an `NSLayoutConstraint` linking two view anchors.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraint {
    pub first_view_id: u64,
    pub first_anchor: LayoutAnchor,
    pub relation: LayoutRelation,
    pub second_view_id: u64,
    pub second_anchor: LayoutAnchor,
    pub multiplier: f64,
    pub constant: f64,
    pub is_active: bool,
}

impl LayoutConstraint {
    /// Creates an equality constraint (`first == second`) matching
    /// `[firstAnchor constraintEqualToAnchor:secondAnchor]`.
    pub fn equal(
        first_view_id: u64,
        first_anchor: LayoutAnchor,
        second_view_id: u64,
        second_anchor: LayoutAnchor,
    ) -> Self {
        Self {
            first_view_id,
            first_anchor,
            relation: LayoutRelation::Equal,
            second_view_id,
            second_anchor,
            multiplier: 1.0,
            constant: 0.0,
            is_active: false,
        }
    }

    /// Marks all provided constraints active, mirroring `[NSLayoutConstraint activateConstraints:]`.
    pub fn activate_constraints(constraints: &mut [LayoutConstraint]) {
        for constraint in constraints {
            constraint.is_active = true;
        }
    }
}

/// Top-level object produced during nib instantiation.
#[derive(Debug, Clone, PartialEq)]
pub enum NibObject {
    View(NsView),
    Other { class_name: String },
}

/// Abstraction for loading and instantiating macOS `.nib` archives.
pub trait NibProvider {
    fn instantiate_nib(&self, nib_name: &str, owner: Option<&str>) -> VlcResult<Vec<NibObject>>;
}

/// In-memory nib archive registry for deterministic nib loading.
#[derive(Debug, Clone, Default)]
pub struct NibRegistry {
    nibs: HashMap<String, Vec<NibObject>>,
}

impl NibRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers top-level objects for a named nib.
    pub fn register(&mut self, nib_name: impl Into<String>, objects: Vec<NibObject>) {
        self.nibs.insert(nib_name.into(), objects);
    }
}

impl NibProvider for NibRegistry {
    fn instantiate_nib(&self, nib_name: &str, _owner: Option<&str>) -> VlcResult<Vec<NibObject>> {
        self.nibs.get(nib_name).cloned().ok_or_else(|| {
            VlcError::NotFound(format!("Failed to load nib file '{nib_name}' to show view"))
        })
    }
}

/// Pure-Rust representation of an AppKit `NSView` with `VLCAdditions`.
#[derive(Debug, Clone, PartialEq)]
pub struct NsView {
    pub id: u64,
    pub class_name: String,
    pub superclasses: Vec<String>,
    pub effective_appearance: AppearanceName,
    pub wants_layer: bool,
    pub layer: Option<CaLayer>,
    /// `Some(bool)` when the view responds to `setEnabled:` (e.g. `NSControl`).
    pub enabled: Option<bool>,
    /// `Some(NsColor)` when the view responds to `setTextColor:` (e.g. `NSTextField`).
    pub text_color: Option<NsColor>,
    pub subviews: Vec<NsView>,
    pub activated_constraints: Vec<LayoutConstraint>,
}

impl NsView {
    /// Creates a plain `NSView` with the given unique identifier.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            class_name: "NSView".to_owned(),
            superclasses: vec!["NSResponder".to_owned(), "NSObject".to_owned()],
            effective_appearance: AppearanceName::Aqua,
            wants_layer: false,
            layer: None,
            enabled: None,
            text_color: None,
            subviews: Vec::new(),
            activated_constraints: Vec::new(),
        }
    }

    /// Creates an `NSControl`-like view that responds to `setEnabled:`.
    pub fn new_control(id: u64, class_name: impl Into<String>, enabled: bool) -> Self {
        let mut view = Self::new(id);
        view.class_name = class_name.into();
        view.superclasses.insert(0, "NSView".to_owned());
        view.superclasses.insert(0, "NSControl".to_owned());
        view.enabled = Some(enabled);
        view
    }

    /// Creates an `NSTextField`-like view that responds to both `setEnabled:` and `setTextColor:`.
    pub fn new_text_field(id: u64, enabled: bool) -> Self {
        let mut view = Self::new_control(id, "NSTextField", enabled);
        view.text_color = Some(if enabled {
            NsColor::ControlText
        } else {
            NsColor::DisabledControlText
        });
        view
    }

    /// Checks Objective-C `isKindOfClass:` semantics against `class_name` and `superclasses`.
    pub fn is_kind_of_class(&self, class_name: &str) -> bool {
        self.class_name == class_name || self.superclasses.iter().any(|c| c == class_name)
    }

    /// Adds a child subview to this view.
    pub fn add_subview(&mut self, subview: NsView) {
        self.subviews.push(subview);
    }

    /// Equivalent to `+[NSView fromNibWithOwner:]`, using `class_name` as both nib name and class.
    pub fn from_nib_with_owner(
        provider: &dyn NibProvider,
        class_name: &str,
        owner: Option<&str>,
    ) -> VlcResult<Option<Self>> {
        Self::from_nib_named(provider, class_name, class_name, owner)
    }

    /// Equivalent to `+[NSView fromNibNamed:withClass:withOwner:]`.
    ///
    /// Instantiates the nib via `provider` and returns the first top-level object whose
    /// class matches `view_class` (`isKindOfClass:`).
    pub fn from_nib_named(
        provider: &dyn NibProvider,
        nib_name: &str,
        view_class: &str,
        owner: Option<&str>,
    ) -> VlcResult<Option<Self>> {
        let top_level_objects = provider.instantiate_nib(nib_name, owner)?;
        for obj in top_level_objects {
            if let NibObject::View(view) = obj {
                if view.is_kind_of_class(view_class) {
                    return Ok(Some(view));
                }
            }
        }
        Ok(None)
    }

    /// Equivalent to `-[NSView shouldShowDarkAppearance]`.
    pub fn should_show_dark_appearance(&self) -> bool {
        self.effective_appearance.should_show_dark_appearance()
    }

    /// Equivalent to `-[NSView vlc_clipToRoundedCornersWithRadius:]`.
    pub fn vlc_clip_to_rounded_corners_with_radius(&mut self, radius: f64) {
        self.wants_layer = true;
        let layer = self.layer.get_or_insert_with(CaLayer::default);
        layer.corner_radius = radius;
        layer.masks_to_bounds = true;
    }

    /// Equivalent to `-[NSView enableSubviews:]`.
    ///
    /// Recursively traverses all subviews, updating `enabled` on control subviews and
    /// `text_color` (`ControlText` vs `DisabledControlText`) on text-capable subviews.
    pub fn enable_subviews(&mut self, enabled: bool) {
        for view in &mut self.subviews {
            view.enable_subviews(enabled);

            if view.enabled.is_some() {
                view.enabled = Some(enabled);
            }

            if view.text_color.is_some() {
                view.text_color = Some(if enabled {
                    NsColor::ControlText
                } else {
                    NsColor::DisabledControlText
                });
            }
        }
    }

    /// Equivalent to `-[NSView applyConstraintsToFillSuperview]`.
    ///
    /// Returns `VlcError::InvalidArg` if `superview` is `None` (mirroring the upstream
    /// superview assertion), or delegates to `superview.constraints_to_fill_view(self, true)`.
    pub fn apply_constraints_to_fill_superview(
        &self,
        superview: Option<&mut NsView>,
    ) -> VlcResult<Vec<LayoutConstraint>> {
        let superview = superview.ok_or_else(|| {
            VlcError::InvalidArg(
                "View must have a valid superview when applying fill constraints!".to_owned(),
            )
        })?;
        Ok(superview.constraints_to_fill_view(self, true))
    }

    /// Convenience helper on a superview to apply fill constraints for one of its direct subviews.
    pub fn apply_constraints_to_fill_superview_for_child(
        &mut self,
        child_id: u64,
    ) -> VlcResult<Vec<LayoutConstraint>> {
        if !self.subviews.iter().any(|child| child.id == child_id) {
            return Err(VlcError::NotFound(format!(
                "Subview {child_id} is not a child of superview {}",
                self.id
            )));
        }
        Ok(self.constraints_to_fill_view_id(child_id, true))
    }

    /// Equivalent to `-[NSView constraintsToFillView:activate:]`.
    pub fn constraints_to_fill_view(
        &mut self,
        view: &NsView,
        activate: bool,
    ) -> Vec<LayoutConstraint> {
        self.constraints_to_fill_view_id(view.id, activate)
    }

    /// Builds leading, trailing, top, and bottom equal-anchor constraints against `view_id`,
    /// activating and recording them on `self` when `activate` is `true`.
    pub fn constraints_to_fill_view_id(
        &mut self,
        view_id: u64,
        activate: bool,
    ) -> Vec<LayoutConstraint> {
        let mut constraints = vec![
            LayoutConstraint::equal(self.id, LayoutAnchor::Leading, view_id, LayoutAnchor::Leading),
            LayoutConstraint::equal(
                self.id,
                LayoutAnchor::Trailing,
                view_id,
                LayoutAnchor::Trailing,
            ),
            LayoutConstraint::equal(self.id, LayoutAnchor::Top, view_id, LayoutAnchor::Top),
            LayoutConstraint::equal(self.id, LayoutAnchor::Bottom, view_id, LayoutAnchor::Bottom),
        ];

        if activate {
            LayoutConstraint::activate_constraints(&mut constraints);
            self.activated_constraints.extend(constraints.iter().cloned());
        }

        constraints
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nib_loading_matches_class_and_handles_missing_nib() {
        let mut registry = NibRegistry::new();
        let mut custom = NsView::new(10);
        custom.class_name = "VLCStatusView".to_owned();
        custom.superclasses.insert(0, "NSView".to_owned());

        registry.register(
            "VLCStatusView",
            vec![
                NibObject::Other {
                    class_name: "NSObject".to_owned(),
                },
                NibObject::View(custom.clone()),
            ],
        );

        let loaded = NsView::from_nib_with_owner(&registry, "VLCStatusView", Some("Owner"))
            .expect("registered nib should instantiate");
        assert_eq!(loaded, Some(custom));

        let unmatched = NsView::from_nib_named(&registry, "VLCStatusView", "NSButton", None)
            .expect("nib instantiation succeeds even when class is absent");
        assert_eq!(unmatched, None);

        let missing = NsView::from_nib_with_owner(&registry, "MissingNib", None);
        assert!(matches!(missing, Err(VlcError::NotFound(_))));
    }

    #[test]
    fn appearance_and_rounded_corners_update_view_state() {
        let mut view = NsView::new(1);
        assert!(!view.should_show_dark_appearance());

        view.effective_appearance = AppearanceName::DarkAqua;
        assert!(view.should_show_dark_appearance());

        view.effective_appearance =
            AppearanceName::Custom("NSAppearanceNameAccessibilityHighContrastVibrantDark".into());
        assert!(view.should_show_dark_appearance());

        view.vlc_clip_to_rounded_corners_with_radius(8.5);
        assert!(view.wants_layer);
        assert_eq!(
            view.layer,
            Some(CaLayer {
                corner_radius: 8.5,
                masks_to_bounds: true,
            })
        );
    }

    #[test]
    fn enable_subviews_updates_controls_and_text_fields_recursively() {
        let mut root = NsView::new(1);
        let mut container = NsView::new(2);
        let button = NsView::new_control(3, "NSButton", true);
        let label = NsView::new_text_field(4, true);

        container.add_subview(button);
        container.add_subview(label);
        root.add_subview(container);

        root.enable_subviews(false);
        assert_eq!(root.enabled, None);
        assert_eq!(root.subviews[0].subviews[0].enabled, Some(false));
        assert_eq!(root.subviews[0].subviews[1].enabled, Some(false));
        assert_eq!(
            root.subviews[0].subviews[1].text_color,
            Some(NsColor::DisabledControlText)
        );

        root.enable_subviews(true);
        assert_eq!(root.subviews[0].subviews[0].enabled, Some(true));
        assert_eq!(root.subviews[0].subviews[1].enabled, Some(true));
        assert_eq!(
            root.subviews[0].subviews[1].text_color,
            Some(NsColor::ControlText)
        );
    }

    #[test]
    fn fill_constraints_require_superview_and_link_all_four_edges() {
        let mut superview = NsView::new(100);
        let child = NsView::new(200);

        let err = child.apply_constraints_to_fill_superview(None);
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));

        let inactive = superview.constraints_to_fill_view(&child, false);
        assert_eq!(inactive.len(), 4);
        assert!(inactive.iter().all(|c| !c.is_active));
        assert!(superview.activated_constraints.is_empty());

        let active = child
            .apply_constraints_to_fill_superview(Some(&mut superview))
            .expect("valid superview should apply constraints");
        assert_eq!(active.len(), 4);
        assert!(active.iter().all(|c| c.is_active));
        assert_eq!(
            active
                .iter()
                .map(|c| c.first_anchor)
                .collect::<Vec<_>>(),
            vec![
                LayoutAnchor::Leading,
                LayoutAnchor::Trailing,
                LayoutAnchor::Top,
                LayoutAnchor::Bottom,
            ]
        );
        assert_eq!(superview.activated_constraints, active);
    }
}
