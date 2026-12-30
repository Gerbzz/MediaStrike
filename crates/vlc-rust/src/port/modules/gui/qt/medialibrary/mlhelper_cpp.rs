//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/medialibrary/mlhelper.cpp`.
//!
//! Upstream copyright and license provenance:
//! Copyright (C) 2019 VLC authors and VideoLAN.
//! Licensed under the GNU General Public License v2.0 or later
//! (GPL-2.0-or-later) / LGPL-2.1-or-later as distributed in `videolan/vlc`.

use crate::prelude::*;
use std::path::MAIN_SEPARATOR;

/// Lightweight pure-Rust representation of a parsed URL / MRL mirroring the
/// subset of `QUrl` behavior used by `modules/gui/qt/medialibrary/mlhelper.cpp`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MlUrl {
    pub scheme: Option<String>,
    pub user: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: Option<String>,
    pub has_authority: bool,
    pub path: String,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

impl MlUrl {
    /// Parses a URL / MRL string into its components.
    pub fn parse(input: &str) -> Self {
        let mut rest = input;

        let fragment = if let Some((before, frag)) = rest.split_once('#') {
            rest = before;
            Some(frag.to_string())
        } else {
            None
        };

        let query = if let Some((before, q)) = rest.split_once('?') {
            rest = before;
            Some(q.to_string())
        } else {
            None
        };

        let scheme = parse_scheme(rest).map(|(s, after_colon)| {
            rest = after_colon;
            s.to_string()
        });

        let mut has_authority = false;
        let mut user = None;
        let mut password = None;
        let mut host = None;
        let mut port = None;

        if let Some(after_slashes) = rest.strip_prefix("//") {
            has_authority = true;
            let (authority, path_rest) = match after_slashes.find('/') {
                Some(idx) => (&after_slashes[..idx], &after_slashes[idx..]),
                None => (after_slashes, ""),
            };
            rest = path_rest;

            let hostport = if let Some((userinfo, hp)) = authority.rsplit_once('@') {
                if let Some((u, p)) = userinfo.split_once(':') {
                    if !u.is_empty() {
                        user = Some(u.to_string());
                    }
                    password = Some(p.to_string());
                } else if !userinfo.is_empty() {
                    user = Some(userinfo.to_string());
                }
                hp
            } else {
                authority
            };

            let (h, p) = split_host_port(hostport);
            host = Some(h.to_string());
            port = p.map(str::to_string);
        }

        Self {
            scheme,
            user,
            password,
            host,
            port,
            has_authority,
            path: rest.to_string(),
            query,
            fragment,
        }
    }

    /// Returns `true` if this URL refers to a local filesystem resource
    /// (matching `QUrl::isLocalFile()`).
    pub fn is_local_file(&self) -> bool {
        let Some(scheme) = self.scheme.as_deref() else {
            return false;
        };
        if !scheme.eq_ignore_ascii_case("file") {
            return false;
        }
        match self.host.as_deref() {
            None | Some("") => true,
            Some(h) if h.eq_ignore_ascii_case("localhost") => true,
            Some(_) => cfg!(windows),
        }
    }

    /// Converts a local `file:` URL into a filesystem path, or returns an
    /// empty string if the URL is not a local file (matching `QUrl::toLocalFile()`).
    pub fn to_local_file(&self) -> String {
        if !self.is_local_file() {
            return String::new();
        }
        let decoded = percent_decode(&self.path);
        local_path_from_parts(self.host.as_deref(), &decoded)
    }

    /// Returns a human-readable display string applying password removal,
    /// local-file preference, and path-segment normalization.
    pub fn to_display_string(&self) -> String {
        let normalized_path = normalize_path_segments(&self.path);
        if self.is_local_file() {
            let decoded = percent_decode(&normalized_path);
            let local = local_path_from_parts(self.host.as_deref(), &decoded);
            return to_native_separators(&local);
        }

        let mut normalized = self.clone();
        normalized.password = None;
        normalized.path = normalized_path;
        normalized.to_url_string()
    }

    /// Returns a copy with the filename portion removed from the path
    /// (matching `QUrl::adjusted(QUrl::RemoveFilename)`).
    pub fn without_filename(&self) -> Self {
        let mut cloned = self.clone();
        cloned.path = match cloned.path.rfind('/') {
            Some(idx) => cloned.path[..=idx].to_string(),
            None => String::new(),
        };
        cloned
    }

    /// Formats the URL components back into a URL string.
    pub fn to_url_string(&self) -> String {
        let mut out = String::new();
        if let Some(scheme) = &self.scheme {
            out.push_str(scheme);
            out.push(':');
        }
        if self.has_authority {
            out.push_str("//");
            if let Some(user) = &self.user {
                out.push_str(user);
                if let Some(password) = &self.password {
                    out.push(':');
                    out.push_str(password);
                }
                out.push('@');
            } else if let Some(password) = &self.password {
                out.push(':');
                out.push_str(password);
                out.push('@');
            }
            if let Some(host) = &self.host {
                out.push_str(host);
            }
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
        out
    }
}

/// Converts an MRL string to a valid local filesystem path if it is a `file:`
/// URL, or returns an empty `String` otherwise.
///
/// Port of `toValidLocalFile(const char *mrl)`.
pub fn to_valid_local_file(mrl: &str) -> String {
    let url = MlUrl::parse(mrl);
    if url.is_local_file() {
        url.to_local_file()
    } else {
        String::new()
    }
}

/// Maps an audio channel count to a surround layout label (`"7.1"` or `"5.1"`),
/// returning an empty string for fewer than 6 channels.
///
/// Port of `channelNameFromNbChannels(unsigned nbChannels)`.
pub fn channel_name_from_nb_channels(nb_channels: u32) -> String {
    if nb_channels >= 8 {
        "7.1".to_string()
    } else if nb_channels >= 6 {
        "5.1".to_string()
    } else {
        String::new()
    }
}

/// Maps video dimensions to a resolution badge (`"8K"`, `"4K"`, `"HD"`, `"SD"`),
/// accounting for orientation and 16:9 ultrawide widths, or returns an empty
/// string if dimensions are zero or below SD.
///
/// Port of `resolutionNameFromSize(unsigned maxWidth, unsigned maxHeight)`.
pub fn resolution_name_from_size(max_width: u32, max_height: u32) -> String {
    if max_width == 0 || max_height == 0 {
        return String::new();
    }

    let real_height = max_width.min(max_height);
    let real_width = max_width.max(max_height);
    let real_width_f = real_width as f64;

    if real_height >= 4320 || real_width_f >= 4320.0 * (16.0 / 9.0) {
        "8K".to_string()
    } else if real_height >= 2160 || real_width_f >= 2160.0 * (16.0 / 9.0) {
        "4K".to_string()
    } else if real_height >= 1080 || real_width_f >= 1080.0 * (16.0 / 9.0) {
        "HD".to_string()
    } else if real_height >= 540 || real_width_f >= 540.0 * (16.0 / 9.0) {
        "SD".to_string()
    } else {
        String::new()
    }
}

/// Formats a parsed `MlUrl` for display, stripping passwords, normalizing path
/// segments, preferring local file paths, and using native path separators
/// for local files.
///
/// Port of `urlToDisplayString(const QUrl &url)`.
pub fn url_to_display_string(url: &MlUrl) -> String {
    url.to_display_string()
}

/// Convenience wrapper over [`url_to_display_string`] accepting a raw URL/MRL string.
pub fn url_str_to_display_string(url: &str) -> String {
    url_to_display_string(&MlUrl::parse(url))
}

/// Returns the parent directory URL of `mrl` by removing the filename segment.
///
/// Port of `getParentURLFromURL(const QString &mrl)`.
pub fn get_parent_url_from_url(mrl: &str) -> MlUrl {
    MlUrl::parse(mrl).without_filename()
}

/// Returns the uppercase first alphabetic character of `s`, or `"#"` if `s`
/// is empty or does not begin with a letter.
///
/// Port of `getFirstSymbol(const QString &str)`.
pub fn get_first_symbol(s: &str) -> String {
    match s.chars().next() {
        Some(c) if c.is_alphabetic() => c.to_uppercase().collect(),
        _ => "#".to_string(),
    }
}

fn parse_scheme(input: &str) -> Option<(&str, &str)> {
    let colon = input.find(':')?;
    let candidate = &input[..colon];
    let mut chars = candidate.chars();
    let first = chars.next()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    if chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) {
        Some((candidate, &input[colon + 1..]))
    } else {
        None
    }
}

fn split_host_port(hostport: &str) -> (&str, Option<&str>) {
    if let Some(rest) = hostport.strip_prefix('[') {
        if let Some(end_bracket) = rest.find(']') {
            let host = &hostport[..=end_bracket + 1];
            let after = &rest[end_bracket + 1..];
            let port = after.strip_prefix(':').filter(|p| !p.is_empty());
            return (host, port);
        }
    }
    match hostport.rsplit_once(':') {
        Some((h, p)) if !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => (h, Some(p)),
        _ => (hostport, None),
    }
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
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

fn local_path_from_parts(host: Option<&str>, decoded_path: &str) -> String {
    if let Some(h) = host {
        if !h.is_empty() && !h.eq_ignore_ascii_case("localhost") {
            let mut unc = String::with_capacity(2 + h.len() + decoded_path.len());
            unc.push_str("//");
            unc.push_str(h);
            if !decoded_path.is_empty() && !decoded_path.starts_with('/') {
                unc.push('/');
            }
            unc.push_str(decoded_path);
            return unc;
        }
    }

    let bytes = decoded_path.as_bytes();
    if cfg!(windows)
        && bytes.len() >= 3
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
    {
        return decoded_path[1..].to_string();
    }

    decoded_path.to_string()
}

fn normalize_path_segments(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    let leading_slash = path.starts_with('/');
    let mut trailing_slash = path.ends_with('/');
    let mut stack: Vec<&str> = Vec::new();

    for seg in path.split('/') {
        match seg {
            "" => {}
            "." => {
                trailing_slash = true;
            }
            ".." => {
                if let Some(&top) = stack.last() {
                    if top == ".." {
                        stack.push("..");
                    } else {
                        stack.pop();
                    }
                } else if !leading_slash {
                    stack.push("..");
                }
                trailing_slash = true;
            }
            other => {
                stack.push(other);
                trailing_slash = false;
            }
        }
    }

    let mut out = String::new();
    if leading_slash {
        out.push('/');
    }
    for (idx, seg) in stack.iter().enumerate() {
        if idx > 0 {
            out.push('/');
        }
        out.push_str(seg);
    }
    if trailing_slash && !out.ends_with('/') {
        out.push('/');
    }
    out
}

fn to_native_separators(path: &str) -> String {
    if MAIN_SEPARATOR == '/' {
        path.to_string()
    } else {
        path.replace('/', &MAIN_SEPARATOR.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_file_and_parent_url_extraction() {
        assert_eq!(
            to_valid_local_file("file:///home/user/My%20Videos/clip.mp4"),
            "/home/user/My Videos/clip.mp4"
        );
        assert_eq!(
            to_valid_local_file("file://localhost/tmp/audio.flac"),
            "/tmp/audio.flac"
        );
        assert_eq!(to_valid_local_file("https://example.com/video.mp4"), "");
        assert_eq!(to_valid_local_file("/relative/without/scheme.mp4"), "");

        let parent = get_parent_url_from_url("file:///home/user/videos/movie.mkv");
        assert_eq!(parent.to_url_string(), "file:///home/user/videos/");

        let root_parent = get_parent_url_from_url("https://example.com/a/b/");
        assert_eq!(root_parent.to_url_string(), "https://example.com/a/b/");
    }

    #[test]
    fn channel_and_resolution_labels() {
        assert_eq!(channel_name_from_nb_channels(8), "7.1");
        assert_eq!(channel_name_from_nb_channels(10), "7.1");
        assert_eq!(channel_name_from_nb_channels(6), "5.1");
        assert_eq!(channel_name_from_nb_channels(2), "");

        assert_eq!(resolution_name_from_size(0, 1080), "");
        assert_eq!(resolution_name_from_size(7680, 4320), "8K");
        assert_eq!(resolution_name_from_size(3840, 1600), "4K");
        assert_eq!(resolution_name_from_size(1080, 1920), "HD");
        assert_eq!(resolution_name_from_size(960, 540), "SD");
        assert_eq!(resolution_name_from_size(640, 480), "");
    }

    #[test]
    fn display_string_strips_password_and_normalizes_paths() {
        assert_eq!(
            url_str_to_display_string("https://alice:s3cr3t@media.example.com:8443/a/b/../c/./stream.m3u8?token=1"),
            "https://alice@media.example.com:8443/a/c/stream.m3u8?token=1"
        );

        let local_disp = url_str_to_display_string("file:///media/dir/../film%201.mkv");
        let expected = format!(
            "{sep}media{sep}film 1.mkv",
            sep = MAIN_SEPARATOR
        );
        assert_eq!(local_disp, expected);
    }

    #[test]
    fn first_symbol_classification() {
        assert_eq!(get_first_symbol("vlc"), "V");
        assert_eq!(get_first_symbol("éclair"), "É");
        assert_eq!(get_first_symbol("42"), "#");
        assert_eq!(get_first_symbol(""), "#");
        assert_eq!(get_first_symbol(" spaced"), "#");
    }
}
