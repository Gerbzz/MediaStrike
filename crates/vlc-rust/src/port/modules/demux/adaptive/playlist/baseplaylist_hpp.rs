//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/playlist/BasePlaylist.hpp`
//! (and corresponding implementation semantics from `BasePlaylist.cpp`).
//!
//! Upstream provenance:
//! - Source: `modules/demux/adaptive/playlist/BasePlaylist.hpp`
//! - Copyright (C) 2010 - 2011 Klagenfurt University
//! - Copyright (C) 2015 - 2020 VideoLabs, VideoLAN and VLC authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Inheritable attribute kind mirroring `adaptive::playlist::AbstractAttr::Type`.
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

/// Concrete inheritable attribute value stored on an [`AttrsNode`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InheritAttr {
    Timescale(u64),
    Duration(i64),
    StartNumber(u64),
    AvailabilityTimeOffset(VlcTick),
    AvailabilityTimeComplete(bool),
}

impl InheritAttr {
    /// Returns the discriminant [`AttrType`] for this attribute.
    pub const fn attr_type(&self) -> AttrType {
        match self {
            Self::Timescale(_) => AttrType::Timescale,
            Self::Duration(_) => AttrType::Duration,
            Self::StartNumber(_) => AttrType::StartNumber,
            Self::AvailabilityTimeOffset(_) => AttrType::AvailabilityTimeOffset,
            Self::AvailabilityTimeComplete(_) => AttrType::AvailabilityTimeComplete,
        }
    }

    /// Returns whether this attribute holds a valid value according to VLC invariants.
    pub const fn is_valid(&self) -> bool {
        match *self {
            Self::Timescale(v) => v > 0,
            Self::Duration(v) => v > 0,
            Self::StartNumber(_)
            | Self::AvailabilityTimeOffset(_)
            | Self::AvailabilityTimeComplete(_) => true,
        }
    }
}

/// Node capable of holding inheritable adaptive-streaming attributes
/// (`adaptive::playlist::AttrsNode`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttrsNode {
    pub node_type: AttrType,
    pub parent_type: Option<AttrType>,
    pub props: Vec<InheritAttr>,
    pub is_canonical_root: bool,
}

impl Default for AttrsNode {
    fn default() -> Self {
        Self::new(AttrType::None)
    }
}

impl AttrsNode {
    /// Creates a new attribute node of the given [`AttrType`].
    pub fn new(node_type: AttrType) -> Self {
        Self {
            node_type,
            parent_type: None,
            props: Vec::new(),
            is_canonical_root: false,
        }
    }

    /// Appends an attribute to this node.
    pub fn add_attribute(&mut self, attr: InheritAttr) {
        self.props.push(attr);
    }

    /// Replaces any existing attribute with the same [`AttrType`], or inserts it.
    pub fn replace_attribute(&mut self, attr: InheritAttr) {
        let kind = attr.attr_type();
        if let Some(slot) = self.props.iter_mut().find(|a| a.attr_type() == kind) {
            *slot = attr;
        } else {
            self.props.push(attr);
        }
    }

    /// Looks up an attribute of `kind` directly on this node.
    pub fn get_attribute(&self, kind: AttrType) -> Option<&InheritAttr> {
        self.props.iter().find(|a| a.attr_type() == kind)
    }
}

/// Lightweight safe handle representing an upstream `vlc_object_t *` context.
#[derive(Debug, Clone, Default, Eq, PartialEq, Hash)]
pub struct VlcObjectRef {
    pub id: u64,
    pub name: String,
}

impl VlcObjectRef {
    /// Creates a new object reference handle.
    pub fn new(id: u64, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
        }
    }
}

/// Single segment/component within an adaptive [`Url`] (`adaptive::playlist::Url::Component`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct UrlComponent {
    pub component: String,
    pub has_template: bool,
    b_scheme: bool,
    b_dir: bool,
    b_absolute: bool,
}

impl UrlComponent {
    /// Builds a URL component from raw path/URI text.
    pub fn new(raw: impl Into<String>) -> Self {
        let component = raw.into();
        let b_dir = component.ends_with('/');
        let b_absolute = component.starts_with('/');
        let b_scheme = has_uri_scheme(&component);
        Self {
            component,
            has_template: false,
            b_scheme,
            b_dir,
            b_absolute,
        }
    }

    /// Returns `true` if this component begins with a URI scheme (e.g., `https://`).
    pub const fn has_scheme(&self) -> bool {
        self.b_scheme
    }

    /// Returns `true` if this component ends with `/`.
    pub const fn is_dir(&self) -> bool {
        self.b_dir
    }

    /// Returns `true` if this component starts with `/`.
    pub const fn is_absolute(&self) -> bool {
        self.b_absolute
    }
}

/// Composable adaptive-streaming URL (`adaptive::playlist::Url`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Url {
    components: Vec<UrlComponent>,
}

impl Url {
    /// Creates an empty URL.
    pub fn new() -> Self {
        Self {
            components: Vec::new(),
        }
    }

    /// Creates a URL initialized with a single string component.
    pub fn from_string(raw: impl Into<String>) -> Self {
        let s = raw.into();
        if s.is_empty() {
            Self::new()
        } else {
            Self {
                components: vec![UrlComponent::new(s)],
            }
        }
    }

    /// Returns `true` when the leading component carries a URI scheme.
    pub fn has_scheme(&self) -> bool {
        self.components.first().is_some_and(UrlComponent::has_scheme)
    }

    /// Returns `true` when no components have been added.
    pub fn is_empty(&self) -> bool {
        self.components.is_empty()
    }

    /// Prepends a single component to the front of this URL.
    pub fn prepend_component(&mut self, comp: UrlComponent) -> &mut Self {
        self.components.insert(0, comp);
        self
    }

    /// Prepends all components of `other` in front of this URL.
    pub fn prepend(&mut self, other: &Url) -> &mut Self {
        if !other.components.is_empty() {
            let mut combined = other.components.clone();
            combined.append(&mut self.components);
            self.components = combined;
        }
        self
    }

    /// Appends a single component, replacing a trailing non-directory segment.
    pub fn append_component(&mut self, comp: UrlComponent) -> &mut Self {
        if self.components.last().is_some_and(|last| !last.is_dir()) {
            self.components.pop();
        }
        self.components.push(comp);
        self
    }

    /// Appends another URL using relative-resolution semantics from `Url.cpp`.
    pub fn append(&mut self, other: &Url) -> &mut Self {
        if other.components.first().is_some_and(UrlComponent::is_absolute)
            && self.components.first().is_some_and(UrlComponent::has_scheme)
        {
            self.components.truncate(1);
            if let Some(scheme_pos) = self.components[0].component.find("://") {
                let after_scheme = scheme_pos + 3;
                if let Some(rel_slash) = self.components[0].component[after_scheme..].find('/') {
                    let cut = after_scheme + rel_slash;
                    self.components[0].component.truncate(cut);
                    self.components[0].b_dir = false;
                }
            }
        }

        if self.components.last().is_some_and(|last| !last.is_dir()) {
            self.components.pop();
        }
        self.components.extend(other.components.iter().cloned());
        self
    }

    /// Resolves all components into a single URI string.
    pub fn resolve_to_string(&self) -> String {
        let mut ret = String::new();
        for comp in &self.components {
            if ret.is_empty() {
                ret = comp.component.clone();
            } else {
                ret = resolve_uri_pair(&ret, &comp.component);
            }
        }
        ret
    }
}

impl std::fmt::Display for Url {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.resolve_to_string())
    }
}

/// Canonical URL resolution interface (`adaptive::playlist::ICanonicalUrl`).
pub trait ICanonicalUrl {
    fn get_url_segment(&self) -> Url;
}

/// Period entry belonging to a [`BasePlaylist`] (`adaptive::playlist::BasePeriod`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasePeriod {
    pub id: u64,
    pub duration: VlcTick,
    pub start_time: VlcTick,
    pub attrs: AttrsNode,
    pub adaptation_sets: Vec<String>,
}

impl Default for BasePeriod {
    fn default() -> Self {
        Self::new(0)
    }
}

impl BasePeriod {
    /// Creates a new period with the given identifier.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            duration: VLC_TICK_INVALID,
            start_time: VLC_TICK_INVALID,
            attrs: AttrsNode::new(AttrType::SegmentInformation),
            adaptation_sets: Vec::new(),
        }
    }

    /// Updates this period's timing and attributes from a newer playlist snapshot.
    pub fn update_with(&mut self, updated: &BasePeriod) {
        if updated.duration != VLC_TICK_INVALID {
            self.duration = updated.duration;
        }
        if updated.start_time != VLC_TICK_INVALID {
            self.start_time = updated.start_time;
        }
        for attr in &updated.attrs.props {
            self.attrs.replace_attribute(attr.clone());
        }
        if !updated.adaptation_sets.is_empty() {
            self.adaptation_sets = updated.adaptation_sets.clone();
        }
    }

    /// Produces a human-readable diagnostic summary line for this period.
    pub fn debug_summary(&self) -> String {
        format!(
            "Period(id={}, start={}, duration={}, adaptation_sets={})",
            self.id,
            self.start_time,
            self.duration,
            self.adaptation_sets.len()
        )
    }
}

/// Base adaptive streaming playlist model (`adaptive::playlist::BasePlaylist`).
///
/// Mirrors the public fields, state, buffering configuration, period list,
/// canonical URL resolution, and update lifecycle defined in
/// `modules/demux/adaptive/playlist/BasePlaylist.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    pub attrs: AttrsNode,

    p_object: Option<VlcObjectRef>,
    periods: Vec<BasePeriod>,
    base_urls: Vec<String>,
    playlist_url: String,
    playlist_type: String,
    min_buffer_time: VlcTick,
    max_buffer_time: VlcTick,
    b_needs_updates: bool,
    next_period_id: u64,
}

impl Default for BasePlaylist {
    fn default() -> Self {
        Self::new(None)
    }
}

impl BasePlaylist {
    /// Constructs a new `BasePlaylist` matching upstream `BasePlaylist::BasePlaylist`.
    ///
    /// Upstream defaults `minUpdatePeriod` to `VLC_TICK_FROM_SEC(2)` and
    /// `b_needsUpdates` to `true`, with all other timing fields zeroed.
    pub fn new(object: Option<VlcObjectRef>) -> Self {
        Self {
            duration: 0,
            playback_start: 0,
            availability_end_time: 0,
            availability_start_time: 0,
            min_update_period: vlc_tick_from_sec(2),
            max_segment_duration: 0,
            time_shift_buffer_depth: 0,
            suggested_presentation_delay: 0,
            presentation_start_offset: 0,
            attrs: AttrsNode::new(AttrType::Playlist),
            p_object: object,
            periods: Vec::new(),
            base_urls: Vec::new(),
            playlist_url: String::new(),
            playlist_type: String::new(),
            min_buffer_time: 0,
            max_buffer_time: 0,
            b_needs_updates: true,
            next_period_id: 1,
        }
    }

    /// Returns whether this base playlist represents a live stream.
    ///
    /// Matches `BasePlaylist::isLive()` which defaults to `false` for base playlists.
    pub fn is_live(&self) -> bool {
        false
    }

    /// Returns whether low-latency mode is active.
    ///
    /// Matches `BasePlaylist::isLowLatency()` which defaults to `false`.
    pub fn is_low_latency(&self) -> bool {
        false
    }

    /// Sets the playlist presentation type string (e.g. `"static"` or `"dynamic"`).
    pub fn set_type(&mut self, playlist_type: impl Into<String>) {
        self.playlist_type = playlist_type.into();
    }

    /// Returns the configured playlist presentation type string.
    pub fn get_type(&self) -> &str {
        &self.playlist_type
    }

    /// Sets the minimum buffering duration (`setMinBuffering`).
    pub fn set_min_buffering(&mut self, min: VlcTick) {
        self.min_buffer_time = min;
    }

    /// Sets the maximum buffering duration (`setMaxBuffering`).
    pub fn set_max_buffering(&mut self, max: VlcTick) {
        self.max_buffer_time = max;
    }

    /// Returns the minimum buffering duration (`getMinBuffering`).
    pub const fn get_min_buffering(&self) -> VlcTick {
        self.min_buffer_time
    }

    /// Returns the maximum buffering duration (`getMaxBuffering`).
    pub const fn get_max_buffering(&self) -> VlcTick {
        self.max_buffer_time
    }

    /// Collects per-period diagnostic descriptions (`debug`).
    pub fn debug(&self) -> Vec<String> {
        self.periods.iter().map(BasePeriod::debug_summary).collect()
    }

    /// Appends a period to the playlist and binds its parent attribute node (`addPeriod`).
    pub fn add_period(&mut self, mut period: BasePeriod) {
        if period.id == 0 {
            period.id = self.next_period_id;
            self.next_period_id = self.next_period_id.saturating_add(1);
        } else if period.id >= self.next_period_id {
            self.next_period_id = period.id.saturating_add(1);
        }
        period.attrs.parent_type = Some(AttrType::Playlist);
        self.periods.push(period);
    }

    /// Appends a `<BaseURL>` candidate to the playlist (`addBaseUrl`).
    pub fn add_base_url(&mut self, url: impl Into<String>) {
        self.base_urls.push(url.into());
    }

    /// Returns all registered base URLs.
    pub fn get_base_urls(&self) -> &[String] {
        &self.base_urls
    }

    /// Sets the manifest/playlist source URL (`setPlaylistUrl`).
    pub fn set_playlist_url(&mut self, url: impl Into<String>) {
        self.playlist_url = url.into();
    }

    /// Returns the manifest/playlist source URL.
    pub fn get_playlist_url(&self) -> &str {
        &self.playlist_url
    }

    /// Computes the canonical URL segment (`getUrlSegment`), prepending `playlist_url`
    /// when the primary base URL lacks a scheme or no base URL is set.
    pub fn get_url_segment(&self) -> Url {
        let mut ret = if let Some(first) = self.base_urls.first() {
            Url::from_string(first.as_str())
        } else {
            Url::new()
        };

        if !ret.has_scheme() && !self.playlist_url.is_empty() {
            let base = Url::from_string(self.playlist_url.as_str());
            ret.prepend(&base);
        }

        ret
    }

    /// Returns the associated VLC object reference (`getVLCObject`).
    pub fn get_vlc_object(&self) -> Option<&VlcObjectRef> {
        self.p_object.as_ref()
    }

    /// Returns an immutable slice of periods (`getPeriods`).
    pub fn get_periods(&self) -> &[BasePeriod] {
        &self.periods
    }

    /// Returns a mutable slice of periods.
    pub fn get_periods_mut(&mut self) -> &mut [BasePeriod] {
        &mut self.periods
    }

    /// Returns the first period in the playlist, if any (`getFirstPeriod`).
    pub fn get_first_period(&self) -> Option<&BasePeriod> {
        self.periods.first()
    }

    /// Returns the period immediately following `period`, if present (`getNextPeriod`).
    pub fn get_next_period(&self, period: &BasePeriod) -> Option<&BasePeriod> {
        let idx = self
            .periods
            .iter()
            .position(|p| (period.id != 0 && p.id == period.id) || p == period)?;
        self.periods.get(idx + 1)
    }

    /// Returns whether the playlist requires periodic manifest refreshes (`needsUpdates`).
    pub const fn needs_updates(&self) -> bool {
        self.b_needs_updates
    }

    /// Updates whether the playlist requires periodic manifest refreshes.
    pub fn set_needs_updates(&mut self, needs_updates: bool) {
        self.b_needs_updates = needs_updates;
    }

    /// Merges an updated playlist snapshot into `self` (`updateWith`).
    ///
    /// Updates `availability_end_time` and pairwise merges overlapping periods.
    pub fn update_with(&mut self, updated: &BasePlaylist) {
        self.availability_end_time = updated.availability_end_time;
        let count = self.periods.len().min(updated.periods.len());
        for i in 0..count {
            self.periods[i].update_with(&updated.periods[i]);
        }
    }
}

impl ICanonicalUrl for BasePlaylist {
    fn get_url_segment(&self) -> Url {
        BasePlaylist::get_url_segment(self)
    }
}

fn has_uri_scheme(s: &str) -> bool {
    let Some(pos) = s.find("://") else {
        return false;
    };
    if pos == 0 {
        return false;
    }
    let scheme = &s[..pos];
    scheme
        .bytes()
        .enumerate()
        .all(|(i, b)| match i {
            0 => b.is_ascii_alphabetic(),
            _ => b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'),
        })
}

fn resolve_uri_pair(base: &str, rel: &str) -> String {
    if rel.is_empty() {
        return base.to_string();
    }
    if has_uri_scheme(rel) {
        return rel.to_string();
    }
    if let Some(scheme_pos) = base.find("://") {
        let scheme = &base[..scheme_pos];
        let after_scheme = &base[scheme_pos + 3..];
        let (authority, base_path) = match after_scheme.find('/') {
            Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
            None => (after_scheme, "/"),
        };

        if rel.starts_with("//") {
            return format!("{scheme}:{rel}");
        }
        if rel.starts_with('/') {
            return format!("{scheme}://{authority}{rel}");
        }

        let dir = match base_path.rfind('/') {
            Some(idx) => &base_path[..=idx],
            None => "/",
        };
        let joined = format!("{dir}{rel}");
        return format!("{scheme}://{authority}{}", normalize_dot_segments(&joined));
    }

    if rel.starts_with('/') {
        return rel.to_string();
    }
    match base.rfind('/') {
        Some(idx) => normalize_dot_segments(&format!("{}{rel}", &base[..=idx])),
        None => rel.to_string(),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_buffering_bounds() {
        let obj = VlcObjectRef::new(42, "adaptive-demux");
        let mut playlist = BasePlaylist::new(Some(obj.clone()));

        assert_eq!(playlist.min_update_period, vlc_tick_from_sec(2));
        assert!(playlist.needs_updates());
        assert!(!playlist.is_live());
        assert!(!playlist.is_low_latency());
        assert_eq!(playlist.get_vlc_object(), Some(&obj));
        assert_eq!(playlist.attrs.node_type, AttrType::Playlist);

        playlist.set_type("static");
        assert_eq!(playlist.get_type(), "static");

        playlist.set_min_buffering(vlc_tick_from_ms(1500));
        playlist.set_max_buffering(vlc_tick_from_sec(10));
        assert_eq!(playlist.get_min_buffering(), vlc_tick_from_ms(1500));
        assert_eq!(playlist.get_max_buffering(), vlc_tick_from_sec(10));
    }

    #[test]
    fn period_traversal_and_parent_binding() {
        let mut playlist = BasePlaylist::default();
        assert!(playlist.get_first_period().is_none());

        let mut p1 = BasePeriod::default();
        p1.duration = vlc_tick_from_sec(30);
        let mut p2 = BasePeriod::default();
        p2.start_time = vlc_tick_from_sec(30);
        p2.duration = vlc_tick_from_sec(45);

        playlist.add_period(p1);
        playlist.add_period(p2);

        assert_eq!(playlist.get_periods().len(), 2);
        let first = playlist.get_first_period().expect("first period exists");
        assert_eq!(first.attrs.parent_type, Some(AttrType::Playlist));
        assert_eq!(first.duration, vlc_tick_from_sec(30));

        let second = playlist
            .get_next_period(first)
            .expect("second period follows first");
        assert_eq!(second.start_time, vlc_tick_from_sec(30));
        assert!(playlist.get_next_period(second).is_none());
        assert_eq!(playlist.debug().len(), 2);
    }

    #[test]
    fn url_segment_resolution_rules() {
        let mut playlist = BasePlaylist::default();
        playlist.set_playlist_url("https://cdn.example.com/live/channel1/manifest.mpd");
        assert_eq!(
            playlist.get_url_segment().to_string(),
            "https://cdn.example.com/live/channel1/manifest.mpd"
        );

        playlist.add_base_url("../media/");
        assert_eq!(
            ICanonicalUrl::get_url_segment(&playlist).to_string(),
            "https://cdn.example.com/live/media/"
        );

        let mut schemed = BasePlaylist::default();
        schemed.set_playlist_url("https://cdn.example.com/manifest.mpd");
        schemed.add_base_url("https://alt.example.net/streams/");
        assert_eq!(
            schemed.get_url_segment().to_string(),
            "https://alt.example.net/streams/"
        );
    }

    #[test]
    fn update_with_propagates_availability_and_periods() {
        let mut current = BasePlaylist::default();
        let mut p1 = BasePeriod::new(1);
        p1.duration = vlc_tick_from_sec(10);
        let p2 = BasePeriod::new(2);
        current.add_period(p1);
        current.add_period(p2);

        let mut updated = BasePlaylist::default();
        updated.availability_end_time = vlc_tick_from_sec(120);
        let mut up1 = BasePeriod::new(1);
        up1.duration = vlc_tick_from_sec(25);
        up1.attrs.replace_attribute(InheritAttr::Timescale(90_000));
        updated.add_period(up1);

        current.update_with(&updated);
        assert_eq!(current.availability_end_time, vlc_tick_from_sec(120));
        assert_eq!(current.get_periods()[0].duration, vlc_tick_from_sec(25));
        assert_eq!(
            current.get_periods()[0]
                .attrs
                .get_attribute(AttrType::Timescale),
            Some(&InheritAttr::Timescale(90_000))
        );
        assert_eq!(current.get_periods().len(), 2);
    }
}
