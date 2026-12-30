//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/string_dispatcher.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/mkv/string_dispatcher.hpp` (Matroska demuxer)
//! - Copyright (C) 2016 VLC authors, VideoLAN, Videolabs SAS
//! - Author: Filip Roseen <filip@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides `StringDispatcher<P>`, a string-keyed and glob-pattern-capable
//! callback dispatcher matching the exact lookup order, `std::map::insert`
//! first-wins key semantics, and `strstr`-based glob matching semantics of the
//! upstream C++ implementation.

use std::collections::BTreeMap;
use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Callback signature invoked by [`StringDispatcher`] when a pattern matches.
///
/// Mirrors upstream `typedef void(*Processor)(char const*, void*)`, replacing
/// the type-erased `void*` payload with a typed mutable reference `&mut P`.
pub type Processor<P> = fn(&str, &mut P);

/// Exact-match key/callback pair (`StringDispatcher::ProcessorEntry`).
pub type ProcessorEntry<P> = (String, Processor<P>);

/// Ordered container of exact-match handlers (`StringDispatcher::ProcessorContainer`).
///
/// Uses [`BTreeMap`] for lexicographical `Ord` key ordering matching
/// upstream `detail::CStringCompare` (`std::strcmp(s1, s2) < 0`).
pub type ProcessorContainer<P> = BTreeMap<String, Processor<P>>;

/// Decomposed literal segments between `*` wildcards (`StringDispatcher::GlobParts`).
pub type GlobParts = Vec<String>;

/// Insertion-ordered container of glob handlers (`StringDispatcher::GlobContainer`).
pub type GlobContainer<P> = Vec<(GlobParts, Processor<P>)>;

/// Splits a glob pattern on `*` into literal segments matching upstream
/// `StringDispatcher::insert_glob`.
///
/// Unlike `str::split('*')` on an empty string (which yields `[""]`), an empty
/// pattern produces an empty `Vec` so that [`StringDispatcher::find_glob_match`]
/// matches only the empty haystack `""`.
pub fn split_glob_parts(pattern: &str) -> GlobParts {
    if pattern.is_empty() {
        Vec::new()
    } else {
        pattern.split('*').map(str::to_string).collect()
    }
}

/// String and glob-pattern callback dispatcher (`StringDispatcher`).
///
/// Dispatch precedence in [`StringDispatcher::send`]:
/// 1. Exact key match in `processors`
/// 2. First matching pattern in `glob_processors` (in insertion order)
/// 3. Optional `default_handler` (inherited from `Dispatcher`)
pub struct StringDispatcher<P> {
    processors: ProcessorContainer<P>,
    glob_processors: GlobContainer<P>,
    default_handler: Option<Processor<P>>,
}

impl<P> StringDispatcher<P> {
    /// Creates an empty dispatcher with no exact, glob, or default handlers.
    pub fn new() -> Self {
        Self {
            processors: BTreeMap::new(),
            glob_processors: Vec::new(),
            default_handler: None,
        }
    }

    /// Hook matching `Dispatcher::on_create()` (no-op by default).
    pub fn on_create(&mut self) {}

    /// Sets the fallback handler invoked when neither exact nor glob handlers match
    /// (`Dispatcher::set_default_handler`).
    pub fn set_default_handler(&mut self, callback: Processor<P>) {
        self.default_handler = Some(callback);
    }

    /// Clears the fallback handler.
    pub fn clear_default_handler(&mut self) {
        self.default_handler = None;
    }

    /// Returns the currently configured fallback handler, if any.
    pub fn default_handler(&self) -> Option<Processor<P>> {
        self.default_handler
    }

    /// Registers an exact-match handler (`StringDispatcher::insert`).
    ///
    /// Matches `std::map::insert` semantics: if `pattern` is already present,
    /// the existing handler is preserved.
    pub fn insert(&mut self, pattern: impl Into<String>, callback: Processor<P>) {
        self.processors.entry(pattern.into()).or_insert(callback);
    }

    /// Registers an exact-match `(pattern, callback)` entry.
    pub fn insert_entry(&mut self, data: ProcessorEntry<P>) {
        self.insert(data.0, data.1);
    }

    /// Registers a `*`-wildcard glob handler (`StringDispatcher::insert_glob`).
    pub fn insert_glob(&mut self, pattern: impl AsRef<str>, callback: Processor<P>) {
        let parts = split_glob_parts(pattern.as_ref());
        self.glob_processors.push((parts, callback));
    }

    /// Registers a glob `(pattern, callback)` entry.
    pub fn insert_glob_entry(&mut self, data: ProcessorEntry<P>) {
        self.insert_glob(data.0, data.1);
    }

    /// Builder-style helper to register an exact-match handler.
    pub fn with_case(mut self, pattern: impl Into<String>, callback: Processor<P>) -> Self {
        self.insert(pattern, callback);
        self
    }

    /// Builder-style helper to register a glob handler.
    pub fn with_glob(mut self, pattern: impl AsRef<str>, callback: Processor<P>) -> Self {
        self.insert_glob(pattern, callback);
        self
    }

    /// Builder-style helper to register the default fallback handler.
    pub fn with_default(mut self, callback: Processor<P>) -> Self {
        self.set_default_handler(callback);
        self
    }

    /// Finds the first glob handler matching `haystack` (`StringDispatcher::find_glob_match`).
    ///
    /// Preserves the exact upstream matching algorithm:
    /// - Empty `parts` matches only `haystack == ""`.
    /// - `parts[0]` must match at the start of `haystack`.
    /// - Each subsequent `part` is located via first-occurrence search (`str::find`,
    ///   matching `std::strstr`) advancing past the matched slice.
    /// - Succeeds if the haystack is exhausted at the end of `parts` or the final
    ///   part is empty (trailing `*` wildcard).
    pub fn find_glob_match(&self, haystack: &str) -> Option<Processor<P>> {
        for (parts, callback) in &self.glob_processors {
            let Some((first_part, remaining_parts)) = parts.split_first() else {
                if haystack.is_empty() {
                    return Some(*callback);
                }
                continue;
            };

            let Some(mut rest) = haystack.strip_prefix(first_part.as_str()) else {
                continue;
            };

            let mut matched = true;
            for part in remaining_parts {
                if let Some(pos) = rest.find(part.as_str()) {
                    rest = &rest[pos + part.len()..];
                } else {
                    matched = false;
                    break;
                }
            }

            if !matched {
                continue;
            }

            if rest.is_empty() || parts.last().is_some_and(String::is_empty) {
                return Some(*callback);
            }
        }

        None
    }

    /// Dispatches `s` with mutable `payload` to the highest-precedence matching handler
    /// (`StringDispatcher::send`).
    ///
    /// Returns `true` if an exact, glob, or default handler was invoked; `false` otherwise.
    pub fn send(&self, s: &str, payload: &mut P) -> bool {
        if let Some(&callback) = self.processors.get(s) {
            callback(s, payload);
            return true;
        }

        if let Some(glob_callback) = self.find_glob_match(s) {
            glob_callback(s, payload);
            return true;
        }

        if let Some(default_callback) = self.default_handler {
            default_callback(s, payload);
            return true;
        }

        false
    }

    /// Number of registered exact-match handlers.
    pub fn exact_len(&self) -> usize {
        self.processors.len()
    }

    /// Number of registered glob handlers.
    pub fn glob_len(&self) -> usize {
        self.glob_processors.len()
    }

    /// Returns `true` if no exact, glob, or default handlers are registered.
    pub fn is_empty(&self) -> bool {
        self.processors.is_empty()
            && self.glob_processors.is_empty()
            && self.default_handler.is_none()
    }

    /// Returns a read-only view of the exact-match handler map.
    pub fn exact_handlers(&self) -> &ProcessorContainer<P> {
        &self.processors
    }

    /// Returns a read-only view of the glob handler list.
    pub fn glob_handlers(&self) -> &GlobContainer<P> {
        &self.glob_processors
    }
}

impl<P> Clone for StringDispatcher<P> {
    fn clone(&self) -> Self {
        Self {
            processors: self.processors.clone(),
            glob_processors: self.glob_processors.clone(),
            default_handler: self.default_handler,
        }
    }
}

impl<P> Default for StringDispatcher<P> {
    fn default() -> Self {
        Self::new()
    }
}

impl<P> fmt::Debug for StringDispatcher<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StringDispatcher")
            .field("exact_count", &self.processors.len())
            .field("glob_count", &self.glob_processors.len())
            .field("has_default", &self.default_handler.is_some())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default, Debug, PartialEq, Eq)]
    struct TestPayload {
        tag: &'static str,
        last_key: String,
    }

    fn on_exact_first(s: &str, p: &mut TestPayload) {
        p.tag = "exact_first";
        p.last_key = s.to_string();
    }

    fn on_exact_second(s: &str, p: &mut TestPayload) {
        p.tag = "exact_second";
        p.last_key = s.to_string();
    }

    fn on_glob_a(s: &str, p: &mut TestPayload) {
        p.tag = "glob_a";
        p.last_key = s.to_string();
    }

    fn on_glob_b(s: &str, p: &mut TestPayload) {
        p.tag = "glob_b";
        p.last_key = s.to_string();
    }

    fn on_default(s: &str, p: &mut TestPayload) {
        p.tag = "default";
        p.last_key = s.to_string();
    }

    #[test]
    fn exact_dispatch_precedence_and_no_overwrite() {
        let mut d = StringDispatcher::<TestPayload>::new();
        assert!(d.is_empty());

        d.insert("V_MPEG4/ISO/AVC", on_exact_first);
        // std::map::insert does not overwrite an already-present key
        d.insert("V_MPEG4/ISO/AVC", on_exact_second);
        d.insert_glob("V_*", on_glob_a);

        assert_eq!(d.exact_len(), 1);
        assert_eq!(d.glob_len(), 1);
        assert!(!d.is_empty());

        let mut payload = TestPayload::default();
        assert!(d.send("V_MPEG4/ISO/AVC", &mut payload));
        assert_eq!(payload.tag, "exact_first");
        assert_eq!(payload.last_key, "V_MPEG4/ISO/AVC");

        // Unmatched without default handler returns false
        let mut miss = TestPayload::default();
        assert!(!d.send("UNKNOWN", &mut miss));
        assert_eq!(miss.tag, "");
    }

    #[test]
    fn glob_splitting_and_matching_edge_cases() {
        assert!(split_glob_parts("").is_empty());
        assert_eq!(split_glob_parts("*"), vec!["", ""]);
        assert_eq!(split_glob_parts("A_*"), vec!["A_", ""]);
        assert_eq!(split_glob_parts("*_TEXT"), vec!["", "_TEXT"]);
        assert_eq!(split_glob_parts("a**b"), vec!["a", "", "b"]);

        let mut empty_only = StringDispatcher::<TestPayload>::new();
        empty_only.insert_glob("", on_glob_a);
        assert!(empty_only.find_glob_match("").is_some());
        assert!(empty_only.find_glob_match("x").is_none());

        let mut star = StringDispatcher::<TestPayload>::new();
        star.insert_glob("*", on_glob_a);
        assert!(star.find_glob_match("").is_some());
        assert!(star.find_glob_match("anything/at/all").is_some());

        let mut multi = StringDispatcher::<TestPayload>::new();
        multi.insert_glob("a*b*c", on_glob_a);
        assert!(multi.find_glob_match("abc").is_some());
        assert!(multi.find_glob_match("axxxbyyyc").is_some());
        assert!(multi.find_glob_match("axxxbyyycz").is_none());
        assert!(multi.find_glob_match("xabc").is_none());

        let mut double_star = StringDispatcher::<TestPayload>::new();
        double_star.insert_glob("a**b", on_glob_a);
        assert!(double_star.find_glob_match("ab").is_some());
        assert!(double_star.find_glob_match("a_mid_b").is_some());
        assert!(double_star.find_glob_match("a_mid_bc").is_none());
    }

    #[test]
    fn glob_insertion_order_and_default_fallback() {
        let mut d = StringDispatcher::<TestPayload>::new()
            .with_glob("S_TEXT/*", on_glob_a)
            .with_glob("S_*", on_glob_b)
            .with_default(on_default);

        let mut p = TestPayload::default();
        assert!(d.send("S_TEXT/UTF8", &mut p));
        assert_eq!(p.tag, "glob_a");

        assert!(d.send("S_VOBSUB", &mut p));
        assert_eq!(p.tag, "glob_b");

        assert!(d.send("X_CUSTOM", &mut p));
        assert_eq!(p.tag, "default");
        assert_eq!(p.last_key, "X_CUSTOM");

        d.clear_default_handler();
        assert!(!d.send("X_CUSTOM", &mut p));
    }

    #[test]
    fn mkv_codec_id_dispatch_simulation() {
        #[derive(Default)]
        struct CodecState {
            fourcc: Option<VlcFourcc>,
            category: EsCategory,
        }

        fn handle_avc(_s: &str, st: &mut CodecState) {
            st.fourcc = Some(VlcFourcc::from_bytes(*b"h264"));
            st.category = EsCategory::Video;
        }
        fn handle_audio_glob(_s: &str, st: &mut CodecState) {
            st.category = EsCategory::Audio;
        }
        fn handle_unknown(_s: &str, st: &mut CodecState) {
            st.category = EsCategory::Unknown;
        }

        let mut d = StringDispatcher::new();
        d.on_create();
        d.insert_entry(("V_MPEG4/ISO/AVC".to_string(), handle_avc));
        d.insert_glob_entry(("A_*".to_string(), handle_audio_glob));
        d.set_default_handler(handle_unknown);

        let mut st = CodecState::default();
        assert!(d.send("V_MPEG4/ISO/AVC", &mut st));
        assert_eq!(st.category, EsCategory::Video);
        assert_eq!(st.fourcc, Some(VlcFourcc::from_bytes(*b"h264")));

        assert!(d.send("A_OPUS", &mut st));
        assert_eq!(st.category, EsCategory::Audio);

        assert!(d.send("B_ATTACHMENT", &mut st));
        assert_eq!(st.category, EsCategory::Unknown);
    }

    #[test]
    fn clone_and_debug_without_payload_bounds() {
        struct OpaquePayload(i32);
        fn bump(_s: &str, p: &mut OpaquePayload) {
            p.0 += 1;
        }

        let d1 = StringDispatcher::<OpaquePayload>::default()
            .with_case("K", bump)
            .with_glob("G*", bump)
            .with_default(bump);
        let d2 = d1.clone();

        let dbg = format!("{d2:?}");
        assert!(dbg.contains("StringDispatcher"));
        assert!(dbg.contains("exact_count: 1"));
        assert!(dbg.contains("glob_count: 1"));
        assert!(dbg.contains("has_default: true"));

        let mut p = OpaquePayload(0);
        assert!(d2.send("K", &mut p));
        assert!(d2.send("G1", &mut p));
        assert!(d2.send("Z", &mut p));
        assert_eq!(p.0, 3);
    }
}
