//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlhelper.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/qt/medialibrary/mlhelper.hpp` (and `mlhelper.cpp` definitions)
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - License: GNU General Public License v2.0 or later (`GPL-2.0-or-later`) /
//!   compatible with `LGPL-2.1-or-later`
//!
//! Provides safe pure-Rust equivalents of VLC Qt medialibrary helper utilities:
//! - RAII release wrapper (`MLDeleter`, `MlUniquePtr` / `ml_unique_ptr`)
//! - Borrowed slice range adapter (`MlListRange` / `MLListRange`, `ml_range_iterate`)
//! - Thumbnail extraction (`MlThumbnail`, `MlThumbnailStatus`, `thumbnail_copy`)
//! - MRL / URL display, parent URL, local path, channel, resolution, and index symbol helpers
//! - `VlcValue` list conversion (`get_variant_list`)

use std::fmt;
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::path::MAIN_SEPARATOR;

use crate::prelude::*;

/// Index of the small thumbnail slot (`VLC_ML_THUMBNAIL_SMALL`).
pub const VLC_ML_THUMBNAIL_SMALL: usize = 0;

/// Index of the banner thumbnail slot (`VLC_ML_THUMBNAIL_BANNER`).
pub const VLC_ML_THUMBNAIL_BANNER: usize = 1;

/// Total number of thumbnail slots per media item (`VLC_ML_THUMBNAIL_SIZE_COUNT`).
pub const VLC_ML_THUMBNAIL_SIZE_COUNT: usize = 2;

/// Trait representing VLC media-library objects released via `vlc_ml_release`.
pub trait MlRelease {
    /// Releases internal media-library resources held by this object.
    fn vlc_ml_release(&mut self);
}

/// Zero-sized deleter marker mirroring `template<typename T> class MLDeleter`.
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct MLDeleter<T: MlRelease>(PhantomData<T>);

impl<T: MlRelease> MLDeleter<T> {
    /// Creates a new `MLDeleter`.
    pub const fn new() -> Self {
        Self(PhantomData)
    }

    /// Invokes `vlc_ml_release` on `obj`.
    pub fn release(&self, obj: &mut T) {
        obj.vlc_ml_release();
    }
}

/// RAII smart pointer mirroring `ml_unique_ptr<T> = std::unique_ptr<T, MLDeleter<T>>`.
///
/// Calls `T::vlc_ml_release` automatically on drop when owning a value.
#[derive(Debug)]
pub struct MlUniquePtr<T: MlRelease> {
    inner: Option<Box<T>>,
}

/// Upstream type-alias spelling for [`MlUniquePtr`].
#[allow(non_camel_case_types)]
pub type ml_unique_ptr<T> = MlUniquePtr<T>;

impl<T: MlRelease> MlUniquePtr<T> {
    /// Wraps an owned value in an `MlUniquePtr`.
    pub fn new(value: T) -> Self {
        Self {
            inner: Some(Box::new(value)),
        }
    }

    /// Wraps an existing `Box<T>` in an `MlUniquePtr`.
    pub const fn from_boxed(boxed: Box<T>) -> Self {
        Self { inner: Some(boxed) }
    }

    /// Creates an empty (`null`) `MlUniquePtr`.
    pub const fn empty() -> Self {
        Self { inner: None }
    }

    /// Returns `true` when no object is held.
    pub const fn is_null(&self) -> bool {
        self.inner.is_none()
    }

    /// Returns a shared reference to the inner object, if present.
    pub fn get(&self) -> Option<&T> {
        self.inner.as_deref()
    }

    /// Returns a mutable reference to the inner object, if present.
    pub fn get_mut(&mut self) -> Option<&mut T> {
        self.inner.as_deref_mut()
    }

    /// Transfers ownership out without invoking `vlc_ml_release`.
    pub fn release_ownership(&mut self) -> Option<Box<T>> {
        self.inner.take()
    }

    /// Releases any currently held object (calling `vlc_ml_release`) and replaces it.
    pub fn reset(&mut self, next: Option<Box<T>>) {
        if let Some(mut current) = self.inner.take() {
            MLDeleter::<T>::new().release(&mut current);
        }
        self.inner = next;
    }
}

impl<T: MlRelease> Default for MlUniquePtr<T> {
    fn default() -> Self {
        Self::empty()
    }
}

impl<T: MlRelease> Deref for MlUniquePtr<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        self.inner
            .as_deref()
            .expect("attempted to dereference empty MlUniquePtr")
    }
}

impl<T: MlRelease> DerefMut for MlUniquePtr<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.inner
            .as_deref_mut()
            .expect("attempted to mutably dereference empty MlUniquePtr")
    }
}

impl<T: MlRelease> Drop for MlUniquePtr<T> {
    fn drop(&mut self) {
        if let Some(mut inner) = self.inner.take() {
            MLDeleter::<T>::new().release(&mut inner);
        }
    }
}

/// Borrowed contiguous range over medialibrary items (`MLListRange<T>`).
#[derive(Debug)]
pub struct MlListRange<'a, T> {
    items: &'a [T],
}

/// Upstream type-alias spelling for [`MlListRange`].
#[allow(non_camel_case_types)]
pub type MLListRange<'a, T> = MlListRange<'a, T>;

impl<T> Copy for MlListRange<'_, T> {}

impl<T> Clone for MlListRange<'_, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'a, T> MlListRange<'a, T> {
    /// Creates a range over `items`.
    pub const fn new(items: &'a [T]) -> Self {
        Self { items }
    }

    /// Creates a range covering `[start..end]` clamped to `items.len()`.
    pub fn from_bounds(items: &'a [T], start: usize, end: usize) -> Self {
        let clamped_start = start.min(items.len());
        let clamped_end = end.min(items.len()).max(clamped_start);
        Self {
            items: &items[clamped_start..clamped_end],
        }
    }

    /// Returns an empty range.
    pub const fn empty() -> Self {
        Self { items: &[] }
    }

    /// Returns the underlying slice.
    pub const fn as_slice(&self) -> &'a [T] {
        self.items
    }

    /// Returns the number of elements in the range.
    pub const fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if the range has no elements.
    pub const fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Iterates over references to the elements in the range.
    pub fn iter(&self) -> std::slice::Iter<'a, T> {
        self.items.iter()
    }
}

impl<'a, T> Default for MlListRange<'a, T> {
    fn default() -> Self {
        Self::empty()
    }
}

impl<'a, T> IntoIterator for MlListRange<'a, T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

impl<'a, T> IntoIterator for &MlListRange<'a, T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

/// Trait for VLC medialibrary list structs (`p_items` + `i_nb_items`).
pub trait MlListLike<T> {
    /// Returns the valid slice of items in the list.
    fn items(&self) -> &[T];

    /// Returns the number of items (`i_nb_items`).
    fn nb_items(&self) -> usize {
        self.items().len()
    }
}

impl<T> MlListLike<T> for [T] {
    fn items(&self) -> &[T] {
        self
    }
}

impl<T> MlListLike<T> for Vec<T> {
    fn items(&self) -> &[T] {
        self.as_slice()
    }
}

/// Mirrors `ml_range_iterate<T, L>(L& list)`.
pub fn ml_range_iterate<'a, T, L>(list: &'a L) -> MlListRange<'a, T>
where
    L: MlListLike<T> + ?Sized,
{
    MlListRange::new(list.items())
}

/// Optional-list variant of [`ml_range_iterate`], returning an empty range for `None`.
pub fn ml_range_iterate_opt<'a, T, L>(list: Option<&'a L>) -> MlListRange<'a, T>
where
    L: MlListLike<T> + ?Sized,
{
    match list {
        Some(l) => MlListRange::new(l.items()),
        None => MlListRange::empty(),
    }
}

/// Medialibrary thumbnail slot index (`vlc_ml_thumbnail_size_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(usize)]
pub enum MlThumbnailSize {
    #[default]
    Small = VLC_ML_THUMBNAIL_SMALL,
    Banner = VLC_ML_THUMBNAIL_BANNER,
}

/// Medialibrary thumbnail generation status (`vlc_ml_thumbnail_status_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum MlThumbnailStatus {
    #[default]
    Missing = 0,
    Available = 1,
    Failure = 2,
    PersistentFailure = 3,
    Crash = 4,
}

/// Medialibrary thumbnail descriptor (`vlc_ml_thumbnail_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlThumbnail {
    pub psz_mrl: Option<String>,
    pub i_status: MlThumbnailStatus,
}

impl MlThumbnail {
    /// Creates an available thumbnail pointing to `mrl`.
    pub fn available(mrl: impl Into<String>) -> Self {
        Self {
            psz_mrl: Some(mrl.into()),
            i_status: MlThumbnailStatus::Available,
        }
    }
}

/// Trait implemented by medialibrary items carrying thumbnail slots.
pub trait HasMlThumbnails {
    /// Returns the thumbnail slot for `size`.
    fn thumbnail(&self, size: MlThumbnailSize) -> Option<&MlThumbnail>;
}

/// Concrete medialibrary item thumbnail holder mirroring `item.thumbnails[...]`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlThumbnailItem {
    pub thumbnails: [MlThumbnail; VLC_ML_THUMBNAIL_SIZE_COUNT],
}

impl HasMlThumbnails for MlThumbnailItem {
    fn thumbnail(&self, size: MlThumbnailSize) -> Option<&MlThumbnail> {
        self.thumbnails.get(size as usize)
    }
}

/// Copies up to `max` available local-file thumbnail paths from `list` into `dst`.
///
/// Mirrors `template <typename T, typename O> void thumbnailCopy(...)`.
pub fn thumbnail_copy<T: HasMlThumbnails>(
    list: MlListRange<'_, T>,
    dst: &mut Vec<String>,
    max: usize,
) {
    if max == 0 {
        return;
    }

    let mut count = 0usize;
    for item in list {
        let Some(thumb) = item.thumbnail(MlThumbnailSize::Small) else {
            continue;
        };
        if thumb.i_status != MlThumbnailStatus::Available {
            continue;
        }
        let Some(mrl) = thumb.psz_mrl.as_deref() else {
            continue;
        };

        let path = to_valid_local_file(mrl);
        if path.is_empty() {
            continue;
        }

        dst.push(path);
        count += 1;
        if count == max {
            return;
        }
    }
}

/// Conversion trait into [`VlcValue`] for [`get_variant_list`].
pub trait ToVlcValue {
    /// Converts `&self` into a [`VlcValue`].
    fn to_vlc_value(&self) -> VlcValue;
}

impl ToVlcValue for VlcValue {
    fn to_vlc_value(&self) -> VlcValue {
        self.clone()
    }
}

impl ToVlcValue for bool {
    fn to_vlc_value(&self) -> VlcValue {
        VlcValue::Bool(*self)
    }
}

impl ToVlcValue for i32 {
    fn to_vlc_value(&self) -> VlcValue {
        VlcValue::Int(i64::from(*self))
    }
}

impl ToVlcValue for i64 {
    fn to_vlc_value(&self) -> VlcValue {
        VlcValue::Int(*self)
    }
}

impl ToVlcValue for u32 {
    fn to_vlc_value(&self) -> VlcValue {
        VlcValue::Int(i64::from(*self))
    }
}

impl ToVlcValue for f32 {
    fn to_vlc_value(&self) -> VlcValue {
        VlcValue::Float(*self)
    }
}

impl ToVlcValue for f64 {
    fn to_vlc_value(&self) -> VlcValue {
        VlcValue::Float(*self as f32)
    }
}

impl ToVlcValue for String {
    fn to_vlc_value(&self) -> VlcValue {
        VlcValue::String(self.clone())
    }
}

impl ToVlcValue for &str {
    fn to_vlc_value(&self) -> VlcValue {
        VlcValue::String((*self).to_string())
    }
}

/// Mirrors `template<typename T> QVariantList getVariantList(const QList<T>& desc)`.
pub fn get_variant_list<T: ToVlcValue>(desc: &[T]) -> Vec<VlcValue> {
    desc.iter().map(ToVlcValue::to_vlc_value).collect()
}

/// Lightweight parsed URL representation mirroring the `QUrl` operations used by `mlhelper`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct MlUrl {
    scheme: String,
    has_authority: bool,
    user: String,
    password: Option<String>,
    host: String,
    port: Option<String>,
    path: String,
    query: Option<String>,
    fragment: Option<String>,
}

impl MlUrl {
    /// Parses a URL / MRL string into an [`MlUrl`].
    pub fn parse(raw: &str) -> Self {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Self::default();
        }

        let (scheme, rest) = match split_scheme(trimmed) {
            Some((s, r)) => (s.to_ascii_lowercase(), r),
            None => (String::new(), trimmed),
        };

        let (rest_no_frag, fragment) = match rest.split_once('#') {
            Some((before, frag)) => (before, Some(frag.to_string())),
            None => (rest, None),
        };

        let (rest_no_query, query) = match rest_no_frag.split_once('?') {
            Some((before, q)) => (before, Some(q.to_string())),
            None => (rest_no_frag, None),
        };

        let (has_authority, authority, path) = if let Some(after_slashes) = rest_no_query.strip_prefix("//") {
            match after_slashes.find('/') {
                Some(idx) => (true, &after_slashes[..idx], after_slashes[idx..].to_string()),
                None => (true, after_slashes, String::new()),
            }
        } else {
            (false, "", rest_no_query.to_string())
        };

        let (user, password, host_port) = if has_authority {
            match authority.rsplit_once('@') {
                Some((userinfo, hp)) => match userinfo.split_once(':') {
                    Some((u, p)) => (u.to_string(), Some(p.to_string()), hp),
                    None => (userinfo.to_string(), None, hp),
                },
                None => (String::new(), None, authority),
            }
        } else {
            (String::new(), None, "")
        };

        let (host, port) = parse_host_port(host_port);

        Self {
            scheme,
            has_authority,
            user,
            password,
            host,
            port,
            path,
            query,
            fragment,
        }
    }

    /// Returns the lowercased URL scheme (empty if relative/schemeless).
    pub fn scheme(&self) -> &str {
        &self.scheme
    }

    /// Returns the path component.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Returns `true` if the URL represents a local `file:` resource.
    pub fn is_local_file(&self) -> bool {
        self.scheme == "file"
            && (self.host.is_empty() || self.host.eq_ignore_ascii_case("localhost"))
    }

    /// Converts a local `file:` URL to a filesystem path, or returns an empty string otherwise.
    pub fn to_local_file(&self) -> String {
        if !self.is_local_file() {
            return String::new();
        }
        let decoded = percent_decode(&self.path);
        strip_leading_slash_for_windows_drive(&decoded)
    }

    /// Returns a copy of this URL with the filename segment removed (`QUrl::RemoveFilename`).
    pub fn adjusted_remove_filename(&self) -> Self {
        let mut cloned = self.clone();
        cloned.path = match self.path.rfind('/') {
            Some(idx) => self.path[..=idx].to_string(),
            None => String::new(),
        };
        cloned
    }

    /// Formats this URL for display (`RemovePassword | PreferLocalFile | NormalizePathSegments`).
    pub fn to_display_string(&self) -> String {
        let norm_path = normalize_path_segments(&self.path);

        if self.is_local_file() {
            let decoded = percent_decode(&norm_path);
            let local = strip_leading_slash_for_windows_drive(&decoded);
            return to_native_separators(&local);
        }

        let mut out = String::new();
        if !self.scheme.is_empty() {
            out.push_str(&self.scheme);
            out.push(':');
        }
        if self.has_authority {
            out.push_str("//");
            if !self.user.is_empty() {
                out.push_str(&self.user);
                out.push('@');
            }
            out.push_str(&self.host);
            if let Some(port) = &self.port {
                out.push(':');
                out.push_str(port);
            }
        }
        out.push_str(&norm_path);
        if let Some(query) = &self.query {
            out.push('?');
            out.push_str(query);
        }
        if let Some(fragment) = &self.fragment {
            out.push('#');
            out.push_str(fragment);
        }
        out
    }
}

impl fmt::Display for MlUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut out = String::new();
        if !self.scheme.is_empty() {
            out.push_str(&self.scheme);
            out.push(':');
        }
        if self.has_authority {
            out.push_str("//");
            if !self.user.is_empty() || self.password.is_some() {
                out.push_str(&self.user);
                if let Some(pwd) = &self.password {
                    out.push(':');
                    out.push_str(pwd);
                }
                out.push('@');
            }
            out.push_str(&self.host);
            if let Some(port) = &self.port {
                out.push(':');
                out.push_str(port);
            }
        }
        out.push_str(&self.path);
        if let Some(query) = &self.query {
            out.push('?');
            out.push_str(query);
        }
        if let Some(fragment) = &self.fragment {
            out.push('#');
            out.push_str(fragment);
        }
        f.write_str(&out)
    }
}

/// Converts a `file://` MRL string to a valid local file path, or returns `""` if not local.
///
/// Mirrors `QString toValidLocalFile(const char *mrl)`.
pub fn to_valid_local_file(mrl: &str) -> String {
    let url = MlUrl::parse(mrl);
    url.to_local_file()
}

/// Returns a display label (`"7.1"`, `"5.1"`, or `""`) for an audio channel count.
///
/// Mirrors `QString channelNameFromNbChannels(unsigned nbChannels)`.
pub const fn channel_name_from_nb_channels(nb_channels: u32) -> &'static str {
    if nb_channels >= 8 {
        "7.1"
    } else if nb_channels >= 6 {
        "5.1"
    } else {
        ""
    }
}

/// Returns a resolution badge (`"8K"`, `"4K"`, `"HD"`, `"SD"`, or `""`) from frame dimensions.
///
/// Mirrors `QString resolutionNameFromSize(unsigned maxWidth, unsigned maxHeight)`.
pub fn resolution_name_from_size(max_width: u32, max_height: u32) -> &'static str {
    if max_width == 0 || max_height == 0 {
        return "";
    }

    let real_height = max_height.min(max_width);
    let real_width = max_height.max(max_width);
    let real_width_f = real_width as f64;

    if real_height >= 4320 || real_width_f >= 4320.0 * (16.0 / 9.0) {
        "8K"
    } else if real_height >= 2160 || real_width_f >= 2160.0 * (16.0 / 9.0) {
        "4K"
    } else if real_height >= 1080 || real_width_f >= 1080.0 * (16.0 / 9.0) {
        "HD"
    } else if real_height >= 540 || real_width_f >= 540.0 * (16.0 / 9.0) {
        "SD"
    } else {
        ""
    }
}

/// Formats an [`MlUrl`] for user-facing display.
///
/// Mirrors `QString urlToDisplayString(const QUrl &url)`.
pub fn url_to_display_string(url: &MlUrl) -> String {
    url.to_display_string()
}

/// Extracts the parent directory URL from an MRL string.
///
/// Mirrors `QUrl getParentURLFromURL(const QString &mrl)`.
pub fn get_parent_url_from_url(mrl: &str) -> MlUrl {
    MlUrl::parse(mrl).adjusted_remove_filename()
}

/// Returns the first alphabetic character uppercased, or `"#"` for non-letters / empty input.
///
/// Mirrors `QString getFirstSymbol(const QString &str)`.
pub fn get_first_symbol(input: &str) -> String {
    match input.chars().next() {
        Some(ch) if ch.is_alphabetic() => ch.to_uppercase().collect(),
        _ => String::from("#"),
    }
}

fn split_scheme(s: &str) -> Option<(&str, &str)> {
    let colon = s.find(':')?;
    if colon == 0 {
        return None;
    }
    let candidate = &s[..colon];
    let mut chars = candidate.chars();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        return None;
    }
    Some((candidate, &s[colon + 1..]))
}

fn parse_host_port(host_port: &str) -> (String, Option<String>) {
    if host_port.starts_with('[') {
        if let Some(close) = host_port.find(']') {
            let host = &host_port[..=close];
            let rest = &host_port[close + 1..];
            if let Some(port) = rest.strip_prefix(':') {
                if !port.is_empty() {
                    return (host.to_string(), Some(port.to_string()));
                }
            }
            return (host.to_string(), None);
        }
    }

    match host_port.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => {
            (h.to_string(), Some(p.to_string()))
        }
        _ => (host_port.to_string(), None),
    }
}

fn strip_leading_slash_for_windows_drive(path: &str) -> String {
    let bytes = path.as_bytes();
    if bytes.len() >= 3 && bytes[0] == b'/' && bytes[1].is_ascii_alphabetic() && bytes[2] == b':' {
        path[1..].to_string()
    } else {
        path.to_string()
    }
}

fn to_native_separators(path: &str) -> String {
    if MAIN_SEPARATOR == '/' {
        path.to_string()
    } else {
        path.replace('/', &MAIN_SEPARATOR.to_string())
    }
}

fn normalize_path_segments(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }

    let leading_slash = path.starts_with('/');
    let trailing_slash = path.ends_with('/') && path.len() > 1;
    let mut stack: Vec<&str> = Vec::new();

    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if !stack.is_empty() && *stack.last().unwrap_or(&"") != ".." {
                    stack.pop();
                } else if !leading_slash {
                    stack.push("..");
                }
            }
            other => stack.push(other),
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

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }

    String::from_utf8_lossy(&out).into_owned()
}

const fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    struct ReleaseCounter {
        count: Rc<Cell<u32>>,
    }

    impl MlRelease for ReleaseCounter {
        fn vlc_ml_release(&mut self) {
            self.count.set(self.count.get() + 1);
        }
    }

    #[test]
    fn unique_ptr_calls_ml_release_on_drop_and_reset() {
        let count = Rc::new(Cell::new(0));
        {
            let mut ptr = ml_unique_ptr::new(ReleaseCounter {
                count: Rc::clone(&count),
            });
            assert!(!ptr.is_null());
            ptr.reset(Some(Box::new(ReleaseCounter {
                count: Rc::clone(&count),
            })));
            assert_eq!(count.get(), 1);
        }
        assert_eq!(count.get(), 2);
    }

    #[test]
    fn channel_and_resolution_names_match_upstream_thresholds() {
        assert_eq!(channel_name_from_nb_channels(2), "");
        assert_eq!(channel_name_from_nb_channels(6), "5.1");
        assert_eq!(channel_name_from_nb_channels(8), "7.1");

        assert_eq!(resolution_name_from_size(0, 1080), "");
        assert_eq!(resolution_name_from_size(720, 480), "");
        assert_eq!(resolution_name_from_size(960, 540), "SD");
        assert_eq!(resolution_name_from_size(1920, 800), "HD");
        assert_eq!(resolution_name_from_size(3840, 1600), "4K");
        assert_eq!(resolution_name_from_size(4320, 7680), "8K");
    }

    #[test]
    fn thumbnail_copy_respects_status_local_file_and_max() {
        let items = vec![
            MlThumbnailItem {
                thumbnails: [
                    MlThumbnail {
                        psz_mrl: Some("file:///tmp/skip_missing.png".to_string()),
                        i_status: MlThumbnailStatus::Missing,
                    },
                    MlThumbnail::default(),
                ],
            },
            MlThumbnailItem {
                thumbnails: [
                    MlThumbnail::available("http://example.com/remote.png"),
                    MlThumbnail::default(),
                ],
            },
            MlThumbnailItem {
                thumbnails: [
                    MlThumbnail::available("file:///tmp/one%20two.png"),
                    MlThumbnail::default(),
                ],
            },
            MlThumbnailItem {
                thumbnails: [
                    MlThumbnail::available("file:///C:/media/two.png"),
                    MlThumbnail::default(),
                ],
            },
            MlThumbnailItem {
                thumbnails: [
                    MlThumbnail::available("file:///tmp/three.png"),
                    MlThumbnail::default(),
                ],
            },
        ];

        let range = ml_range_iterate(&items);
        let mut out = Vec::new();
        thumbnail_copy(range, &mut out, 2);

        assert_eq!(
            out,
            vec!["/tmp/one two.png".to_string(), "C:/media/two.png".to_string()]
        );
    }

    #[test]
    fn url_helpers_and_first_symbol_behave_faithfully() {
        assert_eq!(
            to_valid_local_file("file://localhost/home/vlc/clip%201.mkv"),
            "/home/vlc/clip 1.mkv"
        );
        assert_eq!(to_valid_local_file("https://example.com/a.mp4"), "");

        let parent = get_parent_url_from_url("file:///home/vlc/movies/film.mkv");
        assert_eq!(parent.to_string(), "file:///home/vlc/movies/");

        let secret_url = MlUrl::parse("https://alice:hunter2@example.com:8443/a/b/../c.mp4?k=1");
        assert_eq!(
            url_to_display_string(&secret_url),
            "https://alice@example.com:8443/a/c.mp4?k=1"
        );

        assert_eq!(get_first_symbol("alpha"), "A");
        assert_eq!(get_first_symbol("123"), "#");
        assert_eq!(get_first_symbol(""), "#");
    }

    #[test]
    fn variant_list_converts_into_vlc_values() {
        let items = vec!["track", "album"];
        let variants = get_variant_list(&items);
        assert_eq!(
            variants,
            vec![
                VlcValue::String("track".to_string()),
                VlcValue::String("album".to_string()),
            ]
        );
    }
}
