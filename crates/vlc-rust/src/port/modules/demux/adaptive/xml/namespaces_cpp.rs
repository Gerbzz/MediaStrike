//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/xml/Namespaces.cpp`
//! (with declarations from `modules/demux/adaptive/xml/Namespaces.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2024 - VideoLabs, VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::sync::Arc;

use crate::prelude::*;

/// Interned XML namespace string (`adaptive::xml::Namespaces::Entry`).
pub type Entry = String;

/// Reference-counted handle to an interned XML namespace (`adaptive::xml::Namespaces::Ptr`).
pub type Ptr = Arc<Entry>;

/// Registry for XML namespace strings used by the adaptive streaming DOM parser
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

    /// Registers `ns` (treating `None` / `nullptr` as `""`) and returns its shared
    /// [`Ptr`], reusing any existing entry with the same namespace URI.
    ///
    /// Note: upstream `Namespaces.cpp` allocated `std::make_shared<Entry>(std::string(ns))`
    /// without pushing it onto `nss`; this port stores a clone in `self.nss` so
    /// subsequent lookups and deduplication behave consistently with `Namespaces.hpp`.
    pub fn register_namespace(&mut self, ns: Option<&str>) -> Ptr {
        let ns = ns.unwrap_or("");
        if let Some(ptr) = self.get_namespace(ns) {
            return ptr;
        }
        let ptr = Arc::new(ns.to_owned());
        self.nss.push(Arc::clone(&ptr));
        ptr
    }

    /// Looks up a previously registered namespace matching `ns`
    /// (`getNamespace(const std::string &)` / `getNamespace(const char *)`).
    pub fn get_namespace(&self, ns: &str) -> Option<Ptr> {
        self.nss
            .iter()
            .find(|entry| entry.as_str() == ns)
            .map(Arc::clone)
    }

    /// Returns the number of registered namespace entries.
    pub fn len(&self) -> usize {
        self.nss.len()
    }

    /// Returns `true` if no namespaces have been registered.
    pub fn is_empty(&self) -> bool {
        self.nss.is_empty()
    }

    /// Returns a read-only slice of all registered namespace handles.
    pub fn entries(&self) -> &[Ptr] {
        &self.nss
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_none_maps_to_empty_and_deduplicates() {
        let mut reg = Namespaces::new();
        assert!(reg.is_empty());

        let first = reg.register_namespace(None);
        assert_eq!(first.as_str(), "");
        assert_eq!(reg.len(), 1);

        let second = reg.register_namespace(Some(""));
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(reg.len(), 1);

        let looked_up = reg.get_namespace("").expect("empty namespace should exist");
        assert!(Arc::ptr_eq(&first, &looked_up));
    }

    #[test]
    fn register_and_lookup_distinct_namespaces() {
        let mut reg = Namespaces::new();
        let mpd = "urn:mpeg:dash:schema:mpd:2011";
        let xlink = "http://www.w3.org/1999/xlink";

        let p1 = reg.register_namespace(Some(mpd));
        let p2 = reg.register_namespace(Some(xlink));
        let p1_again = reg.register_namespace(Some(mpd));

        assert_eq!(reg.len(), 2);
        assert!(Arc::ptr_eq(&p1, &p1_again));
        assert!(!Arc::ptr_eq(&p1, &p2));
        assert_eq!(reg.get_namespace(mpd).as_deref().map(String::as_str), Some(mpd));
        assert_eq!(reg.get_namespace(xlink).as_deref().map(String::as_str), Some(xlink));
        assert_eq!(reg.entries().len(), 2);
    }

    #[test]
    fn lookup_missing_or_whitespace_mismatch_returns_none() {
        let mut reg = Namespaces::new();
        assert!(reg.get_namespace("").is_none());

        reg.register_namespace(Some(""));
        assert!(reg.get_namespace(" ").is_none());
        assert!(reg.get_namespace("urn:example:unknown").is_none());
    }
}
