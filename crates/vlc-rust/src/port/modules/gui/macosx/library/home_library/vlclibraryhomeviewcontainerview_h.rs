//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/library/home-library/VLCLibraryHomeViewContainerView.h`.
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//! Authors: Claudio Cambra <developer@claudiocambra.com>
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.

#[allow(unused_imports)]
use crate::prelude::*;

/// Layout attribute corresponding to `NSLayoutAttribute` for superview pinning
/// and container sizing constraints.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LayoutAttribute {
    #[default]
    NotAnAttribute,
    Left,
    Right,
    Top,
    Bottom,
    Leading,
    Trailing,
    Width,
    Height,
    CenterX,
    CenterY,
}

/// Constraint relation corresponding to `NSLayoutRelation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LayoutRelation {
    LessThanOrEqual,
    #[default]
    Equal,
    GreaterThanOrEqual,
}

/// Default required layout priority (`NSLayoutPriorityRequired = 1000.0`).
pub const LAYOUT_PRIORITY_REQUIRED: f32 = 1000.0;

/// Pure-Rust representation of an `NSLayoutConstraint` stored in
/// `VLCLibraryHomeViewContainerView.constraintsWithSuperview`.
#[derive(Debug, Clone, PartialEq)]
pub struct LayoutConstraint {
    pub first_item: String,
    pub first_attribute: LayoutAttribute,
    pub relation: LayoutRelation,
    pub second_item: Option<String>,
    pub second_attribute: LayoutAttribute,
    pub multiplier: f64,
    pub constant: f64,
    pub priority: f32,
    pub active: bool,
    pub identifier: Option<String>,
}

impl Default for LayoutConstraint {
    fn default() -> Self {
        Self {
            first_item: String::new(),
            first_attribute: LayoutAttribute::NotAnAttribute,
            relation: LayoutRelation::Equal,
            second_item: None,
            second_attribute: LayoutAttribute::NotAnAttribute,
            multiplier: 1.0,
            constant: 0.0,
            priority: LAYOUT_PRIORITY_REQUIRED,
            active: false,
            identifier: None,
        }
    }
}

impl LayoutConstraint {
    /// Creates an equality layout constraint pinning `first_item` to `second_item`.
    pub fn equal(
        first_item: impl Into<String>,
        first_attribute: LayoutAttribute,
        second_item: impl Into<String>,
        second_attribute: LayoutAttribute,
        constant: f64,
    ) -> Self {
        Self {
            first_item: first_item.into(),
            first_attribute,
            relation: LayoutRelation::Equal,
            second_item: Some(second_item.into()),
            second_attribute,
            multiplier: 1.0,
            constant,
            priority: LAYOUT_PRIORITY_REQUIRED,
            active: false,
            identifier: None,
        }
    }

    /// Validates that the constraint targets a non-empty item with finite numeric parameters.
    pub fn validate(&self) -> VlcResult<()> {
        if self.first_item.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "layout constraint requires a non-empty first_item".to_string(),
            ));
        }
        if !self.multiplier.is_finite() || !self.constant.is_finite() {
            return Err(VlcError::InvalidArg(
                "layout constraint multiplier and constant must be finite".to_string(),
            ));
        }
        if !self.priority.is_finite() || self.priority <= 0.0 || self.priority > LAYOUT_PRIORITY_REQUIRED {
            return Err(VlcError::InvalidArg(
                "layout constraint priority must be in (0.0, 1000.0]".to_string(),
            ));
        }
        Ok(())
    }

    /// Activates or deactivates this constraint (`NSLayoutConstraint.active`).
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }
}

/// Port of `@protocol VLCLibraryHomeViewContainerView <NSObject>`.
///
/// Represents a container view embedded within the macOS home library view
/// hierarchy that tracks its superview Auto Layout constraints and manages
/// connection/disconnection of its backing data-source/observer bindings.
pub trait VlcLibraryHomeViewContainerView {
    /// Returns the non-null list of constraints linking this container view to its superview
    /// (`constraintsWithSuperview`).
    fn constraints_with_superview(&self) -> &[LayoutConstraint];

    /// Replaces the superview constraint array (`setConstraintsWithSuperview:`).
    fn set_constraints_with_superview(&mut self, constraints: Vec<LayoutConstraint>);

    /// Connects the container view's observers, data sources, and active layout state (`connect`).
    fn connect(&mut self);

    /// Disconnects the container view's observers, data sources, and active layout state (`disconnect`).
    fn disconnect(&mut self);
}

/// Concrete pure-Rust state holder implementing [`VlcLibraryHomeViewContainerView`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcLibraryHomeViewContainerState {
    constraints_with_superview: Vec<LayoutConstraint>,
    connected: bool,
}

impl VlcLibraryHomeViewContainerState {
    /// Creates a new disconnected container view state with no superview constraints.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns whether the container view is currently connected.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Validates every registered superview constraint.
    pub fn validate_constraints(&self) -> VlcResult<()> {
        for constraint in &self.constraints_with_superview {
            constraint.validate()?;
        }
        Ok(())
    }
}

impl VlcLibraryHomeViewContainerView for VlcLibraryHomeViewContainerState {
    fn constraints_with_superview(&self) -> &[LayoutConstraint] {
        &self.constraints_with_superview
    }

    fn set_constraints_with_superview(&mut self, mut constraints: Vec<LayoutConstraint>) {
        for constraint in &mut constraints {
            constraint.set_active(self.connected);
        }
        self.constraints_with_superview = constraints;
    }

    fn connect(&mut self) {
        self.connected = true;
        for constraint in &mut self.constraints_with_superview {
            constraint.set_active(true);
        }
    }

    fn disconnect(&mut self) {
        self.connected = false;
        for constraint in &mut self.constraints_with_superview {
            constraint.set_active(false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_container_state_is_disconnected_and_empty() {
        let state = VlcLibraryHomeViewContainerState::new();
        assert!(!state.is_connected());
        assert!(state.constraints_with_superview().is_empty());
    }

    #[test]
    fn connect_and_disconnect_toggle_state_and_constraints() {
        let mut state = VlcLibraryHomeViewContainerState::new();
        let leading = LayoutConstraint::equal(
            "containerView",
            LayoutAttribute::Leading,
            "superview",
            LayoutAttribute::Leading,
            0.0,
        );
        let trailing = LayoutConstraint::equal(
            "containerView",
            LayoutAttribute::Trailing,
            "superview",
            LayoutAttribute::Trailing,
            0.0,
        );

        state.set_constraints_with_superview(vec![leading, trailing]);
        assert!(state.constraints_with_superview().iter().all(|c| !c.active));

        state.connect();
        assert!(state.is_connected());
        assert_eq!(state.constraints_with_superview().len(), 2);
        assert!(state.constraints_with_superview().iter().all(|c| c.active));

        state.disconnect();
        assert!(!state.is_connected());
        assert!(state.constraints_with_superview().iter().all(|c| !c.active));
    }

    #[test]
    fn set_constraints_while_connected_activates_new_constraints() {
        let mut state = VlcLibraryHomeViewContainerState::new();
        state.connect();

        let top = LayoutConstraint::equal(
            "containerView",
            LayoutAttribute::Top,
            "superview",
            LayoutAttribute::Top,
            8.0,
        );
        state.set_constraints_with_superview(vec![top]);

        assert_eq!(state.constraints_with_superview().len(), 1);
        assert!(state.constraints_with_superview()[0].active);
        assert_eq!(state.constraints_with_superview()[0].constant, 8.0);
    }

    #[test]
    fn constraint_validation_rejects_invalid_inputs() {
        let valid = LayoutConstraint::equal(
            "containerView",
            LayoutAttribute::Width,
            "superview",
            LayoutAttribute::Width,
            0.0,
        );
        assert!(valid.validate().is_ok());

        let mut empty_item = valid.clone();
        empty_item.first_item = "   ".to_string();
        assert!(matches!(empty_item.validate(), Err(VlcError::InvalidArg(_))));

        let mut bad_priority = valid;
        bad_priority.priority = 1500.0;
        assert!(matches!(bad_priority.validate(), Err(VlcError::InvalidArg(_))));
    }
}
