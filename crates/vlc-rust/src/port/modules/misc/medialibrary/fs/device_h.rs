//! Pure-Rust port of `videolan/vlc` `modules/misc/medialibrary/fs/device.h`
//! (with companion inline semantics from `device.cpp` and `vlc::url`).
//!
//! Upstream file: `modules/misc/medialibrary/fs/device.h`
//! Copyright (C) 2018 VLC authors, VideoLAN and VideoLabs
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (`LGPL-2.1-or-later`).

use crate::prelude::*;

/// Rust interface mirroring `::medialibrary::fs::IDevice`.
pub trait IDevice {
    /// Returns the unique identifier of this device.
    fn uuid(&self) -> &str;
    /// Returns `true` if the device is removable media.
    fn is_removable(&self) -> bool;
    /// Returns `true` if the device currently has at least one mountpoint.
    fn is_present(&self) -> bool;
    /// Returns `true` if the device represents a network share/service.
    fn is_network(&self) -> bool;
    /// Returns the list of currently registered mountpoint MRLs.
    fn mountpoints(&self) -> Vec<String>;
    /// Registers a mountpoint MRL, normalizing a trailing `/` and ignoring duplicates or invalid URLs.
    fn add_mountpoint(&mut self, mrl: String);
    /// Removes a mountpoint MRL (normalizing a trailing `/`).
    fn remove_mountpoint(&mut self, mrl: &str);
    /// Checks whether `mrl` matches any mountpoint of this device, returning `(matched, matched_mountpoint)`.
    fn matches_mountpoint(&self, mrl: &str) -> (bool, String);
    /// Converts an `absolute_mrl` on this device to a path relative to its matching mountpoint.
    fn relative_mrl(&self, absolute_mrl: &str) -> String;
    /// Converts a `relative_mrl` back into an absolute MRL using the primary mountpoint.
    fn absolute_mrl(&self, relative_mrl: &str) -> String;
    /// Returns the URI scheme associated with this device (e.g. `"smb"`, `"file"`).
    fn scheme(&self) -> &str;
}

/// Pure-Rust representation of `vlc_url_t` / `vlc::url` used by `SDDevice::Mountpoint`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcUrl {
    pub protocol: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub host: String,
    pub port: u16,
    pub path: String,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

impl VlcUrl {
    /// Parses a URI/MRL string into its structured components (mirroring `vlc::url{ mrl }`).
    pub fn parse(input: &str) -> VlcResult<Self> {
        let (before_frag, fragment) = match input.split_once('#') {
            Some((head, frag)) => (head, Some(frag.to_string())),
            None => (input, None),
        };
        let (before_query, query) = match before_frag.split_once('?') {
            Some((head, q)) => (head, Some(q.to_string())),
            None => (before_frag, None),
        };
        let (protocol, rest) = before_query
            .split_once("://")
            .ok_or_else(|| VlcError::InvalidArg(format!("missing scheme separator in URL: {input}")))?;

        if protocol.is_empty()
            || !protocol
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
        {
            return Err(VlcError::InvalidArg(format!(
                "invalid protocol in URL: {input}"
            )));
        }

        let (authority, path) = match rest.find('/') {
            Some(idx) => (&rest[..idx], rest[idx..].to_string()),
            None => (rest, String::new()),
        };

        let (userinfo, hostport) = match authority.rsplit_once('@') {
            Some((u, hp)) => (Some(u), hp),
            None => (None, authority),
        };

        let (username, password) = match userinfo {
            Some(u) => match u.split_once(':') {
                Some((user, pass)) => (Some(user.to_string()), Some(pass.to_string())),
                None => (Some(u.to_string()), None),
            },
            None => (None, None),
        };

        let (host, port) = parse_host_port(hostport, input)?;

        Ok(Self {
            protocol: protocol.to_string(),
            username,
            password,
            host,
            port,
            path,
            query,
            fragment,
        })
    }

    /// Reconstructs a URI string from its parsed components (mirroring `vlc_uri_compose`).
    pub fn compose(&self) -> String {
        let mut out = String::new();
        out.push_str(&self.protocol);
        out.push_str("://");

        if let Some(user) = &self.username {
            out.push_str(user);
            if let Some(pass) = &self.password {
                out.push(':');
                out.push_str(pass);
            }
            out.push('@');
        }

        if self.host.contains(':') {
            out.push('[');
            out.push_str(&self.host);
            out.push(']');
        } else {
            out.push_str(&self.host);
        }

        if self.port != 0 {
            out.push(':');
            out.push_str(&self.port.to_string());
        }

        out.push_str(&self.path);

        if let Some(q) = &self.query {
            out.push('?');
            out.push_str(q);
        }
        if let Some(f) = &self.fragment {
            out.push('#');
            out.push_str(f);
        }
        out
    }
}

fn parse_host_port(hostport: &str, full_input: &str) -> VlcResult<(String, u16)> {
    if let Some(after_bracket) = hostport.strip_prefix('[') {
        let close = after_bracket.find(']').ok_or_else(|| {
            VlcError::InvalidArg(format!("unclosed IPv6 host in URL: {full_input}"))
        })?;
        let host = &after_bracket[..close];
        let trailing = &after_bracket[close + 1..];
        let port = if trailing.is_empty() {
            0
        } else if let Some(port_str) = trailing.strip_prefix(':') {
            parse_port(port_str, full_input)?
        } else {
            return Err(VlcError::InvalidArg(format!(
                "invalid host/port suffix in URL: {full_input}"
            )));
        };
        return Ok((host.to_string(), port));
    }

    match hostport.split_once(':') {
        Some((host, port_str)) => {
            let port = parse_port(port_str, full_input)?;
            Ok((host.to_string(), port))
        }
        None => Ok((hostport.to_string(), 0)),
    }
}

fn parse_port(port_str: &str, full_input: &str) -> VlcResult<u16> {
    if port_str.is_empty() {
        return Ok(0);
    }
    port_str
        .parse::<u16>()
        .map_err(|_| VlcError::InvalidArg(format!("invalid port in URL: {full_input}")))
}

/// Mountpoint entry stored internally by [`SdDevice`] (`SDDevice::Mountpoint`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mountpoint {
    pub mrl: String,
    pub url: VlcUrl,
}

impl Mountpoint {
    /// Creates a new [`Mountpoint`] by parsing `mrl` as a [`VlcUrl`].
    pub fn new(mrl: String) -> VlcResult<Self> {
        let url = VlcUrl::parse(&mrl)?;
        Ok(Self { mrl, url })
    }
}

/// Media library network / service-discovery device (`vlc::medialibrary::SDDevice`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SdDevice {
    m_uuid: String,
    m_mountpoints: Vec<Mountpoint>,
    m_scheme: String,
    m_removable: bool,
    m_is_network: bool,
}

/// Type alias preserving the exact upstream C++ symbol name `SDDevice`.
pub type SDDevice = SdDevice;

impl SdDevice {
    /// Constructs a new `SDDevice` with the given UUID, URI scheme, removability, and network flag.
    pub fn new(
        uuid: impl Into<String>,
        scheme: impl Into<String>,
        removable: bool,
        is_network: bool,
    ) -> Self {
        Self {
            m_uuid: uuid.into(),
            m_mountpoints: Vec::new(),
            m_scheme: scheme.into(),
            m_removable: removable,
            m_is_network: is_network,
        }
    }

    /// Returns the device UUID (`SDDevice::uuid()`).
    pub fn uuid(&self) -> &str {
        &self.m_uuid
    }

    /// Returns whether the device is removable (`SDDevice::isRemovable()`).
    pub fn is_removable(&self) -> bool {
        self.m_removable
    }

    /// Returns `true` when at least one mountpoint is present (`SDDevice::isPresent()`).
    pub fn is_present(&self) -> bool {
        !self.m_mountpoints.is_empty()
    }

    /// Returns whether the device is a network device (`SDDevice::isNetwork()`).
    pub fn is_network(&self) -> bool {
        self.m_is_network
    }

    /// Returns all mountpoint MRL strings (`SDDevice::mountpoints()`).
    pub fn mountpoints(&self) -> Vec<String> {
        self.m_mountpoints.iter().map(|m| m.mrl.clone()).collect()
    }

    /// Adds a mountpoint MRL, ensuring a trailing `/` and ignoring duplicates or invalid URLs.
    pub fn add_mountpoint(&mut self, mut mrl: String) {
        if !mrl.ends_with('/') {
            mrl.push('/');
        }
        if self.m_mountpoints.iter().any(|mp| mp.mrl == mrl) {
            return;
        }
        if let Ok(mp) = Mountpoint::new(mrl) {
            self.m_mountpoints.push(mp);
        }
    }

    /// Removes the matching mountpoint MRL (normalizing a trailing `/`).
    pub fn remove_mountpoint(&mut self, cmrl: &str) {
        let mut mrl = cmrl.to_string();
        if !mrl.ends_with('/') {
            mrl.push('/');
        }
        if let Some(pos) = self.m_mountpoints.iter().position(|mp| mp.mrl == mrl) {
            self.m_mountpoints.remove(pos);
        }
    }

    /// Tests whether `mrl` matches one of this device's mountpoints (`SDDevice::matchesMountpoint`).
    pub fn matches_mountpoint(&self, mrl: &str) -> (bool, String) {
        let Ok(probed_url) = VlcUrl::parse(mrl) else {
            return (false, String::new());
        };

        for m in &self.m_mountpoints {
            if !probed_url.protocol.eq_ignore_ascii_case(&m.url.protocol) {
                continue;
            }
            if !probed_url.host.eq_ignore_ascii_case(&m.url.host) {
                continue;
            }
            // Ignore path for plain network hosts, i.e. without any path specified.
            if !m.url.path.is_empty() {
                let Some(prefix) = probed_url.path.as_bytes().get(..m.url.path.len()) else {
                    continue;
                };
                if !prefix.eq_ignore_ascii_case(m.url.path.as_bytes()) {
                    continue;
                }
            }
            if probed_url.port != m.url.port {
                let default_port: u16 = if probed_url.protocol.eq_ignore_ascii_case("smb") {
                    445
                } else {
                    0
                };
                if default_port != 0 {
                    if (probed_url.port != 0 && probed_url.port != default_port)
                        || (m.url.port != 0 && m.url.port != default_port)
                    {
                        continue;
                    }
                    let mut url = m.url.clone();
                    url.port = probed_url.port;
                    return (true, url.compose());
                }
                continue;
            }
            return (true, m.mrl.clone());
        }

        (false, String::new())
    }

    /// Strips the matched mountpoint prefix from `absolute_mrl` (`SDDevice::relativeMrl`).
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

    /// Prepends the primary mountpoint to `relative_mrl` (`SDDevice::absoluteMrl`).
    ///
    /// # Panics
    /// Panics if the device has no mountpoints (matching upstream `assert(!m_mountpoints.empty())`).
    pub fn absolute_mrl(&self, relative_mrl: &str) -> String {
        assert!(
            !self.m_mountpoints.is_empty(),
            "SDDevice::absolute_mrl called with no mountpoints"
        );
        format!("{}{}", self.m_mountpoints[0].mrl, relative_mrl)
    }

    /// Checked variant of [`Self::absolute_mrl`] returning `VlcError::NotFound` if not present.
    pub fn try_absolute_mrl(&self, relative_mrl: &str) -> VlcResult<String> {
        let first = self
            .m_mountpoints
            .first()
            .ok_or_else(|| VlcError::NotFound("device has no mountpoints".to_string()))?;
        Ok(format!("{}{}", first.mrl, relative_mrl))
    }

    /// Returns the device URI scheme (`SDDevice::scheme()`).
    pub fn scheme(&self) -> &str {
        &self.m_scheme
    }
}

impl IDevice for SdDevice {
    fn uuid(&self) -> &str {
        SdDevice::uuid(self)
    }

    fn is_removable(&self) -> bool {
        SdDevice::is_removable(self)
    }

    fn is_present(&self) -> bool {
        SdDevice::is_present(self)
    }

    fn is_network(&self) -> bool {
        SdDevice::is_network(self)
    }

    fn mountpoints(&self) -> Vec<String> {
        SdDevice::mountpoints(self)
    }

    fn add_mountpoint(&mut self, mrl: String) {
        SdDevice::add_mountpoint(self, mrl);
    }

    fn remove_mountpoint(&mut self, mrl: &str) {
        SdDevice::remove_mountpoint(self, mrl);
    }

    fn matches_mountpoint(&self, mrl: &str) -> (bool, String) {
        SdDevice::matches_mountpoint(self, mrl)
    }

    fn relative_mrl(&self, absolute_mrl: &str) -> String {
        SdDevice::relative_mrl(self, absolute_mrl)
    }

    fn absolute_mrl(&self, relative_mrl: &str) -> String {
        SdDevice::absolute_mrl(self, relative_mrl)
    }

    fn scheme(&self) -> &str {
        SdDevice::scheme(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sd_device_basics_and_mountpoints() {
        let mut dev = SDDevice::new("uuid-123", "smb", true, true);
        assert_eq!(dev.uuid(), "uuid-123");
        assert_eq!(dev.scheme(), "smb");
        assert!(dev.is_removable());
        assert!(dev.is_network());
        assert!(!dev.is_present());

        dev.add_mountpoint("smb://nas.local/media".to_string());
        dev.add_mountpoint("smb://nas.local/media/".to_string());
        dev.add_mountpoint("not-a-valid-url".to_string());

        assert!(dev.is_present());
        assert_eq!(dev.mountpoints(), vec!["smb://nas.local/media/".to_string()]);

        dev.remove_mountpoint("smb://nas.local/media");
        assert!(!dev.is_present());
        assert!(dev.mountpoints().is_empty());
    }

    #[test]
    fn test_matches_mountpoint_case_and_smb_default_port() {
        let mut dev: Box<dyn IDevice> = Box::new(SdDevice::new("uuid-smb", "smb", false, true));
        dev.add_mountpoint("smb://FileServer/Movies".to_string());

        let (matched, mp) = dev.matches_mountpoint("SMB://fileserver/movies/Action/clip.mkv");
        assert!(matched);
        assert_eq!(mp, "smb://FileServer/Movies/");

        let (matched_port, mp_port) =
            dev.matches_mountpoint("smb://fileserver:445/movies/Action/clip.mkv");
        assert!(matched_port);
        assert_eq!(mp_port, "smb://FileServer:445/Movies/");

        let (matched_bad_port, _) =
            dev.matches_mountpoint("smb://fileserver:1445/movies/Action/clip.mkv");
        assert!(!matched_bad_port);
    }

    #[test]
    fn test_relative_and_absolute_mrl_roundtrip() {
        let mut dev = SdDevice::new("uuid-rel", "smb", false, true);
        assert!(dev.try_absolute_mrl("a/b.mp4").is_err());

        dev.add_mountpoint("smb://host/share".to_string());
        let rel = dev.relative_mrl("smb://host/share/folder/song.flac");
        assert_eq!(rel, "folder/song.flac");
        assert_eq!(
            dev.absolute_mrl(&rel),
            "smb://host/share/folder/song.flac"
        );
        assert_eq!(
            dev.relative_mrl("http://other/file.mp4"),
            "http://other/file.mp4"
        );
    }

    #[test]
    fn test_vlc_url_parse_and_compose() {
        let url = VlcUrl::parse("https://alice:secret@[::1]:8443/a/b?k=v#frag").unwrap();
        assert_eq!(url.protocol, "https");
        assert_eq!(url.username.as_deref(), Some("alice"));
        assert_eq!(url.password.as_deref(), Some("secret"));
        assert_eq!(url.host, "::1");
        assert_eq!(url.port, 8443);
        assert_eq!(url.path, "/a/b");
        assert_eq!(url.query.as_deref(), Some("k=v"));
        assert_eq!(url.fragment.as_deref(), Some("frag"));
        assert_eq!(
            url.compose(),
            "https://alice:secret@[::1]:8443/a/b?k=v#frag"
        );

        let local = VlcUrl::parse("file:///mnt/usb/").unwrap();
        assert_eq!(local.protocol, "file");
        assert_eq!(local.host, "");
        assert_eq!(local.path, "/mnt/usb/");
        assert_eq!(local.compose(), "file:///mnt/usb/");
    }
}
