//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/xml/Namespaces.hpp`.
//!
//! Copyright (C) 2024 - VideoLabs, VideoLAN and VLC Authors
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

use std::sync::Arc;

use crate::prelude::*;

/// Interned XML namespace string (`adaptive::xml::Namespaces::Entry`).
pub type Entry = String;

/// Shared reference-counted handle to a registered XML namespace (`adaptive::xml::Namespaces::Ptr`).
pub type Ptr = Arc<Entry>;

/// Registry and interning table for XML namespace URIs used by the adaptive DOM parser
/// (`adaptive::xml::Namespaces`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Namespaces {
    nss: Vec<Ptr>,
}

impl Namespaces {
    /// Creates an empty namespace registry (`Namespaces() = default`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a namespace URI (mapping `None` / null to the empty namespace `""`)
    /// and returns a shared handle to the interned entry (`registerNamespace`).
    pub fn register_namespace(&mut self, ns: Option<&str>) -> Ptr {
        let normalized = ns.unwrap_or("");
        if let Some(existing) = self.get_namespace(normalized) {
            return existing;
        }
        let ptr = Arc::new(normalized.to_owned());
        self.nss.push(Arc::clone(&ptr));
        ptr
    }

    /// Registers a non-null namespace string slice and returns its shared handle.
    pub fn register_namespace_str(&mut self, ns: &str) -> Ptr {
        self.register_namespace(Some(ns))
    }

    /// Looks up a previously registered namespace URI (`getNamespace(const std::string &)`).
    pub fn get_namespace(&self, ns: &str) -> Option<Ptr> {
        self.nss.iter().find(|entry| entry.as_str() == ns).cloned()
    }

    /// Looks up a previously registered namespace from an optional string slice
    /// (`getNamespace(const char *)`), returning `None` when `ns` is `None`.
    pub fn get_namespace_opt(&self, ns: Option<&str>) -> Option<Ptr> {
        ns.and_then(|s| self.get_namespace(s))
    }

    /// Returns the number of registered unique namespaces.
    pub fn len(&self) -> usize {
        self.nss.len()
    }

    /// Returns `true` if no namespaces are currently registered.
    pub fn is_empty(&self) -> bool {
        self.nss.is_empty()
    }

    /// Iterates over registered namespace handles in insertion order.
    pub fn iter(&self) -> std::slice::Iter<'_, Ptr> {
        self.nss.iter()
    }

    /// Clears all registered namespaces.
    pub fn clear(&mut self) {
        self.nss.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_registry_returns_none() {
        let nss = Namespaces::new();
        assert!(nss.is_empty());
        assert_eq!(nss.len(), 0);
        assert!(nss.get_namespace("urn:mpeg:dash:schema:mpd:2011").is_none());
        assert!(nss.get_namespace_opt(None).is_none());
    }

    #[test]
    fn register_and_get_deduplicate_shared_ptr() {
        let mut nss = Namespaces::new();
        let uri = "urn:mpeg:dash:schema:mpd:2011";

        let p1 = nss.register_namespace(Some(uri));
        let p2 = nss.register_namespace_str(uri);
        let found = nss.get_namespace(uri).expect("registered namespace must be found");

        assert_eq!(nss.len(), 1);
        assert_eq!(p1.as_str(), uri);
        assert!(Arc::ptr_eq(&p1, &p2));
        assert!(Arc::ptr_eq(&p1, &found));
    }

    #[test]
    fn register_none_normalizes_to_empty_namespace() {
        let mut nss = Namespaces::new();

        let p_none = nss.register_namespace(None);
        let p_empty = nss.register_namespace(Some(""));
        let found = nss.get_namespace("").expect("empty namespace must be found");

        assert_eq!(p_none.as_str(), "");
        assert_eq!(nss.len(), 1);
        assert!(Arc::ptr_eq(&p_none, &p_empty));
        assert!(Arc::ptr_eq(&p_none, &found));
    }

    #[test]
    fn multiple_distinct_namespaces_and_clear() {
        let mut nss = Namespaces::new();
        let dash = "urn:mpeg:dash:schema:mpd:2011";
        let xsi = "http://www.w3.org/2001/XMLSchema-instance";

        let p_dash = nss.register_namespace_str(dash);
        let p_xsi = nss.register_namespace_str(xsi);

        assert_eq!(nss.len(), 2);
        assert!(!Arc::ptr_eq(&p_dash, &p_xsi));
        assert_eq!(nss.get_namespace_opt(Some(xsi)).as_deref().map(String::as_str), Some(xsi));
        assert!(nss.get_namespace("urn:unknown").is_none());

        nss.clear();
        assert!(nss.is_empty());
        assert!(nss.get_namespace(dash).is_none());
    }
}
