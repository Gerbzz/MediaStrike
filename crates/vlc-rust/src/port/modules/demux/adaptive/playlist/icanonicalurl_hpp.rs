//! Pure-Rust port of `videolan/vlc`: `modules/demux/adaptive/playlist/ICanonicalUrl.hpp`.
//!
//! Copyright (C) 2014 - VideoLAN and VLC Authors
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published
//! by the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use crate::prelude::*;
use std::fmt;
use std::sync::{Arc, Weak};

/// A single segment component inside an adaptive playlist [`Url`].
///
/// Mirrors `adaptive::playlist::Url::Component` (without external template pointer
/// coupling, keeping this module self-contained).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UrlComponent {
    component: String,
    b_scheme: bool,
    b_dir: bool,
    b_absolute: bool,
}

impl UrlComponent {
    /// Creates a new URL component and classifies its scheme, directory, and
    /// absolute-path flags following `Url::Component::Component`.
    pub fn new(component: impl Into<String>) -> Self {
        let component = component.into();
        let mut b_scheme = false;
        let mut b_dir = false;
        let mut b_absolute = false;

        if !component.is_empty() {
            b_dir = component.ends_with('/');
            if let (Some(scheme_sep), Some(first_slash)) =
                (component.find("://"), component.find('/'))
            {
                b_scheme = scheme_sep + 1 == first_slash;
            }
            b_absolute = component.starts_with('/');
        }

        Self {
            component,
            b_scheme,
            b_dir,
            b_absolute,
        }
    }

    /// Returns the raw string of this component.
    pub fn as_str(&self) -> &str {
        &self.component
    }

    /// Returns `true` if this component begins with a URI scheme (e.g. `https://`).
    pub const fn has_scheme(&self) -> bool {
        self.b_scheme
    }

    /// Returns `true` if this component represents a directory (ends with `/`).
    pub const fn is_dir(&self) -> bool {
        self.b_dir
    }

    /// Returns `true` if this component is an origin-relative absolute path (starts with `/`).
    pub const fn is_absolute(&self) -> bool {
        self.b_absolute
    }
}

/// Composable adaptive playlist URL built from ordered [`UrlComponent`] segments.
///
/// Mirrors `adaptive::playlist::Url` as referenced by `ICanonicalUrl.hpp`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Url {
    components: Vec<UrlComponent>,
}

impl Url {
    /// Creates an empty `Url` (`Url::Url()`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a `Url` from a single [`UrlComponent`].
    pub fn from_component(component: UrlComponent) -> Self {
        let mut url = Self::new();
        url.prepend_component(component);
        url
    }

    /// Creates a `Url` from a string segment (`Url::Url(const std::string &)`).
    pub fn from_segment(segment: impl Into<String>) -> Self {
        Self::from_component(UrlComponent::new(segment))
    }

    /// Returns `true` if the first component carries a URI scheme (`Url::hasScheme()`).
    pub fn has_scheme(&self) -> bool {
        self.components
            .first()
            .is_some_and(UrlComponent::has_scheme)
    }

    /// Returns `true` if there are no URL components (`Url::empty()`).
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    /// Returns a slice of the underlying components.
    pub fn components(&self) -> &[UrlComponent] {
        &self.components
    }

    /// Prepends a [`UrlComponent`] (`Url::prepend(const Component &)`).
    pub fn prepend_component(&mut self, component: UrlComponent) -> &mut Self {
        self.components.insert(0, component);
        self
    }

    /// Appends a [`UrlComponent`] (`Url::append(const Component &)`).
    pub fn append_component(&mut self, component: UrlComponent) -> &mut Self {
        if let Some(last) = self.components.last() {
            if !last.b_dir && (self.components.len() > 1 || !last.b_scheme) {
                self.components.pop();
            }
        }
        self.components.push(component);
        self
    }

    /// Prepends all components from another `Url` (`Url::prepend(const Url &)`).
    pub fn prepend(&mut self, url: &Url) -> &mut Self {
        self.components.splice(0..0, url.components.iter().cloned());
        self
    }

    /// Appends all components from another `Url` (`Url::append(const Url &)`).
    pub fn append(&mut self, url: &Url) -> &mut Self {
        let Some(first_new) = url.components.first() else {
            return self;
        };

        if !self.components.is_empty() && first_new.b_absolute && self.components[0].b_scheme {
            self.components.truncate(1);
            if let Some(scheme_pos) = self.components[0].component.find("://") {
                if let Some(rel_slash) = self.components[0].component[scheme_pos + 3..].find('/') {
                    let path_pos = scheme_pos + 3 + rel_slash;
                    self.components[0].component.truncate(path_pos);
                    self.components[0].b_dir = false;
                }
            }
            self.components.extend(url.components.iter().cloned());
            return self;
        }

        if let Some(last) = self.components.last() {
            if !last.b_dir && (self.components.len() > 1 || !last.b_scheme) {
                self.components.pop();
            }
        }
        self.components.extend(url.components.iter().cloned());
        self
    }

    /// Resolves all components into a single URL string (`Url::toString()`).
    pub fn resolve_to_string(&self) -> String {
        let mut resolved = String::new();
        for comp in &self.components {
            if resolved.is_empty() {
                resolved = comp.component.clone();
            } else {
                resolved = resolve_uri(&resolved, &comp.component);
            }
        }
        resolved
    }
}

impl From<&str> for Url {
    fn from(value: &str) -> Self {
        Self::from_segment(value)
    }
}

impl From<String> for Url {
    fn from(value: String) -> Self {
        Self::from_segment(value)
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.resolve_to_string())
    }
}

/// Abstract canonical URL interface (`adaptive::playlist::ICanonicalUrl`).
///
/// In C++, `PREREQ_VIRTUAL(ICanonicalUrl)` disables copy/move operations to prevent
/// polymorphic object slicing; Rust prevents slicing inherently through trait objects
/// (`&dyn ICanonicalUrl`).
pub trait ICanonicalUrl {
    /// Returns this node's canonical URL segment (`virtual Url getUrlSegment() const = 0`).
    fn get_url_segment(&self) -> Url;

    /// Returns the optional parent `ICanonicalUrl` node in the playlist hierarchy.
    fn parent(&self) -> Option<&dyn ICanonicalUrl> {
        None
    }

    /// Returns the parent's canonical URL segment, or an empty [`Url`] if no parent is set
    /// (`protected: Url getParentUrlSegment() const`).
    fn get_parent_url_segment(&self) -> Url {
        self.parent()
            .map_or_else(Url::new, ICanonicalUrl::get_url_segment)
    }
}

/// Borrowed parent-link state mirroring `ICanonicalUrl`'s `parentUrlMember` field
/// (`const ICanonicalUrl *parentUrlMember`) and protected `getParentUrlSegment()` helper.
#[derive(Default)]
pub struct CanonicalUrlParent<'a> {
    parent_url_member: Option<&'a dyn ICanonicalUrl>,
}

impl<'a> CanonicalUrlParent<'a> {
    /// Constructs a parent link (`ICanonicalUrl(const ICanonicalUrl *parent = nullptr)`).
    pub const fn new(parent: Option<&'a dyn ICanonicalUrl>) -> Self {
        Self {
            parent_url_member: parent,
        }
    }

    /// Sets or clears the parent canonical URL node (`void setParent(const ICanonicalUrl *parent)`).
    pub fn set_parent(&mut self, parent: Option<&'a dyn ICanonicalUrl>) {
        self.parent_url_member = parent;
    }

    /// Returns the currently attached parent node, if any.
    pub const fn parent(&self) -> Option<&'a dyn ICanonicalUrl> {
        self.parent_url_member
    }

    /// Resolves the parent's URL segment or returns an empty [`Url`] (`getParentUrlSegment()`).
    pub fn get_parent_url_segment(&self) -> Url {
        self.parent_url_member
            .map_or_else(Url::new, ICanonicalUrl::get_url_segment)
    }
}

impl fmt::Debug for CanonicalUrlParent<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CanonicalUrlParent")
            .field("has_parent", &self.parent_url_member.is_some())
            .finish()
    }
}

/// Thread-safe weak parent-link state for owned playlist trees where borrowing
/// lifetimes are inconvenient.
#[derive(Default, Clone)]
pub struct SharedCanonicalUrlParent {
    parent_url_member: Option<Weak<dyn ICanonicalUrl + Send + Sync>>,
}

impl SharedCanonicalUrlParent {
    /// Constructs a weak parent link from an optional `Arc` parent.
    pub fn new(parent: Option<&Arc<dyn ICanonicalUrl + Send + Sync>>) -> Self {
        Self {
            parent_url_member: parent.map(Arc::downgrade),
        }
    }

    /// Updates or clears the parent node.
    pub fn set_parent(&mut self, parent: Option<&Arc<dyn ICanonicalUrl + Send + Sync>>) {
        self.parent_url_member = parent.map(Arc::downgrade);
    }

    /// Attempts to upgrade and return the parent node if it is still alive.
    pub fn parent(&self) -> Option<Arc<dyn ICanonicalUrl + Send + Sync>> {
        self.parent_url_member.as_ref().and_then(Weak::upgrade)
    }

    /// Resolves the parent's URL segment or returns an empty [`Url`].
    pub fn get_parent_url_segment(&self) -> Url {
        self.parent()
            .map_or_else(Url::new, |parent| parent.get_url_segment())
    }
}

impl fmt::Debug for SharedCanonicalUrlParent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SharedCanonicalUrlParent")
            .field("has_live_parent", &self.parent().is_some())
            .finish()
    }
}

fn has_uri_scheme(s: &str) -> bool {
    if let (Some(scheme_sep), Some(first_slash)) = (s.find("://"), s.find('/')) {
        scheme_sep + 1 == first_slash
    } else {
        false
    }
}

fn split_origin_and_path(uri: &str) -> Option<(&str, &str)> {
    let scheme_pos = uri.find("://")?;
    let after_scheme = scheme_pos + 3;
    match uri[after_scheme..].find('/') {
        Some(rel_slash) => {
            let split_at = after_scheme + rel_slash;
            Some((&uri[..split_at], &uri[split_at..]))
        }
        None => Some((uri, "")),
    }
}

fn normalize_dot_segments(path: &str) -> String {
    let leading_slash = path.starts_with('/');
    let trailing_slash = path.ends_with('/');
    let mut stack: Vec<&str> = Vec::new();

    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            other => stack.push(other),
        }
    }

    let mut out = String::new();
    if leading_slash {
        out.push('/');
    }
    out.push_str(&stack.join("/"));
    if trailing_slash && !stack.is_empty() && !out.ends_with('/') {
        out.push('/');
    }
    out
}

fn resolve_uri(base: &str, rel: &str) -> String {
    if rel.is_empty() {
        return base.to_string();
    }
    if has_uri_scheme(rel) {
        return rel.to_string();
    }
    if rel.starts_with("//") {
        if let Some(colon_pos) = base.find(':') {
            return format!("{}:{}", &base[..colon_pos], rel);
        }
    }

    if let Some((origin, base_path)) = split_origin_and_path(base) {
        if rel.starts_with('/') {
            return format!("{origin}{}", normalize_dot_segments(rel));
        }
        let dir_prefix = match base_path.rfind('/') {
            Some(pos) => &base_path[..=pos],
            None => "/",
        };
        let joined = format!("{dir_prefix}{rel}");
        return format!("{origin}{}", normalize_dot_segments(&joined));
    }

    if rel.starts_with('/') {
        return normalize_dot_segments(rel);
    }

    let dir_prefix = match base.rfind('/') {
        Some(pos) => &base[..=pos],
        None => "",
    };
    normalize_dot_segments(&format!("{dir_prefix}{rel}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct PlaylistNode<'a> {
        parent: CanonicalUrlParent<'a>,
        segment: Url,
    }

    impl<'a> PlaylistNode<'a> {
        fn new(parent: Option<&'a dyn ICanonicalUrl>, segment: &str) -> Self {
            Self {
                parent: CanonicalUrlParent::new(parent),
                segment: Url::from_segment(segment),
            }
        }
    }

    impl ICanonicalUrl for PlaylistNode<'_> {
        fn get_url_segment(&self) -> Url {
            let mut url = self.get_parent_url_segment();
            url.append(&self.segment);
            url
        }

        fn parent(&self) -> Option<&dyn ICanonicalUrl> {
            self.parent.parent()
        }
    }

    #[test]
    fn no_parent_returns_empty_parent_url_segment() {
        let mut node = PlaylistNode::new(None, "https://cdn.example.com/live/manifest.mpd");
        assert!(node.get_parent_url_segment().is_empty());
        assert_eq!(
            node.get_url_segment().resolve_to_string(),
            "https://cdn.example.com/live/manifest.mpd"
        );

        let root = PlaylistNode::new(None, "https://other.example.com/base/");
        node.parent.set_parent(Some(&root));
        assert!(!node.get_parent_url_segment().is_empty());

        node.parent.set_parent(None);
        assert!(node.get_parent_url_segment().is_empty());
    }

    #[test]
    fn hierarchical_canonical_url_chain_resolves_relative_and_absolute_segments() {
        let playlist = PlaylistNode::new(None, "https://cdn.example.com/dash/master.mpd");
        let period = PlaylistNode::new(Some(&playlist), "period1/");
        let adaptation = PlaylistNode::new(Some(&period), "video/");
        let representation = PlaylistNode::new(Some(&adaptation), "seg_0001.m4s");

        assert_eq!(
            representation.get_url_segment().resolve_to_string(),
            "https://cdn.example.com/dash/period1/video/seg_0001.m4s"
        );

        let abs_rep = PlaylistNode::new(Some(&adaptation), "/override/init.mp4");
        assert_eq!(
            abs_rep.get_url_segment().resolve_to_string(),
            "https://cdn.example.com/override/init.mp4"
        );
    }

    #[test]
    fn shared_canonical_url_parent_tracks_live_and_dropped_parents() {
        struct OwnedNode {
            parent: SharedCanonicalUrlParent,
            segment: Url,
        }

        impl ICanonicalUrl for OwnedNode {
            fn get_url_segment(&self) -> Url {
                let mut url = self.parent.get_parent_url_segment();
                url.append(&self.segment);
                url
            }
        }

        let root: Arc<dyn ICanonicalUrl + Send + Sync> = Arc::new(OwnedNode {
            parent: SharedCanonicalUrlParent::default(),
            segment: Url::from_segment("https://media.example.org/v1/"),
        });
        let child = OwnedNode {
            parent: SharedCanonicalUrlParent::new(Some(&root)),
            segment: Url::from_segment("../v2/audio.m4a"),
        };

        assert_eq!(
            child.get_url_segment().resolve_to_string(),
            "https://media.example.org/v2/audio.m4a"
        );

        drop(root);
        assert!(child.parent.get_parent_url_segment().is_empty());
        assert_eq!(
            child.get_url_segment().resolve_to_string(),
            "../v2/audio.m4a"
        );
    }

    #[test]
    fn url_component_classification_and_reparenting() {
        let scheme = UrlComponent::new("https://example.com/a/");
        assert!(scheme.has_scheme());
        assert!(scheme.is_dir());
        assert!(!scheme.is_absolute());

        let abs = UrlComponent::new("/segments/1.ts");
        assert!(!abs.has_scheme());
        assert!(!abs.is_dir());
        assert!(abs.is_absolute());

        let rel = UrlComponent::new("sub/");
        assert!(!rel.has_scheme());
        assert!(rel.is_dir());
        assert!(!rel.is_absolute());

        let mut base = Url::from_component(scheme);
        base.append_component(rel).append_component(UrlComponent::new("chunk.m4s"));
        assert_eq!(base.to_string(), "https://example.com/a/sub/chunk.m4s");
    }
}
