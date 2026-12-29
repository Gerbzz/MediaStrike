//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/Url.hpp`.
//!
//! Copyright (C) 2014 - VideoLAN and VLC Authors
//!
//! Upstream license: GNU Lesser General Public License (LGPL-2.1-or-later) /
//! GNU General Public License (GPL-2.0-or-later).

use std::fmt;

use crate::prelude::*;

/// Forward-declared template metadata associated with a [`UrlComponent`]
/// (mirrors `adaptive::playlist::SegmentTemplate`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SegmentTemplate {
    pub identifier: String,
    pub media: Option<String>,
    pub timescale: Option<u64>,
    pub start_number: Option<u64>,
}

impl SegmentTemplate {
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            media: None,
            timescale: None,
            start_number: None,
        }
    }
}

/// Representation context capable of expanding templated URL components
/// (mirrors `adaptive::playlist::BaseRepresentation`).
pub trait BaseRepresentation {
    fn contextualize(
        &self,
        index: usize,
        component: &str,
        templ: Option<&SegmentTemplate>,
    ) -> String;
}

/// A single component inside an adaptive playlist [`Url`]
/// (mirrors `adaptive::playlist::Url::Component`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UrlComponent {
    component: String,
    templ: Option<SegmentTemplate>,
    b_scheme: bool,
    b_dir: bool,
    b_absolute: bool,
}

impl UrlComponent {
    /// Creates a new [`UrlComponent`] and classifies scheme, directory, and
    /// leading-slash root-relative flags.
    pub fn new(component: impl Into<String>, templ: Option<SegmentTemplate>) -> Self {
        let component = component.into();
        let mut b_scheme = false;
        let mut b_dir = false;
        let mut b_absolute = false;

        if !component.is_empty() {
            b_dir = component.ends_with('/');
            if let Some(scheme_pos) = component.find("://") {
                b_scheme = scheme_pos > 0 && !component[..scheme_pos].contains('/');
            }
            b_absolute = component.starts_with('/');
        }

        Self {
            component,
            templ,
            b_scheme,
            b_dir,
            b_absolute,
        }
    }

    pub fn from_str_component(component: impl Into<String>) -> Self {
        Self::new(component, None)
    }

    pub fn as_str(&self) -> &str {
        &self.component
    }

    pub fn template(&self) -> Option<&SegmentTemplate> {
        self.templ.as_ref()
    }

    pub fn has_scheme(&self) -> bool {
        self.b_scheme
    }

    pub fn is_dir(&self) -> bool {
        self.b_dir
    }

    pub fn is_absolute(&self) -> bool {
        self.b_absolute
    }
}

impl From<&str> for UrlComponent {
    fn from(value: &str) -> Self {
        Self::new(value, None)
    }
}

impl From<String> for UrlComponent {
    fn from(value: String) -> Self {
        Self::new(value, None)
    }
}

/// Composable adaptive streaming URL built from ordered [`UrlComponent`]s
/// (mirrors `adaptive::playlist::Url`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Url {
    components: Vec<UrlComponent>,
}

/// Type alias matching the nested C++ name `Url::Component`.
pub type Component = UrlComponent;

impl Url {
    pub fn new() -> Self {
        Self {
            components: Vec::new(),
        }
    }

    pub fn from_component(comp: UrlComponent) -> Self {
        let mut url = Self::new();
        url.prepend(comp);
        url
    }

    pub fn from_string(s: impl Into<String>) -> Self {
        let mut url = Self::new();
        url.prepend(UrlComponent::new(s, None));
        url
    }

    pub fn has_scheme(&self) -> bool {
        self.components.first().is_some_and(|c| c.b_scheme)
    }

    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    pub fn components(&self) -> &[UrlComponent] {
        &self.components
    }

    pub fn prepend(&mut self, comp: UrlComponent) -> &mut Self {
        self.components.insert(0, comp);
        self
    }

    pub fn append(&mut self, comp: UrlComponent) -> &mut Self {
        if let Some(last) = self.components.last() {
            if !last.b_dir {
                self.components.pop();
            }
        }
        self.components.push(comp);
        self
    }

    pub fn prepend_url(&mut self, url: &Url) -> &mut Self {
        self.components.splice(0..0, url.components.iter().cloned());
        self
    }

    pub fn append_url(&mut self, url: &Url) -> &mut Self {
        let mut stripped_to_authority = false;

        if let (Some(self_first), Some(other_first)) =
            (self.components.first(), url.components.first())
        {
            if other_first.b_absolute && self_first.b_scheme {
                self.components.truncate(1);
                if let Some(front) = self.components.first_mut() {
                    if let Some(scheme_pos) = front.component.find("://") {
                        if let Some(rel_path_pos) = front.component[scheme_pos + 3..].find('/') {
                            front.component.truncate(scheme_pos + 3 + rel_path_pos);
                        }
                    }
                    front.b_dir = true;
                    stripped_to_authority = true;
                }
            }
        }

        if !stripped_to_authority {
            if let Some(last) = self.components.last() {
                if !last.b_dir {
                    self.components.pop();
                }
            }
        }

        self.components.extend(url.components.iter().cloned());
        self
    }

    pub fn to_string_with(&self, index: usize, rep: Option<&dyn BaseRepresentation>) -> String {
        let mut ret = String::new();

        for comp in &self.components {
            let part = match rep {
                Some(r) => r.contextualize(index, &comp.component, comp.templ.as_ref()),
                None => comp.component.clone(),
            };

            if ret.is_empty() {
                ret = part;
            } else {
                let fixed = uri_fixup(&part);
                ret = uri_resolve(&ret, &fixed);
            }
        }

        ret
    }

    pub fn to_uri_string(&self) -> String {
        self.to_string_with(0, None)
    }

    /// Validates and resolves this URL, returning [`VlcError::InvalidArg`] if empty.
    pub fn resolve_checked(&self, index: usize, rep: Option<&dyn BaseRepresentation>) -> VlcResult<String> {
        if self.is_empty() {
            return Err(VlcError::InvalidArg("empty adaptive URL".to_string()));
        }
        Ok(self.to_string_with(index, rep))
    }
}

impl fmt::Display for Url {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string_with(0, None))
    }
}

impl From<UrlComponent> for Url {
    fn from(value: UrlComponent) -> Self {
        Self::from_component(value)
    }
}

impl From<&str> for Url {
    fn from(value: &str) -> Self {
        Self::from_string(value)
    }
}

impl From<String> for Url {
    fn from(value: String) -> Self {
        Self::from_string(value)
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
struct UriParts<'a> {
    scheme: Option<&'a str>,
    authority: Option<&'a str>,
    path: &'a str,
    query: Option<&'a str>,
    fragment: Option<&'a str>,
}

fn is_valid_scheme(s: &str) -> bool {
    let mut bytes = s.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}

fn parse_uri_parts(input: &str) -> UriParts<'_> {
    let (rest, fragment) = match input.find('#') {
        Some(pos) => (&input[..pos], Some(&input[pos + 1..])),
        None => (input, None),
    };

    let (rest, query) = match rest.find('?') {
        Some(pos) => (&rest[..pos], Some(&rest[pos + 1..])),
        None => (rest, None),
    };

    let (scheme, rest) = match rest.find(':') {
        Some(colon_pos) => {
            let before_slash = rest[..colon_pos].find('/').is_none();
            let candidate = &rest[..colon_pos];
            if before_slash && is_valid_scheme(candidate) {
                (Some(candidate), &rest[colon_pos + 1..])
            } else {
                (None, rest)
            }
        }
        None => (None, rest),
    };

    let (authority, path) = if let Some(after_slashes) = rest.strip_prefix("//") {
        match after_slashes.find('/') {
            Some(slash_pos) => (Some(&after_slashes[..slash_pos]), &after_slashes[slash_pos..]),
            None => (Some(after_slashes), ""),
        }
    } else {
        (None, rest)
    };

    UriParts {
        scheme,
        authority,
        path,
        query,
        fragment,
    }
}

fn pop_last_segment(output: &mut String) {
    if let Some(pos) = output.rfind('/') {
        output.truncate(pos);
    } else {
        output.clear();
    }
}

fn remove_dot_segments(path: &str) -> String {
    let mut input = path;
    let mut output = String::with_capacity(path.len());

    while !input.is_empty() {
        if let Some(rest) = input.strip_prefix("../") {
            input = rest;
        } else if let Some(rest) = input.strip_prefix("./") {
            input = rest;
        } else if input.starts_with("/./") {
            input = &input[2..];
        } else if input == "/." {
            input = "/";
        } else if input.starts_with("/../") {
            pop_last_segment(&mut output);
            input = &input[3..];
        } else if input == "/.." {
            pop_last_segment(&mut output);
            input = "/";
        } else if input == "." || input == ".." {
            input = "";
        } else {
            let next_slash = if let Some(rest) = input.strip_prefix('/') {
                rest.find('/').map(|i| i + 1)
            } else {
                input.find('/')
            };
            match next_slash {
                Some(pos) => {
                    output.push_str(&input[..pos]);
                    input = &input[pos..];
                }
                None => {
                    output.push_str(input);
                    input = "";
                }
            }
        }
    }

    output
}

fn merge_paths(base_has_authority: bool, base_path: &str, rel_path: &str) -> String {
    if base_has_authority && base_path.is_empty() {
        format!("/{rel_path}")
    } else if let Some(pos) = base_path.rfind('/') {
        format!("{}{}", &base_path[..=pos], rel_path)
    } else {
        rel_path.to_string()
    }
}

/// Pure-Rust RFC 3986 Section 5.2 relative URI reference resolution
/// (mirrors `vlc_uri_resolve`).
fn uri_resolve(base: &str, reference: &str) -> String {
    let b = parse_uri_parts(base);
    let r = parse_uri_parts(reference);

    let (t_scheme, t_authority, t_path, t_query) = if r.scheme.is_some() {
        (
            r.scheme,
            r.authority,
            remove_dot_segments(r.path),
            r.query,
        )
    } else if r.authority.is_some() {
        (
            b.scheme,
            r.authority,
            remove_dot_segments(r.path),
            r.query,
        )
    } else if r.path.is_empty() {
        (
            b.scheme,
            b.authority,
            b.path.to_string(),
            if r.query.is_some() { r.query } else { b.query },
        )
    } else if r.path.starts_with('/') {
        (
            b.scheme,
            b.authority,
            remove_dot_segments(r.path),
            r.query,
        )
    } else {
        let merged = merge_paths(b.authority.is_some(), b.path, r.path);
        (
            b.scheme,
            b.authority,
            remove_dot_segments(&merged),
            r.query,
        )
    };

    let mut out = String::new();
    if let Some(s) = t_scheme {
        out.push_str(s);
        out.push(':');
    }
    if let Some(a) = t_authority {
        out.push_str("//");
        out.push_str(a);
    }
    out.push_str(&t_path);
    if let Some(q) = t_query {
        out.push('?');
        out.push_str(q);
    }
    if let Some(f) = r.fragment {
        out.push('#');
        out.push_str(f);
    }
    out
}

fn is_uri_safe_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'-' | b'.'
                | b'_'
                | b'~'
                | b':'
                | b'/'
                | b'?'
                | b'#'
                | b'['
                | b']'
                | b'@'
                | b'!'
                | b'$'
                | b'&'
                | b'\''
                | b'('
                | b')'
                | b'*'
                | b'+'
                | b','
                | b';'
                | b'='
        )
}

/// Percent-encodes invalid URI characters while preserving valid URI tokens and
/// existing `%XX` escapes (mirrors `vlc_uri_fixup`).
fn uri_fixup(input: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'%'
            && i + 2 < bytes.len()
            && bytes[i + 1].is_ascii_hexdigit()
            && bytes[i + 2].is_ascii_hexdigit()
        {
            out.push('%');
            out.push(bytes[i + 1] as char);
            out.push(bytes[i + 2] as char);
            i += 3;
        } else if is_uri_safe_byte(b) {
            out.push(b as char);
            i += 1;
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
            i += 1;
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockRep {
        rep_id: &'static str,
    }

    impl BaseRepresentation for MockRep {
        fn contextualize(
            &self,
            index: usize,
            component: &str,
            templ: Option<&SegmentTemplate>,
        ) -> String {
            let mut out = component.replace("$RepresentationID$", self.rep_id);
            out = out.replace("$Number$", &index.to_string());
            if let Some(t) = templ {
                if let Some(start) = t.start_number {
                    out = out.replace("$Start$", &start.to_string());
                }
            }
            out
        }
    }

    #[test]
    fn component_classification_flags() {
        let scheme_dir = UrlComponent::from("https://cdn.example.com/live/");
        assert!(scheme_dir.has_scheme());
        assert!(scheme_dir.is_dir());
        assert!(!scheme_dir.is_absolute());

        let abs = UrlComponent::from("/v1/seg.m4s");
        assert!(!abs.has_scheme());
        assert!(!abs.is_dir());
        assert!(abs.is_absolute());

        let rel_dir = UrlComponent::from("sub/dir/");
        assert!(!rel_dir.has_scheme());
        assert!(rel_dir.is_dir());
        assert!(!rel_dir.is_absolute());
    }

    #[test]
    fn append_and_prepend_resolution_rules() {
        let mut url = Url::from("https://example.com/manifest/stream.mpd");
        assert!(url.has_scheme());
        assert!(!url.is_empty());

        // Appending a root-relative URL strips path down to authority and retains scheme.
        let abs_seg = Url::from("/media/seg1.m4s");
        url.append_url(&abs_seg);
        assert_eq!(url.to_string(), "https://example.com/media/seg1.m4s");

        // Appending a component after a non-directory component replaces that component.
        url.append(UrlComponent::from("seg2.m4s"));
        assert_eq!(url.to_string(), "https://example.com/seg2.m4s");

        // Appending after a directory component preserves the directory prefix.
        let mut dir_url = Url::from("https://example.com/media/");
        dir_url.append(UrlComponent::from("seg1.m4s"));
        dir_url.append(UrlComponent::from("seg2.m4s"));
        assert_eq!(dir_url.to_string(), "https://example.com/media/seg2.m4s");

        // Prepending a base directory resolves relative segments cleanly.
        let mut rel = Url::from("chunk 1.m4s");
        rel.prepend(UrlComponent::from("https://cdn.example.com/a/b/"));
        assert_eq!(rel.to_string(), "https://cdn.example.com/a/b/chunk%201.m4s");
    }

    #[test]
    fn dot_segment_and_template_contextualization() {
        let mut tmpl = SegmentTemplate::new("video");
        tmpl.start_number = Some(100);

        let mut url = Url::from("https://example.com/dash/hd/sub/");
        url.append(UrlComponent::new(
            "../$RepresentationID$/seg-$Number$-$Start$.m4s",
            Some(tmpl),
        ));

        let rep = MockRep { rep_id: "1080p" };
        assert_eq!(
            url.to_string_with(42, Some(&rep)),
            "https://example.com/dash/hd/1080p/seg-42-100.m4s"
        );
    }

    #[test]
    fn empty_url_handling() {
        let empty = Url::new();
        assert!(empty.is_empty());
        assert!(!empty.has_scheme());
        assert_eq!(empty.to_string(), "");
        assert!(matches!(empty.resolve_checked(0, None), Err(VlcError::InvalidArg(_))));
    }
}
