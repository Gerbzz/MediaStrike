//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/BasePlaylist.cpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/playlist/BasePlaylist.cpp` (and `BasePlaylist.hpp`)
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Copyright (C) 2015 - 2020 VideoLabs, VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Default minimum playlist update period (`VLC_TICK_FROM_SEC(2)` in upstream).
pub const DEFAULT_MIN_UPDATE_PERIOD: VlcTick = vlc_tick_from_sec(2);

/// Attribute node types from upstream `adaptive::playlist::AbstractAttr::Type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AttrType {
    #[default]
    None,
    Playlist,
    SegmentInformation,
    SegmentList,
    SegmentBase,
    SegmentTemplate,
    Timescale,
    Timeline,
    Duration,
    StartNumber,
    AvailabilityTimeOffset,
    AvailabilityTimeComplete,
}

/// Canonical URL interface mirroring `adaptive::playlist::ICanonicalUrl`.
pub trait CanonicalUrl {
    /// Returns the resolved base URL segment for this node.
    fn get_url_segment(&self) -> Url;
}

/// Single component of an adaptive playlist `Url` (`Url::Component`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UrlComponent {
    component: String,
    b_scheme: bool,
    b_dir: bool,
    b_absolute: bool,
}

impl UrlComponent {
    /// Creates a URL component and classifies scheme, directory, and absolute flags.
    pub fn new(component: impl Into<String>) -> Self {
        let component = component.into();
        let (b_scheme, b_dir, b_absolute) = if component.is_empty() {
            (false, false, false)
        } else {
            let b_dir = component.ends_with('/');
            let b_absolute = component.starts_with('/');
            let b_scheme = match (component.find("://"), component.find('/')) {
                (Some(scheme_sep), Some(first_slash)) => scheme_sep + 1 == first_slash,
                _ => false,
            };
            (b_scheme, b_dir, b_absolute)
        };

        Self {
            component,
            b_scheme,
            b_dir,
            b_absolute,
        }
    }

    /// Returns the raw string slice of this component.
    pub fn as_str(&self) -> &str {
        &self.component
    }

    /// Returns whether this component contains a URL scheme prefix.
    pub fn has_scheme(&self) -> bool {
        self.b_scheme
    }

    /// Returns whether this component ends with `/`.
    pub fn is_dir(&self) -> bool {
        self.b_dir
    }

    /// Returns whether this component starts with `/`.
    pub fn is_absolute(&self) -> bool {
        self.b_absolute
    }
}

/// Hierarchical URL builder mirroring `adaptive::playlist::Url`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Url {
    components: Vec<UrlComponent>,
}

impl Url {
    /// Creates an empty `Url`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a `Url` from a single component.
    pub fn from_component(comp: UrlComponent) -> Self {
        let mut url = Self::new();
        url.prepend_component(comp);
        url
    }

    /// Creates a `Url` from a raw string.
    pub fn from_str_value(raw: impl Into<String>) -> Self {
        Self::from_component(UrlComponent::new(raw))
    }

    /// Returns `true` if the leading component has a URI scheme (e.g., `https://`).
    pub fn has_scheme(&self) -> bool {
        self.components.first().is_some_and(|c| c.b_scheme)
    }

    /// Returns `true` if this `Url` contains no components.
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    /// Returns the underlying URL components.
    pub fn components(&self) -> &[UrlComponent] {
        &self.components
    }

    /// Prepends a single component to the front of this `Url`.
    pub fn prepend_component(&mut self, comp: UrlComponent) -> &mut Self {
        self.components.insert(0, comp);
        self
    }

    /// Prepends all components of `other` to the front of this `Url`.
    pub fn prepend_url(&mut self, other: Url) -> &mut Self {
        let mut combined = other.components;
        combined.append(&mut self.components);
        self.components = combined;
        self
    }

    /// Appends a single component, replacing a non-directory trailing leaf if present.
    pub fn append_component(&mut self, comp: UrlComponent) -> &mut Self {
        if self.components.last().is_some_and(|c| !c.b_dir) {
            self.components.pop();
        }
        self.components.push(comp);
        self
    }

    /// Appends another `Url`, handling root-relative components over a schemed base.
    pub fn append_url(&mut self, other: Url) -> &mut Self {
        let first_is_absolute = other.components.first().is_some_and(|c| c.b_absolute);
        let self_has_scheme = self.components.first().is_some_and(|c| c.b_scheme);
        if first_is_absolute && self_has_scheme {
            while self.components.len() > 1 {
                self.components.pop();
            }
            if let Some(front) = self.components.first_mut() {
                if let Some(scheme_pos) = front.component.find("://") {
                    if let Some(rel_slash) = front.component[scheme_pos + 3..].find('/') {
                        let path_pos = scheme_pos + 3 + rel_slash;
                        front.component.truncate(path_pos);
                        front.b_dir = false;
                    }
                }
            }
        }

        if self.components.last().is_some_and(|c| !c.b_dir) {
            self.components.pop();
        }
        self.components.extend(other.components);
        self
    }

    /// Resolves all components sequentially into a single URI string.
    pub fn to_string_resolved(&self) -> String {
        let mut ret = String::new();
        for comp in &self.components {
            if ret.is_empty() {
                ret = comp.component.clone();
            } else {
                ret = resolve_uri(&ret, &comp.component);
            }
        }
        ret
    }
}

impl std::fmt::Display for Url {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_string_resolved())
    }
}

/// Minimal RFC 3986 relative URI resolution helper matching `vlc_uri_resolve`.
fn resolve_uri(base: &str, reference: &str) -> String {
    if reference.is_empty() {
        return base.to_owned();
    }
    if let (Some(scheme_sep), Some(first_slash)) = (reference.find("://"), reference.find('/')) {
        if scheme_sep + 1 == first_slash {
            return reference.to_owned();
        }
    }

    let (base_prefix, base_path) = split_scheme_authority(base);
    if reference.starts_with('/') {
        let normalized = normalize_dot_segments(reference);
        return format!("{base_prefix}{normalized}");
    }

    let dir_part = match base_path.rfind('/') {
        Some(idx) => &base_path[..=idx],
        None => "/",
    };
    let merged = format!("{dir_part}{reference}");
    let normalized = normalize_dot_segments(&merged);
    format!("{base_prefix}{normalized}")
}

fn split_scheme_authority(uri: &str) -> (&str, &str) {
    if let Some(scheme_pos) = uri.find("://") {
        let after_scheme = scheme_pos + 3;
        if let Some(rel_slash) = uri[after_scheme..].find('/') {
            let split_idx = after_scheme + rel_slash;
            return (&uri[..split_idx], &uri[split_idx..]);
        }
        return (uri, "/");
    }
    ("", uri)
}

fn normalize_dot_segments(path: &str) -> String {
    let leading_slash = path.starts_with('/');
    let trailing_slash = path.ends_with('/') && path.len() > 1;
    let mut stack: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            s => stack.push(s),
        }
    }
    let mut out = String::new();
    if leading_slash {
        out.push('/');
    }
    out.push_str(&stack.join("/"));
    if trailing_slash && !out.ends_with('/') {
        out.push('/');
    }
    out
}

/// Period node contained within a `BasePlaylist` (mirrors `adaptive::playlist::BasePeriod`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BasePeriod {
    pub id: String,
    pub duration: VlcTick,
    pub start_time: VlcTick,
    parent_node: Option<AttrType>,
    adaptation_set_count: usize,
}

impl Default for BasePeriod {
    fn default() -> Self {
        Self::new("")
    }
}

impl BasePeriod {
    /// Creates a new period with an optional identifier.
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            duration: 0,
            start_time: 0,
            parent_node: None,
            adaptation_set_count: 0,
        }
    }

    /// Sets the parent attribute node type (called by `BasePlaylist::add_period`).
    pub fn set_parent_node(&mut self, parent: AttrType) {
        self.parent_node = Some(parent);
    }

    /// Returns the parent attribute node type, if attached.
    pub fn parent_node(&self) -> Option<AttrType> {
        self.parent_node
    }

    /// Returns the period start timestamp in VLC ticks.
    pub fn get_period_start(&self) -> VlcTick {
        self.start_time
    }

    /// Returns the period duration in VLC ticks.
    pub fn get_period_duration(&self) -> VlcTick {
        self.duration
    }

    /// Sets the tracked adaptation set count for debugging/inspection.
    pub fn set_adaptation_set_count(&mut self, count: usize) {
        self.adaptation_set_count = count;
    }

    /// Updates this period's dynamic fields from a refreshed period snapshot.
    pub fn update_with(&mut self, updated: &BasePeriod) {
        self.duration = updated.duration;
        self.start_time = updated.start_time;
        if updated.adaptation_set_count > 0 {
            self.adaptation_set_count = updated.adaptation_set_count;
        }
    }

    /// Formats a debug description line matching `BasePeriod::debug`.
    pub fn debug(&self, object_id: Option<usize>, indent: usize) -> String {
        let pad = " ".repeat(indent);
        match object_id {
            Some(obj) => format!(
                "{pad}Period[obj={obj}, id={:?}, start={}, duration={}, sets={}]",
                self.id, self.start_time, self.duration, self.adaptation_set_count
            ),
            None => format!(
                "{pad}Period[id={:?}, start={}, duration={}, sets={}]",
                self.id, self.start_time, self.duration, self.adaptation_set_count
            ),
        }
    }
}

/// Base adaptive streaming playlist (DASH / HLS / Smooth) ported from
/// `adaptive::playlist::BasePlaylist`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BasePlaylist {
    pub duration: VlcTick,
    pub playback_start: i64,
    pub availability_end_time: VlcTick,
    pub availability_start_time: VlcTick,
    pub min_update_period: VlcTick,
    pub max_segment_duration: VlcTick,
    pub time_shift_buffer_depth: VlcTick,
    pub suggested_presentation_delay: VlcTick,
    pub presentation_start_offset: VlcTick,

    node_type: AttrType,
    p_object: Option<usize>,
    periods: Vec<BasePeriod>,
    base_urls: Vec<String>,
    playlist_url: String,
    playlist_type: String,
    min_buffer_time: VlcTick,
    max_buffer_time: VlcTick,
    b_needs_updates: bool,
}

impl Default for BasePlaylist {
    fn default() -> Self {
        Self::new(None)
    }
}

impl BasePlaylist {
    /// Constructs a new `BasePlaylist` bound to an optional VLC object handle ID.
    pub fn new(p_object: Option<usize>) -> Self {
        Self {
            duration: 0,
            playback_start: 0,
            availability_end_time: 0,
            availability_start_time: 0,
            min_update_period: DEFAULT_MIN_UPDATE_PERIOD,
            max_segment_duration: 0,
            time_shift_buffer_depth: 0,
            suggested_presentation_delay: 0,
            presentation_start_offset: 0,
            node_type: AttrType::Playlist,
            p_object,
            periods: Vec::new(),
            base_urls: Vec::new(),
            playlist_url: String::new(),
            playlist_type: String::new(),
            min_buffer_time: 0,
            max_buffer_time: 0,
            b_needs_updates: true,
        }
    }

    /// Returns the attribute node type (`AttrType::Playlist`).
    pub fn node_type(&self) -> AttrType {
        self.node_type
    }

    /// Returns the slice of periods owned by this playlist.
    pub fn get_periods(&self) -> &[BasePeriod] {
        &self.periods
    }

    /// Returns a mutable slice of periods owned by this playlist.
    pub fn get_periods_mut(&mut self) -> &mut [BasePeriod] {
        &mut self.periods
    }

    /// Appends a base URL entry to the playlist.
    pub fn add_base_url(&mut self, url: impl Into<String>) {
        self.base_urls.push(url.into());
    }

    /// Returns all registered base URLs.
    pub fn base_urls(&self) -> &[String] {
        &self.base_urls
    }

    /// Sets the source URL of the playlist manifest itself.
    pub fn set_playlist_url(&mut self, url: impl Into<String>) {
        self.playlist_url = url.into();
    }

    /// Returns the manifest playlist URL.
    pub fn playlist_url(&self) -> &str {
        &self.playlist_url
    }

    /// Attaches a period to this playlist and sets its parent node to `AttrType::Playlist`.
    pub fn add_period(&mut self, mut period: BasePeriod) {
        period.set_parent_node(self.node_type);
        self.periods.push(period);
    }

    /// Returns `true` if this playlist is a live presentation (base implementation: `false`).
    pub fn is_live(&self) -> bool {
        false
    }

    /// Returns `true` if this playlist uses low-latency delivery (base implementation: `false`).
    pub fn is_low_latency(&self) -> bool {
        false
    }

    /// Sets the playlist presentation type string (e.g., `"static"` or `"dynamic"`).
    pub fn set_type(&mut self, playlist_type: impl Into<String>) {
        self.playlist_type = playlist_type.into();
    }

    /// Returns the playlist presentation type string.
    pub fn playlist_type(&self) -> &str {
        &self.playlist_type
    }

    /// Sets the minimum buffering duration in VLC ticks.
    pub fn set_min_buffering(&mut self, min: VlcTick) {
        self.min_buffer_time = min;
    }

    /// Sets the maximum buffering duration in VLC ticks.
    pub fn set_max_buffering(&mut self, max: VlcTick) {
        self.max_buffer_time = max;
    }

    /// Returns the minimum buffering duration in VLC ticks.
    pub fn get_min_buffering(&self) -> VlcTick {
        self.min_buffer_time
    }

    /// Returns the maximum buffering duration in VLC ticks.
    pub fn get_max_buffering(&self) -> VlcTick {
        self.max_buffer_time
    }

    /// Computes the canonical URL segment from `base_urls[0]` and `playlist_url`.
    pub fn get_url_segment(&self) -> Url {
        let mut ret = Url::new();

        if let Some(first_base) = self.base_urls.first() {
            ret = Url::from_str_value(first_base.clone());
        }

        if !ret.has_scheme() && !self.playlist_url.is_empty() {
            ret.prepend_url(Url::from_str_value(self.playlist_url.clone()));
        }

        ret
    }

    /// Returns the associated VLC object handle identifier, if any.
    pub fn get_vlc_object(&self) -> Option<usize> {
        self.p_object
    }

    /// Returns the first period in the playlist, or `None` if empty.
    pub fn get_first_period(&self) -> Option<&BasePeriod> {
        self.periods.first()
    }

    /// Returns the period immediately following `period` (matched by reference identity).
    pub fn get_next_period(&self, period: &BasePeriod) -> Option<&BasePeriod> {
        for i in 0..self.periods.len() {
            if std::ptr::eq(&self.periods[i], period) && (i + 1) < self.periods.len() {
                return Some(&self.periods[i + 1]);
            }
        }
        None
    }

    /// Returns whether the playlist requires periodic manifest updates.
    pub fn needs_updates(&self) -> bool {
        self.b_needs_updates
    }

    /// Updates whether the playlist requires periodic manifest updates.
    pub fn set_needs_updates(&mut self, needs_updates: bool) {
        self.b_needs_updates = needs_updates;
    }

    /// Merges dynamic playlist updates (`availability_end_time` and pairwise period updates).
    pub fn update_with(&mut self, updated_playlist: &BasePlaylist) {
        self.availability_end_time = updated_playlist.availability_end_time;

        for (dst, src) in self.periods.iter_mut().zip(updated_playlist.periods.iter()) {
            dst.update_with(src);
        }
    }

    /// Collects debug lines for all periods in the playlist (mirrors `BasePlaylist::debug`).
    pub fn debug(&self) -> Vec<String> {
        self.periods
            .iter()
            .map(|period| period.debug(self.p_object, 0))
            .collect()
    }
}

impl CanonicalUrl for BasePlaylist {
    fn get_url_segment(&self) -> Url {
        BasePlaylist::get_url_segment(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_buffering_bounds() {
        let mut pl = BasePlaylist::new(Some(42));
        assert_eq!(pl.node_type(), AttrType::Playlist);
        assert_eq!(pl.get_vlc_object(), Some(42));
        assert_eq!(pl.min_update_period, vlc_tick_from_sec(2));
        assert_eq!(pl.duration, 0);
        assert!(pl.needs_updates());
        assert!(!pl.is_live());
        assert!(!pl.is_low_latency());

        pl.set_min_buffering(vlc_tick_from_ms(1500));
        pl.set_max_buffering(vlc_tick_from_sec(10));
        pl.set_type("static");
        assert_eq!(pl.get_min_buffering(), 1_500_000);
        assert_eq!(pl.get_max_buffering(), 10_000_000);
        assert_eq!(pl.playlist_type(), "static");
    }

    #[test]
    fn url_segment_resolution_with_and_without_scheme() {
        let mut rel_pl = BasePlaylist::new(None);
        rel_pl.set_playlist_url("https://cdn.example.com/live/stream.mpd");
        rel_pl.add_base_url("video/1080p/");
        let seg_rel = CanonicalUrl::get_url_segment(&rel_pl);
        assert!(seg_rel.has_scheme());
        assert_eq!(
            seg_rel.to_string(),
            "https://cdn.example.com/live/video/1080p/"
        );

        let mut abs_pl = BasePlaylist::new(None);
        abs_pl.set_playlist_url("https://cdn.example.com/live/stream.mpd");
        abs_pl.add_base_url("https://media.example.org/segments/");
        let seg_abs = abs_pl.get_url_segment();
        assert!(seg_abs.has_scheme());
        assert_eq!(seg_abs.components().len(), 1);
        assert_eq!(seg_abs.to_string(), "https://media.example.org/segments/");
    }

    #[test]
    fn period_traversal_and_update_with() {
        let mut pl = BasePlaylist::new(Some(7));
        assert!(pl.get_first_period().is_none());

        let mut p1 = BasePeriod::new("p1");
        p1.duration = vlc_tick_from_sec(30);
        let mut p2 = BasePeriod::new("p2");
        p2.start_time = vlc_tick_from_sec(30);
        p2.duration = vlc_tick_from_sec(45);

        pl.add_period(p1);
        pl.add_period(p2);

        let first = pl.get_first_period().expect("first period exists");
        assert_eq!(first.id, "p1");
        assert_eq!(first.parent_node(), Some(AttrType::Playlist));

        let second = pl.get_next_period(first).expect("second period exists");
        assert_eq!(second.id, "p2");
        assert!(pl.get_next_period(second).is_none());

        let mut updated = BasePlaylist::new(Some(7));
        updated.availability_end_time = vlc_tick_from_sec(120);
        let mut up1 = BasePeriod::new("p1");
        up1.duration = vlc_tick_from_sec(60);
        updated.add_period(up1);

        pl.update_with(&updated);
        assert_eq!(pl.availability_end_time, vlc_tick_from_sec(120));
        assert_eq!(pl.get_periods()[0].duration, vlc_tick_from_sec(60));
        assert_eq!(pl.get_periods()[1].duration, vlc_tick_from_sec(45));
        assert_eq!(pl.debug().len(), 2);
    }
}
