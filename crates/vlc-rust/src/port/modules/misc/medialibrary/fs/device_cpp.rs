//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/fs/device.cpp`
//! (and its paired declaration `modules/misc/medialibrary/fs/device.h`).
//!
//! Upstream provenance:
//! - Source: `modules/misc/medialibrary/fs/device.cpp`
//! - Copyright (C) 2018 VLC authors, VideoLAN and VideoLabs
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!   (compatible with `GPL-2.0-or-later` distribution)

use crate::prelude::{VlcError, VlcResult};

/// Default TCP port used by the `smb` scheme when matching mountpoints.
pub const SMB_DEFAULT_PORT: u32 = 445;

/// Media library filesystem device interface (`medialibrary::fs::IDevice`).
pub trait IDevice {
    fn uuid(&self) -> &str;
    fn is_removable(&self) -> bool;
    fn is_present(&self) -> bool;
    fn is_network(&self) -> bool;
    fn mountpoints(&self) -> Vec<String>;
    fn add_mountpoint(&mut self, mrl: String);
    fn remove_mountpoint(&mut self, mrl: &str);
    fn matches_mountpoint(&self, mrl: &str) -> (bool, String);
    fn relative_mrl(&self, absolute_mrl: &str) -> String;
    fn absolute_mrl(&self, relative_mrl: &str) -> String;
    fn scheme(&self) -> &str;
}

/// Decomposed URI/URL representation mirroring `vlc_url_t` and `vlc::url`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcUrl {
    pub protocol: Option<String>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: Option<String>,
    pub port: u32,
    pub path: Option<String>,
    pub option: Option<String>,
    pub fragment: Option<String>,
}

impl VlcUrl {
    /// Parses a URI or UTF-8 IRI string following `vlc_UrlParse` semantics.
    pub fn parse(input: &str) -> VlcResult<Self> {
        let buf = iri_to_uri(input);
        let mut cur: &str = &buf;

        let mut url = Self::default();

        // URI scheme: *( ALPHA / DIGIT / "+" / "-" / "." ) ":"
        let scheme_len = cur
            .bytes()
            .take_while(|&b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
            .count();
        if cur.as_bytes().get(scheme_len) == Some(&b':') {
            url.protocol = Some(cur[..scheme_len].to_string());
            cur = &cur[scheme_len + 1..];
        }

        // Fragment: '#'
        if let Some(idx) = cur.find('#') {
            let frag = &cur[idx + 1..];
            cur = &cur[..idx];
            if uri_component_validate(frag, b"/?") {
                url.fragment = Some(frag.to_string());
            }
        }

        // Query parameters: '?'
        if let Some(idx) = cur.find('?') {
            let opt = &cur[idx + 1..];
            cur = &cur[..idx];
            if !uri_component_validate(opt, b":@/?") {
                return Err(VlcError::InvalidArg(format!("invalid query in URL: {input}")));
            }
            url.option = Some(opt.to_string());
        }

        // Authority: "//"
        if let Some(after_slashes) = cur.strip_prefix("//") {
            let (authority, path) = match after_slashes.find('/') {
                Some(idx) => (&after_slashes[..idx], Some(&after_slashes[idx..])),
                None => (after_slashes, None),
            };

            let host_port = match authority.rfind('@') {
                Some(at_idx) => {
                    let userinfo = &authority[..at_idx];
                    let rest = &authority[at_idx + 1..];
                    match userinfo.find(':') {
                        Some(colon_idx) => {
                            let user_dec = uri_decode(&userinfo[..colon_idx]).ok_or_else(|| {
                                VlcError::InvalidArg(format!("invalid username encoding: {input}"))
                            })?;
                            let pass_dec =
                                uri_decode(&userinfo[colon_idx + 1..]).ok_or_else(|| {
                                    VlcError::InvalidArg(format!(
                                        "invalid password encoding: {input}"
                                    ))
                                })?;
                            url.username = Some(user_dec);
                            url.password = Some(pass_dec);
                        }
                        None => {
                            let user_dec = uri_decode(userinfo).ok_or_else(|| {
                                VlcError::InvalidArg(format!("invalid username encoding: {input}"))
                            })?;
                            url.username = Some(user_dec);
                        }
                    }
                    rest
                }
                None => authority,
            };

            let (host_str, port_str) = if let Some(after_open) = host_port.strip_prefix('[') {
                if let Some(close_idx) = after_open.rfind(']') {
                    let inner = &after_open[..close_idx];
                    let trailing = &after_open[close_idx + 1..];
                    let port_part = trailing.strip_prefix(':');
                    (inner.to_string(), port_part)
                } else {
                    match host_port.find(':') {
                        Some(c) => {
                            let h = uri_decode(&host_port[..c]).ok_or_else(|| {
                                VlcError::InvalidArg(format!("invalid host encoding: {input}"))
                            })?;
                            (h, Some(&host_port[c + 1..]))
                        }
                        None => {
                            let h = uri_decode(host_port).ok_or_else(|| {
                                VlcError::InvalidArg(format!("invalid host encoding: {input}"))
                            })?;
                            (h, None)
                        }
                    }
                }
            } else {
                match host_port.find(':') {
                    Some(c) => {
                        let h = uri_decode(&host_port[..c]).ok_or_else(|| {
                            VlcError::InvalidArg(format!("invalid host encoding: {input}"))
                        })?;
                        (h, Some(&host_port[c + 1..]))
                    }
                    None => {
                        let h = uri_decode(host_port).ok_or_else(|| {
                            VlcError::InvalidArg(format!("invalid host encoding: {input}"))
                        })?;
                        (h, None)
                    }
                }
            };

            if !uri_host_validate(&host_str) {
                return Err(VlcError::InvalidArg(format!("invalid host in URL: {input}")));
            }
            url.host = Some(host_str);

            if let Some(p) = port_str.filter(|p| !p.is_empty()) {
                if !p.bytes().all(|b| b.is_ascii_digit()) {
                    return Err(VlcError::InvalidArg(format!("invalid port in URL: {input}")));
                }
                url.port = p.parse::<u32>().map_err(|_| {
                    VlcError::InvalidArg(format!("port out of range in URL: {input}"))
                })?;
            }

            if let Some(p) = path {
                url.path = Some(p.to_string());
            }
        } else {
            url.path = Some(cur.to_string());
        }

        if let Some(ref path) = url.path {
            if !uri_path_validate(path) {
                return Err(VlcError::InvalidArg(format!("invalid path in URL: {input}")));
            }
        }

        Ok(url)
    }

    /// Composes a URI literal string from decomposed fields (`vlc_uri_compose`).
    pub fn compose(&self) -> String {
        let mut out = String::new();

        if let Some(ref proto) = self.protocol {
            out.push_str(proto);
            out.push(':');
        }

        if let Some(ref host) = self.host {
            out.push_str("//");

            if let Some(ref user) = self.username {
                out.push_str(&uri_encode(user));
                if let Some(ref pass) = self.password {
                    out.push(':');
                    out.push_str(&uri_encode(pass));
                }
                out.push('@');
            }

            if host.contains(':') {
                out.push('[');
                out.push_str(host);
                out.push(']');
            } else {
                out.push_str(host);
            }

            if self.port != 0 {
                out.push(':');
                out.push_str(&self.port.to_string());
            }
        }

        if let Some(ref path) = self.path {
            out.push_str(path);
        }
        if let Some(ref opt) = self.option {
            out.push('?');
            out.push_str(opt);
        }
        if let Some(ref frag) = self.fragment {
            out.push('#');
            out.push_str(frag);
        }

        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Mountpoint {
    mrl: String,
    url: VlcUrl,
}

impl Mountpoint {
    fn new(mrl: String) -> VlcResult<Self> {
        let url = VlcUrl::parse(&mrl)?;
        Ok(Self { mrl, url })
    }
}

/// Media library network / service-discovery device (`vlc::medialibrary::SDDevice`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SDDevice {
    uuid: String,
    mountpoints: Vec<Mountpoint>,
    scheme: String,
    removable: bool,
    is_network: bool,
}

impl SDDevice {
    /// Constructs a new `SDDevice`.
    pub fn new(
        uuid: impl Into<String>,
        scheme: impl Into<String>,
        removable: bool,
        is_network: bool,
    ) -> Self {
        Self {
            uuid: uuid.into(),
            mountpoints: Vec::new(),
            scheme: scheme.into(),
            removable,
            is_network,
        }
    }

    pub fn uuid(&self) -> &str {
        &self.uuid
    }

    pub fn is_removable(&self) -> bool {
        self.removable
    }

    pub fn is_present(&self) -> bool {
        !self.mountpoints.is_empty()
    }

    pub fn is_network(&self) -> bool {
        self.is_network
    }

    pub fn mountpoints(&self) -> Vec<String> {
        self.mountpoints.iter().map(|m| m.mrl.clone()).collect()
    }

    /// Registers a mountpoint MRL, ensuring a trailing `/` and ignoring duplicates or invalid URLs.
    pub fn add_mountpoint(&mut self, mrl: impl Into<String>) {
        let mut mrl = mrl.into();
        // Ensure the mountpoint always ends with a '/' to avoid mismatch between
        // smb://foo and smb://foo/
        if !mrl.ends_with('/') {
            mrl.push('/');
        }
        if self.mountpoints.iter().any(|mp| mp.mrl == mrl) {
            return;
        }
        if let Ok(mp) = Mountpoint::new(mrl) {
            self.mountpoints.push(mp);
        }
    }

    /// Removes a previously registered mountpoint MRL (normalizing trailing `/`).
    pub fn remove_mountpoint(&mut self, cmrl: &str) {
        let mrl = if cmrl.ends_with('/') {
            cmrl.to_string()
        } else {
            format!("{cmrl}/")
        };
        if let Some(pos) = self.mountpoints.iter().position(|mp| mp.mrl == mrl) {
            self.mountpoints.remove(pos);
        }
    }

    /// Checks whether `mrl` matches one of this device's mountpoints, returning
    /// `(true, matched_mountpoint_mrl)` on match or `(false, "")` otherwise.
    pub fn matches_mountpoint(&self, mrl: &str) -> (bool, String) {
        let Ok(probed_url) = VlcUrl::parse(mrl) else {
            return (false, String::new());
        };

        for m in &self.mountpoints {
            if !eq_ignore_ascii_case_opt(probed_url.protocol.as_deref(), m.url.protocol.as_deref())
            {
                continue;
            }
            if !eq_ignore_ascii_case_opt(probed_url.host.as_deref(), m.url.host.as_deref()) {
                continue;
            }
            // Ignore path for plain network hosts, i.e. without any path specified
            if let (Some(mp_path), Some(probed_path)) =
                (m.url.path.as_deref(), probed_url.path.as_deref())
            {
                if !mp_path.is_empty() && !starts_with_ignore_ascii_case(probed_path, mp_path) {
                    continue;
                }
            }
            if probed_url.port != m.url.port {
                let default_port = match probed_url.protocol.as_deref() {
                    Some(p) if p.eq_ignore_ascii_case("smb") => SMB_DEFAULT_PORT,
                    _ => 0,
                };
                if default_port != 0 {
                    if probed_url.port != 0
                        && probed_url.port != default_port
                        && m.url.port != 0
                        && m.url.port != default_port
                    {
                        continue;
                    }
                    let mut url = m.url.clone();
                    url.port = probed_url.port;
                    let tmp_url = url.compose();
                    return (true, tmp_url);
                }
                continue;
            }
            return (true, m.mrl.clone());
        }
        (false, String::new())
    }

    /// Strips the matching mountpoint prefix from `absolute_mrl`, or returns `absolute_mrl` unchanged.
    pub fn relative_mrl(&self, absolute_mrl: &str) -> String {
        let (matched, mountpoint) = self.matches_mountpoint(absolute_mrl);
        if !matched {
            return absolute_mrl.to_string();
        }
        absolute_mrl
            .get(mountpoint.len()..)
            .unwrap_or("")
            .to_string()
    }

    /// Reconstructs an absolute MRL from the device's primary mountpoint and `relative_mrl`.
    pub fn absolute_mrl(&self, relative_mrl: &str) -> String {
        assert!(!self.mountpoints.is_empty());
        format!("{}{}", self.mountpoints[0].mrl, relative_mrl)
    }

    /// Checked variant of [`SDDevice::absolute_mrl`] returning an error when not present.
    pub fn try_absolute_mrl(&self, relative_mrl: &str) -> VlcResult<String> {
        let first = self
            .mountpoints
            .first()
            .ok_or_else(|| VlcError::NotFound("device has no active mountpoints".into()))?;
        Ok(format!("{}{}", first.mrl, relative_mrl))
    }

    pub fn scheme(&self) -> &str {
        &self.scheme
    }
}

impl IDevice for SDDevice {
    fn uuid(&self) -> &str {
        self.uuid()
    }

    fn is_removable(&self) -> bool {
        self.is_removable()
    }

    fn is_present(&self) -> bool {
        self.is_present()
    }

    fn is_network(&self) -> bool {
        self.is_network()
    }

    fn mountpoints(&self) -> Vec<String> {
        self.mountpoints()
    }

    fn add_mountpoint(&mut self, mrl: String) {
        self.add_mountpoint(mrl);
    }

    fn remove_mountpoint(&mut self, mrl: &str) {
        self.remove_mountpoint(mrl);
    }

    fn matches_mountpoint(&self, mrl: &str) -> (bool, String) {
        self.matches_mountpoint(mrl)
    }

    fn relative_mrl(&self, absolute_mrl: &str) -> String {
        self.relative_mrl(absolute_mrl)
    }

    fn absolute_mrl(&self, relative_mrl: &str) -> String {
        self.absolute_mrl(relative_mrl)
    }

    fn scheme(&self) -> &str {
        self.scheme()
    }
}

fn eq_ignore_ascii_case_opt(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
        (None, None) => true,
        _ => false,
    }
}

fn starts_with_ignore_ascii_case(haystack: &str, prefix: &str) -> bool {
    haystack
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
}

fn is_uri_safe(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~')
}

fn is_uri_subdelim(b: u8) -> bool {
    matches!(
        b,
        b'!' | b'$' | b'&' | b'\'' | b'(' | b')' | b'*' | b'+' | b',' | b';' | b'='
    )
}

fn uri_component_validate(s: &str, extras: &[u8]) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if is_uri_safe(b) || is_uri_subdelim(b) || extras.contains(&b) {
            i += 1;
        } else if b == b'%' {
            if i + 2 >= bytes.len()
                || !bytes[i + 1].is_ascii_hexdigit()
                || !bytes[i + 2].is_ascii_hexdigit()
            {
                return false;
            }
            i += 3;
        } else {
            return false;
        }
    }
    true
}

fn uri_host_validate(s: &str) -> bool {
    uri_component_validate(s, b":")
}

fn uri_path_validate(s: &str) -> bool {
    uri_component_validate(s, b"/@:[]")
}

fn iri_to_uri(s: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        if b >= 0x80 {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        } else {
            out.push(b as char);
        }
    }
    out
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn uri_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn uri_encode(s: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        if is_uri_safe(b) {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mountpoint_lifecycle_and_normalization() {
        let mut dev = SDDevice::new("uuid-nas-1", "smb://", false, true);
        assert_eq!(dev.uuid(), "uuid-nas-1");
        assert_eq!(dev.scheme(), "smb://");
        assert!(!dev.is_removable());
        assert!(dev.is_network());
        assert!(!dev.is_present());

        dev.add_mountpoint("smb://nas.local/media");
        dev.add_mountpoint("smb://nas.local/media/"); // duplicate after trailing '/' normalization
        assert!(dev.is_present());
        assert_eq!(dev.mountpoints(), vec!["smb://nas.local/media/"]);

        dev.remove_mountpoint("smb://nas.local/media");
        assert!(!dev.is_present());
        assert!(dev.mountpoints().is_empty());
    }

    #[test]
    fn matches_mountpoint_and_mrl_conversions() {
        let mut dev = SDDevice::new("uuid-1", "smb://", false, true);
        dev.add_mountpoint("smb://FileServer/Movies");

        let (matched, mp) = dev.matches_mountpoint("SMB://fileserver/movies/Action/film.mkv");
        assert!(matched);
        assert_eq!(mp, "smb://FileServer/Movies/");

        assert_eq!(
            dev.relative_mrl("smb://FileServer/Movies/Action/film.mkv"),
            "Action/film.mkv"
        );
        assert_eq!(
            dev.absolute_mrl("Action/film.mkv"),
            "smb://FileServer/Movies/Action/film.mkv"
        );

        let (other_host, _) = dev.matches_mountpoint("smb://OtherServer/Movies/film.mkv");
        assert!(!other_host);
        assert_eq!(
            dev.relative_mrl("smb://OtherServer/Movies/film.mkv"),
            "smb://OtherServer/Movies/film.mkv"
        );
    }

    #[test]
    fn smb_default_port_445_matching() {
        let mut dev = SDDevice::new("uuid-smb", "smb://", false, true);
        dev.add_mountpoint("smb://nas/");

        let (matched, mp) = dev.matches_mountpoint("smb://nas:445/share/track.flac");
        assert!(matched);
        assert_eq!(mp, "smb://nas:445/");
        assert_eq!(
            dev.relative_mrl("smb://nas:445/share/track.flac"),
            "share/track.flac"
        );

        // Non-SMB scheme does not treat port 445 as default
        let mut sftp = SDDevice::new("uuid-sftp", "sftp://", false, true);
        sftp.add_mountpoint("sftp://nas/");
        assert_eq!(
            sftp.matches_mountpoint("sftp://nas:445/share/track.flac"),
            (false, String::new())
        );
    }

    #[test]
    fn invalid_urls_and_ipv6_userinfo_compose() {
        let mut dev = SDDevice::new("uuid-v6", "http://", false, true);
        dev.add_mountpoint("http://[invalid host");
        assert!(!dev.is_present());
        assert_eq!(dev.matches_mountpoint("http://bad host/a"), (false, String::new()));

        let parsed = VlcUrl::parse("smb://user%20name:p%40ss@[::1]:445/share/").unwrap();
        assert_eq!(parsed.username.as_deref(), Some("user name"));
        assert_eq!(parsed.password.as_deref(), Some("p@ss"));
        assert_eq!(parsed.host.as_deref(), Some("::1"));
        assert_eq!(parsed.port, 445);
        assert_eq!(
            parsed.compose(),
            "smb://user%20name:p%40ss@[::1]:445/share/"
        );
    }

    #[test]
    fn trait_object_and_checked_absolute_mrl() {
        let mut dev = SDDevice::new("uuid-trait", "nfs://", true, true);
        assert!(dev.try_absolute_mrl("clip.mp4").is_err());

        {
            let iface: &mut dyn IDevice = &mut dev;
            iface.add_mountpoint("nfs://storage/export".to_string());
            assert!(iface.is_present());
            assert_eq!(iface.absolute_mrl("clip.mp4"), "nfs://storage/export/clip.mp4");
        }
        assert_eq!(dev.try_absolute_mrl("clip.mp4").unwrap(), "nfs://storage/export/clip.mp4");
    }
}
