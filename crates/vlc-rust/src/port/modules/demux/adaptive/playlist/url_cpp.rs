//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/Url.cpp`
//! (and its paired header `modules/demux/adaptive/playlist/Url.hpp`).
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/playlist/Url.cpp` (~152 LOC)
//! - Copyright (C) 2014 VideoLAN and VLC Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

use std::any::Any;
use std::fmt;
use std::sync::Arc;

/// Opaque shared handle corresponding to `const SegmentTemplate *` in upstream
/// `adaptive::playlist::Url::Component`.
#[derive(Clone)]
pub struct SegmentTemplateHandle(Arc<dyn Any + Send + Sync>);

impl SegmentTemplateHandle {
    /// Wraps any `Send + Sync + 'static` segment template representation.
    pub fn new<T: Any + Send + Sync>(value: T) -> Self {
        Self(Arc::new(value))
    }

    /// Attempts to downcast the underlying segment template handle to `T`.
    pub fn downcast_ref<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.0.downcast_ref::<T>()
    }
}

impl fmt::Debug for SegmentTemplateHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("SegmentTemplateHandle")
            .field(&Arc::as_ptr(&self.0))
            .finish()
    }
}

impl PartialEq for SegmentTemplateHandle {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for SegmentTemplateHandle {}

/// Representation-level template resolver corresponding to
/// `BaseRepresentation::contextualize(size_t, const std::string &, const SegmentTemplate *)`.
pub trait UrlContextualizer {
    fn contextualize(
        &self,
        index: usize,
        component: &str,
        templ: Option<&SegmentTemplateHandle>,
    ) -> String;
}

/// Single path/base segment within a [`Url`] (`adaptive::playlist::Url::Component`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Component {
    component: String,
    templ: Option<SegmentTemplateHandle>,
    b_scheme: bool,
    b_dir: bool,
    b_absolute: bool,
}

impl Component {
    /// Constructs a [`Component`] from a URL fragment string without a segment template.
    pub fn new(str_val: impl Into<String>) -> Self {
        Self::with_template(str_val, None)
    }

    /// Constructs a [`Component`] from a URL fragment string and an optional segment template.
    pub fn with_template(
        str_val: impl Into<String>,
        templ: Option<SegmentTemplateHandle>,
    ) -> Self {
        let component = str_val.into();
        let mut b_scheme = false;
        let mut b_dir = false;
        let mut b_absolute = false;

        if !component.is_empty() {
            let bytes = component.as_bytes();
            b_dir = bytes[bytes.len() - 1] == b'/';
            // Mirrors C++: component.find_first_of("://") == (component.find_first_of('/') - 1)
            let first_colon_or_slash = bytes.iter().position(|&b| b == b':' || b == b'/');
            let first_slash = bytes.iter().position(|&b| b == b'/');
            b_scheme = match (first_colon_or_slash, first_slash) {
                (Some(cs), Some(s)) => s > 0 && cs == s - 1,
                _ => false,
            };
            b_absolute = bytes[0] == b'/';
        }

        Self {
            component,
            templ,
            b_scheme,
            b_dir,
            b_absolute,
        }
    }

    /// Returns the raw component string.
    pub fn as_str(&self) -> &str {
        &self.component
    }

    /// Returns the optional associated segment template handle.
    pub fn templ(&self) -> Option<&SegmentTemplateHandle> {
        self.templ.as_ref()
    }

    /// Returns `true` if this component carries a URI scheme prefix.
    pub fn is_scheme(&self) -> bool {
        self.b_scheme
    }

    /// Returns `true` if this component ends with `'/'`.
    pub fn is_dir(&self) -> bool {
        self.b_dir
    }

    /// Returns `true` if this component begins with `'/'`.
    pub fn is_absolute(&self) -> bool {
        self.b_absolute
    }
}

/// Composable adaptive playlist URL (`adaptive::playlist::Url`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Url {
    components: Vec<Component>,
}

impl Url {
    /// Creates an empty [`Url`].
    pub fn new() -> Self {
        Self {
            components: Vec::new(),
        }
    }

    /// Creates a [`Url`] initialized with a single [`Component`].
    pub fn from_component(comp: Component) -> Self {
        let mut url = Self::new();
        url.prepend_component(comp);
        url
    }

    /// Creates a [`Url`] initialized with a string [`Component`].
    pub fn from_str_component(str_val: impl Into<String>) -> Self {
        let mut url = Self::new();
        url.prepend_component(Component::new(str_val));
        url
    }

    /// Returns `true` if the leading component specifies a URI scheme.
    pub fn has_scheme(&self) -> bool {
        self.components.first().is_some_and(|c| c.b_scheme)
    }

    /// Returns `true` if this [`Url`] has no components.
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    /// Returns the underlying component slice.
    pub fn components(&self) -> &[Component] {
        &self.components
    }

    /// Inserts a [`Component`] at the front of the URL.
    pub fn prepend_component(&mut self, comp: Component) -> &mut Self {
        self.components.insert(0, comp);
        self
    }

    /// Appends a [`Component`], replacing a trailing non-directory component if present.
    pub fn append_component(&mut self, comp: Component) -> &mut Self {
        if self.components.last().is_some_and(|c| !c.b_dir) {
            self.components.pop();
        }
        self.components.push(comp);
        self
    }

    /// Prepends all components from `url` to the front of `self`.
    pub fn prepend(&mut self, url: &Url) -> &mut Self {
        self.components.splice(0..0, url.components.iter().cloned());
        self
    }

    /// Appends all components from `url` to `self`, handling root-relative paths
    /// against an existing scheme+authority component.
    pub fn append(&mut self, url: &Url) -> &mut Self {
        if url.components.is_empty() {
            return self;
        }

        if !self.components.is_empty() && url.components[0].b_absolute && self.components[0].b_scheme {
            while self.components.len() > 1 {
                self.components.pop();
            }
            let scheme = self.components[0].component.clone();
            if let Some(schemepos) = scheme.find([':', '/']) {
                let search_from = schemepos.saturating_add(3);
                if search_from < scheme.len() {
                    if let Some(rel_pathpos) =
                        scheme.as_bytes()[search_from..].iter().position(|&b| b == b'/')
                    {
                        let pathpos = search_from + rel_pathpos;
                        self.components[0].component = scheme[..pathpos].to_string();
                    }
                }
                // otherwise should be domain only
            }
        }

        if self.components.last().is_some_and(|c| !c.b_dir) {
            self.components.pop();
        }
        self.components.extend(url.components.iter().cloned());
        self
    }

    /// Resolves this [`Url`] into a single URI string using `index` and an optional
    /// [`UrlContextualizer`] (`BaseRepresentation::contextualize`).
    pub fn to_string_with(&self, index: usize, rep: Option<&dyn UrlContextualizer>) -> String {
        let mut ret = String::new();

        for comp in &self.components {
            let part = match rep {
                Some(r) => r.contextualize(index, &comp.component, comp.templ.as_ref()),
                None => comp.component.clone(),
            };

            if ret.is_empty() {
                ret = part;
            } else {
                let fixed = vlc_uri_fixup(&part);
                if let Some(resolved) = vlc_uri_resolve(&ret, &fixed) {
                    ret = resolved;
                }
            }
        }

        ret
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string_with(0, None))
    }
}

impl From<Component> for Url {
    fn from(comp: Component) -> Self {
        Self::from_component(comp)
    }
}

impl From<String> for Url {
    fn from(str_val: String) -> Self {
        Self::from_str_component(str_val)
    }
}

impl From<&str> for Url {
    fn from(str_val: &str) -> Self {
        Self::from_str_component(str_val)
    }
}

// ---------------------------------------------------------------------------
// Self-contained URI fixup & RFC 3986 resolution matching VLC's `vlc_uri_fixup`
// and `vlc_uri_resolve` (`src/text/url.c`).
// ---------------------------------------------------------------------------

#[inline]
fn is_uri_alnum(b: u8) -> bool {
    b.is_ascii_alphanumeric()
}

#[inline]
fn is_uri_safe(b: u8) -> bool {
    is_uri_alnum(b) || matches!(b, b'-' | b'.' | b'_' | b'~')
}

#[inline]
fn is_uri_subdelim(b: u8) -> bool {
    matches!(
        b,
        b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'='
    )
}

#[inline]
fn is_uri_hex(b: u8) -> bool {
    b.is_ascii_hexdigit()
}

fn uri_push_byte(out: &mut String, b: u8, extras: &[u8]) {
    if is_uri_safe(b) || is_uri_subdelim(b) || extras.contains(&b) {
        out.push(b as char);
    } else {
        const HEX: &[u8; 16] = b"0123456789ABCDEF";
        out.push('%');
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
}

/// Pure-Rust port of `vlc_uri_fixup` from `src/text/url.c`.
pub fn vlc_uri_fixup(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut encode_percent = false;

    for i in 0..bytes.len() {
        if bytes[i] == b'%' {
            let valid_hex = i + 2 < bytes.len() && is_uri_hex(bytes[i + 1]) && is_uri_hex(bytes[i + 2]);
            if !valid_hex {
                encode_percent = true;
                break;
            }
        }
    }

    let mut out = String::with_capacity(input.len());
    let mut p = 0;
    let mut absolute = false;
    let mut encode_brackets = true;

    while p < bytes.len() && (is_uri_alnum(bytes[p]) || matches!(bytes[p], b'+' | b'-' | b'.')) {
        out.push(bytes[p] as char);
        p += 1;
    }

    if p > 0 && p < bytes.len() && bytes[p] == b':' {
        out.push(':');
        p += 1;
        absolute = true;
        encode_brackets = false;
    }

    if (absolute || p == 0) && bytes[p..].starts_with(b"//") {
        out.push_str("//");
        p += 2;
        encode_brackets = true;
        let auth_extras: &[u8] = if encode_percent { b":[]@" } else { b"%:[]@" };

        while p < bytes.len() && !matches!(bytes[p], b'/' | b'?' | b'#') {
            uri_push_byte(&mut out, bytes[p], auth_extras);
            p += 1;
        }
    }

    let path_extras: &[u8] = match (encode_brackets, encode_percent) {
        (true, false) => b"%/?#@",
        (true, true) => b"/?#@",
        (false, false) => b"%:/?#[]@",
        (false, true) => b":/?#[]@",
    };

    while p < bytes.len() {
        uri_push_byte(&mut out, bytes[p], path_extras);
        p += 1;
    }

    out
}

#[derive(Debug, Clone, Default)]
struct ParsedUri<'a> {
    scheme: Option<&'a str>,
    authority: Option<&'a str>,
    path: Option<&'a str>,
    query: Option<&'a str>,
    fragment: Option<&'a str>,
}

fn parse_uri(s: &str) -> ParsedUri<'_> {
    let bytes = s.as_bytes();
    let mut p = 0;
    let mut scheme = None;

    while p < bytes.len() && (is_uri_alnum(bytes[p]) || matches!(bytes[p], b'+' | b'-' | b'.')) {
        p += 1;
    }

    let mut cur = s;
    if p > 0 && p < bytes.len() && bytes[p] == b':' {
        scheme = Some(&s[..p]);
        cur = &s[p + 1..];
    }

    let mut fragment = None;
    if let Some(hash_idx) = cur.find('#') {
        fragment = Some(&cur[hash_idx + 1..]);
        cur = &cur[..hash_idx];
    }

    let mut query = None;
    if let Some(q_idx) = cur.find('?') {
        query = Some(&cur[q_idx + 1..]);
        cur = &cur[..q_idx];
    }

    let (authority, path) = if let Some(rest) = cur.strip_prefix("//") {
        if let Some(slash_idx) = rest.find('/') {
            (Some(&rest[..slash_idx]), Some(&rest[slash_idx..]))
        } else {
            (Some(rest), None)
        }
    } else if cur.is_empty() {
        (None, None)
    } else {
        (None, Some(cur))
    };

    ParsedUri {
        scheme,
        authority,
        path,
        query,
        fragment,
    }
}

fn merge_paths(base_path: Option<&str>, ref_path: &str) -> String {
    match base_path {
        None => format!("/{ref_path}"),
        Some(base) => match base.rfind('/') {
            Some(idx) => format!("{}{ref_path}", &base[..=idx]),
            None => ref_path.to_string(),
        },
    }
}

fn remove_dot_segments(path: &str) -> String {
    let mut input = path.to_string();
    let mut output = String::with_capacity(path.len());

    while !input.is_empty() {
        if let Some(rest) = input.strip_prefix("../") {
            input = rest.to_string();
        } else if let Some(rest) = input.strip_prefix("./") {
            input = rest.to_string();
        } else if let Some(rest) = input.strip_prefix("/./") {
            input = format!("/{rest}");
        } else if input == "/." {
            input = "/".to_string();
        } else if let Some(rest) = input.strip_prefix("/../") {
            input = format!("/{rest}");
            if let Some(idx) = output.rfind('/') {
                output.truncate(idx);
            } else {
                output.clear();
            }
        } else if input == "/.." {
            input = "/".to_string();
            if let Some(idx) = output.rfind('/') {
                output.truncate(idx);
            } else {
                output.clear();
            }
        } else if input == "." || input == ".." {
            input.clear();
        } else {
            let search_from = usize::from(input.starts_with('/'));
            let seg_end = match input[search_from..].find('/') {
                Some(idx) => search_from + idx,
                None => input.len(),
            };
            output.push_str(&input[..seg_end]);
            input.drain(..seg_end);
        }
    }

    output
}

/// Pure-Rust port of `vlc_uri_resolve` (RFC 3986 §5.2) from `src/text/url.c`.
pub fn vlc_uri_resolve(base: &str, reference: &str) -> Option<String> {
    let rel = parse_uri(reference);
    if rel.scheme.is_some() {
        return Some(reference.to_string());
    }

    let base_uri = parse_uri(base);
    let tgt_scheme = base_uri.scheme;
    let tgt_authority;
    let mut tgt_path: Option<String>;
    let tgt_query;
    let tgt_fragment = rel.fragment;

    if rel.authority.is_some() {
        tgt_authority = rel.authority;
        tgt_path = rel.path.map(str::to_string);
        tgt_query = rel.query;
    } else {
        tgt_authority = base_uri.authority;
        match rel.path {
            None | Some("") => {
                tgt_path = base_uri.path.map(str::to_string);
                tgt_query = rel.query.or(base_uri.query);
            }
            Some(rel_path) if rel_path.starts_with('/') => {
                tgt_path = Some(rel_path.to_string());
                tgt_query = rel.query;
            }
            Some(rel_path) => {
                tgt_path = Some(merge_paths(base_uri.path, rel_path));
                tgt_query = rel.query;
            }
        }
    }

    if let Some(ref p) = tgt_path {
        tgt_path = Some(remove_dot_segments(p));
    }

    let mut out = String::new();
    if let Some(s) = tgt_scheme {
        out.push_str(s);
        out.push(':');
    }
    if let Some(a) = tgt_authority {
        out.push_str("//");
        out.push_str(a);
    }
    if let Some(p) = tgt_path {
        out.push_str(&p);
    }
    if let Some(q) = tgt_query {
        out.push('?');
        out.push_str(q);
    }
    if let Some(f) = tgt_fragment {
        out.push('#');
        out.push_str(f);
    }

    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockRep;

    impl UrlContextualizer for MockRep {
        fn contextualize(
            &self,
            index: usize,
            component: &str,
            templ: Option<&SegmentTemplateHandle>,
        ) -> String {
            let suffix = templ
                .and_then(|t| t.downcast_ref::<&'static str>())
                .copied()
                .unwrap_or("");
            component
                .replace("$Number$", &index.to_string())
                .replace("$Ext$", suffix)
        }
    }

    #[test]
    fn component_flags_and_scheme_detection() {
        let base = Url::from_str_component("https://cdn.example.com/live/stream/");
        assert!(base.has_scheme());
        assert!(!base.is_empty());
        assert!(base.components()[0].is_dir());
        assert!(!base.components()[0].is_absolute());

        let abs = Component::new("/root/init.mp4");
        assert!(!abs.is_scheme());
        assert!(!abs.is_dir());
        assert!(abs.is_absolute());

        let empty = Url::new();
        assert!(empty.is_empty());
        assert!(!empty.has_scheme());
    }

    #[test]
    fn append_replaces_non_dir_and_resolves_relative_paths() {
        let mut url = Url::from_str_component("https://cdn.example.com/vod/");
        url.append_component(Component::new("manifest.mpd"));
        url.append_component(Component::new("sub/"));
        url.append_component(Component::new("segment 1.m4s"));
        assert_eq!(
            url.to_string(),
            "https://cdn.example.com/vod/sub/segment%201.m4s"
        );

        let mut dir_url = Url::from_str_component("https://cdn.example.com/vod/");
        dir_url.append_component(Component::new("sub/"));
        dir_url.append_component(Component::new("../seg.m4s"));
        assert_eq!(dir_url.to_string(), "https://cdn.example.com/vod/seg.m4s");
    }

    #[test]
    fn append_url_with_absolute_path_strips_base_path() {
        let mut base = Url::from_str_component("http://example.com/a/b/");
        let abs = Url::from_str_component("/media/chunk.ts");
        base.append(&abs);
        assert_eq!(base.to_string(), "http://example.com/media/chunk.ts");
    }

    #[test]
    fn to_string_with_representation_contextualizes_templates() {
        let templ = SegmentTemplateHandle::new("m4s");
        let mut url = Url::from_str_component("https://example.com/dash/");
        url.append_component(Component::with_template("seg_$Number$.$Ext$", Some(templ)));

        let rep = MockRep;
        assert_eq!(
            url.to_string_with(42, Some(&rep)),
            "https://example.com/dash/seg_42.m4s"
        );
    }
}
