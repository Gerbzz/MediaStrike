//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/upnp.cpp`
//! (and its paired header declarations in `modules/services_discovery/upnp.hpp`).
//!
//! # Upstream Provenance
//! - Source: `videolan/vlc` — `modules/services_discovery/upnp.cpp` (~1648 LOC)
//! - License: GNU Lesser General Public License v2.1 or later
//!   (`LGPL-2.1-or-later`), compatible with `GPL-2.0-or-later`
//! - Original Authors: Rémi Denis-Courmont, Christian Henz, Mirsal Ennaime,
//!   Hugo Beauzée-Luyssen, Shaleen Jain, William Ung, Felix Paul Kühne,
//!   Bastien Penavayre, Andreas Krug, and VLC contributors.
//!
//! # Architecture
//! This module implements the four submodules registered by `upnp.cpp`:
//! - [`sd`]: UPnP/SAT>IP Services Discovery (`MediaServerDesc`, `MediaServerList`,
//!   icon selection, SAT>IP M3U discovery, and SSDP event handling).
//! - [`access`]: UPnP ContentDirectory browsing (`ItemDescriptionHolder`,
//!   `UpnpI11eCb`, `MediaServer`, DIDL-Lite parsing, and paginated `Browse`).
//! - [`rd`]: UPnP/DLNA Renderer Discovery (`MediaRendererDesc`,
//!   `MediaRendererList`, and `dlna://` MRL synthesis).
//! - Self-contained pure-Rust XML/DIDL-Lite parser, URL parser/resolver, and
//!   URI percent-coding helpers mirroring `ixml` and `vlc_url` usage in `upnp.cpp`.

#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

// ---------------------------------------------------------------------------
// Module Constants & Descriptor Metadata
// ---------------------------------------------------------------------------

/// UPnP MediaServer device type URN.
pub const MEDIA_SERVER_DEVICE_TYPE: &str = "urn:schemas-upnp-org:device:MediaServer:1";
/// UPnP MediaRenderer device type URN.
pub const MEDIA_RENDERER_DEVICE_TYPE: &str = "urn:schemas-upnp-org:device:MediaRenderer:1";
/// UPnP ContentDirectory service type URN.
pub const CONTENT_DIRECTORY_SERVICE_TYPE: &str =
    "urn:schemas-upnp-org:service:ContentDirectory:1";
/// SAT>IP Server device type URN.
pub const SATIP_SERVER_DEVICE_TYPE: &str = "urn:ses-com:device:SatIPServer:1";

/// Search timeout (seconds) used for Renderer Discovery `UpnpSearchAsync`.
pub const UPNP_SEARCH_TIMEOUT_SECONDS: u32 = 15;
/// Search timeout (seconds) used for Services Discovery `UpnpSearchAsync`.
pub const UPNP_SD_SEARCH_TIMEOUT_SECONDS: u32 = 5;
/// Default local HTTP port for DLNA stream output.
pub const HTTP_PORT: u16 = 7070;
/// Default page size used by `MediaServer::fetch_contents`.
pub const DEFAULT_BROWSE_REQUESTED_COUNT: usize = 5000;
/// Indefinite duration sentinel (`INPUT_DURATION_INDEFINITE` in VLC).
pub const INPUT_DURATION_INDEFINITE: VlcTick = -1;

/// Configuration option & UI description strings from `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "UPnP";
pub const MODULE_DESCRIPTION: &str = "Universal Plug'n'Play";
pub const RD_MODULE_DESCRIPTION: &str = "UPnP Renderer Discovery";
pub const DLNA_MODULE_SHORTNAME: &str = "dlna";
pub const DLNA_MODULE_DESCRIPTION: &str = "UPnP/DLNA stream output";
pub const SOUT_CFG_PREFIX: &str = "sout-dlna-";

pub const SATIP_CHANNEL_LIST_URL_TEXT: &str = "Custom SAT>IP channel list URL";
pub const HTTP_PORT_TEXT: &str = "HTTP port";
pub const HTTP_PORT_LONGTEXT: &str =
    "This sets the HTTP port of the local server used to stream the media to the UPnP Renderer.";
pub const HAS_VIDEO_TEXT: &str = "Video";
pub const HAS_VIDEO_LONGTEXT: &str = "The UPnP Renderer can receive video.";
pub const IP_ADDR_TEXT: &str = "IP Address";
pub const IP_ADDR_LONGTEXT: &str = "IP Address of the UPnP Renderer.";
pub const PORT_TEXT: &str = "UPnP Renderer port";
pub const PORT_LONGTEXT: &str = "The port used to talk to the UPnP Renderer.";
pub const BASE_URL_TEXT: &str = "base URL";
pub const BASE_URL_LONGTEXT: &str =
    "The base Url relative to which all other UPnP operations must be called";
pub const URL_TEXT: &str = "description URL";
pub const URL_LONGTEXT: &str =
    "The Url used to get the xml descriptor of the UPnP Renderer";

/// VLC renderer capability flag: audio supported.
pub const VLC_RENDERER_CAN_AUDIO: i32 = 0x0001;
/// VLC renderer capability flag: video supported.
pub const VLC_RENDERER_CAN_VIDEO: i32 = 0x0002;
/// Default DLNA renderer flags (`3 = audio | video`, passed to `vlc_renderer_item_new`).
pub const DLNA_RENDERER_DEFAULT_FLAGS: i32 = VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO;

/// Access shortcuts registered by the UPnP access submodule.
pub const ACCESS_SHORTCUTS: [&str; 2] = ["upnp", "upnps"];

// ---------------------------------------------------------------------------
// UPnP Event Types & Payloads (libupnp model)
// ---------------------------------------------------------------------------

/// `Upnp_EventType` variants handled by `upnp.cpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum UpnpEventType {
    DiscoveryAdvertisementAlive,
    DiscoveryAdvertisementByeBye,
    DiscoverySearchResult,
    DiscoverySearchTimeout,
    ControlActionComplete,
    EventReceived,
    EventSubscribeComplete,
    EventAutorenewalFailed,
    EventSubscriptionExpired,
    Unknown(i32),
}

/// Discovery event metadata (`UpnpDiscovery`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UpnpDiscoveryEvent {
    pub location: String,
    pub device_id: String,
}

/// Action completion payload (`UpnpActionComplete`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UpnpActionCompleteEvent {
    pub action_result: Option<XmlElement>,
}

/// Typed payload accompanying [`UpnpEventType`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum UpnpEvent {
    Discovery(UpnpDiscoveryEvent),
    ActionComplete(UpnpActionCompleteEvent),
    Empty,
}

/// Listener interface (`UpnpInstanceWrapper::Listener`).
pub trait UpnpListener {
    fn on_event(
        &mut self,
        event_type: UpnpEventType,
        event: &UpnpEvent,
        user_data: &str,
    ) -> VlcResult<()>;
}

/// Pure-Rust abstraction over UPnP network/SDK calls (`UpnpDownloadXmlDoc`,
/// `UpnpSendActionAsync`, `UpnpSearchAsync`).
pub trait UpnpTransport {
    /// Downloads and parses an XML device description document from `location`.
    fn download_xml_doc(&self, location: &str) -> VlcResult<XmlDocument>;

    /// Sends a ContentDirectory SOAP action and returns the parsed response XML.
    fn send_action(
        &self,
        control_url: &str,
        service_type: &str,
        action_name: &str,
        params: &[(&str, &str)],
    ) -> VlcResult<XmlDocument>;

    /// Issues an asynchronous SSDP search request (`UpnpSearchAsync`).
    fn search_async(&self, timeout_secs: u32, target: &str, cookie: &str) -> VlcResult<()>;
}

// ---------------------------------------------------------------------------
// Input Item, Slave & Renderer Item Models
// ---------------------------------------------------------------------------

/// `enum slave_type` from `vlc_input_item.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum SlaveType {
    Spu,
    Generic,
}

/// `enum slave_priority` from `vlc_input_item.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum SlavePriority {
    MatchNone = 0,
    MatchRight = 1,
    MatchLeft = 2,
    MatchAll = 3,
}

/// Subtitle/audio slave descriptor (`input_item_slave`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct InputItemSlave {
    pub uri: String,
    pub slave_type: SlaveType,
    pub priority: SlavePriority,
}

/// `enum input_item_type_e`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputItemType {
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// `enum input_item_net_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InputItemNet {
    Unset,
    Net,
    Local,
}

/// Pure-Rust representation of `input_item_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: InputItemType,
    pub net: InputItemNet,
    pub setting: Option<String>,
    pub artwork_url: Option<String>,
    pub description: Option<String>,
    pub options: Vec<String>,
    pub slaves: Vec<InputItemSlave>,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new_directory(uri: impl Into<String>, name: impl Into<String>, net: InputItemNet) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration: INPUT_DURATION_INDEFINITE,
            item_type: InputItemType::Directory,
            net,
            setting: None,
            artwork_url: None,
            description: None,
            options: Vec::new(),
            slaves: Vec::new(),
            meta: VlcMeta::new(),
        }
    }

    pub fn new_ext(
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        item_type: InputItemType,
        net: InputItemNet,
    ) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration,
            item_type,
            net,
            setting: None,
            artwork_url: None,
            description: None,
            options: Vec::new(),
            slaves: Vec::new(),
            meta: VlcMeta::new(),
        }
    }

    pub fn add_option(&mut self, option: impl Into<String>) {
        self.options.push(option.into());
    }

    pub fn copy_options_from(&mut self, parent: &[String]) {
        for opt in parent {
            self.options.push(opt.clone());
        }
    }

    pub fn add_slave(&mut self, slave: InputItemSlave) {
        self.slaves.push(slave);
    }

    pub fn set_artwork_url(&mut self, url: impl Into<String>) {
        let u = url.into();
        self.meta.set("artwork_url", u.clone());
        self.artwork_url = Some(u);
    }

    pub fn set_description(&mut self, desc: impl Into<String>) {
        let d = desc.into();
        self.meta.set("description", d.clone());
        self.description = Some(d);
    }
}

/// Pure-Rust representation of `vlc_renderer_item_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RendererItem {
    pub sout_type: String,
    pub name: String,
    pub uri: String,
    pub extra_sout: String,
    pub demux_filter: Option<String>,
    pub icon_uri: String,
    pub flags: i32,
}

impl RendererItem {
    pub fn new(
        sout_type: impl Into<String>,
        name: impl Into<String>,
        uri: impl Into<String>,
        extra_sout: impl Into<String>,
        demux_filter: Option<String>,
        icon_uri: impl Into<String>,
        flags: i32,
    ) -> Self {
        Self {
            sout_type: sout_type.into(),
            name: name.into(),
            uri: uri.into(),
            extra_sout: extra_sout.into(),
            demux_filter,
            icon_uri: icon_uri.into(),
            flags,
        }
    }
}

// ---------------------------------------------------------------------------
// Self-Contained Pure-Rust XML / DIDL-Lite Tree & Parser (replaces libixml)
// ---------------------------------------------------------------------------

/// XML element node (`IXML_Element`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XmlElement {
    pub name: String,
    pub attributes: HashMap<String, String>,
    pub text: String,
    pub children: Vec<XmlElement>,
}

impl XmlElement {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attributes: HashMap::new(),
            text: String::new(),
            children: Vec::new(),
        }
    }

    /// Mirrors `ixmlElement_getAttribute`.
    pub fn get_attribute(&self, name: &str) -> Option<&str> {
        self.attributes.get(name).map(String::as_str)
    }

    /// Mirrors `xml_getChildElementValue` — returns trimmed text of the first
    /// direct child element matching `tag_name`, or `None` if absent/empty.
    pub fn get_child_element_value(&self, tag_name: &str) -> Option<&str> {
        for child in &self.children {
            if child.name == tag_name {
                return Some(child.text.as_str());
            }
        }
        None
    }

    /// Mirrors `ixmlElement_getElementsByTagName` (depth-first pre-order).
    pub fn get_elements_by_tag_name(&self, tag_name: &str) -> Vec<&XmlElement> {
        let mut out = Vec::new();
        self.collect_by_tag_name(tag_name, &mut out);
        out
    }

    fn collect_by_tag_name<'a>(&'a self, tag_name: &str, out: &mut Vec<&'a XmlElement>) {
        if self.name == tag_name {
            out.push(self);
        }
        for child in &self.children {
            child.collect_by_tag_name(tag_name, out);
        }
    }
}

/// Parsed XML document (`IXML_Document`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct XmlDocument {
    pub root: XmlElement,
}

impl XmlDocument {
    pub fn parse(input: &str) -> VlcResult<Self> {
        let mut parser = XmlParser::new(input);
        let root = parser.parse_document()?;
        Ok(Self { root })
    }

    /// Mirrors `ixmlDocument_getElementsByTagName`.
    pub fn get_elements_by_tag_name(&self, tag_name: &str) -> Vec<&XmlElement> {
        self.root.get_elements_by_tag_name(tag_name)
    }

    /// Mirrors `xml_getChildElementValue( (IXML_Element*)p_doc, tag )`.
    pub fn get_child_element_value(&self, tag_name: &str) -> Option<&str> {
        if self.root.name == tag_name {
            return Some(self.root.text.as_str());
        }
        self.root
            .get_elements_by_tag_name(tag_name)
            .into_iter()
            .next()
            .map(|e| e.text.as_str())
    }
}

struct XmlParser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> XmlParser<'a> {
    fn new(src: &'a str) -> Self {
        Self { src, pos: 0 }
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.rest().chars().next() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn skip_misc(&mut self) -> VlcResult<()> {
        loop {
            self.skip_ws();
            let rest = self.rest();
            if rest.starts_with("<?") {
                if let Some(end) = rest.find("?>") {
                    self.pos += end + 2;
                } else {
                    return Err(VlcError::InvalidArg("unterminated XML processing instruction".into()));
                }
            } else if rest.starts_with("<!--") {
                if let Some(end) = rest.find("-->") {
                    self.pos += end + 3;
                } else {
                    return Err(VlcError::InvalidArg("unterminated XML comment".into()));
                }
            } else if rest.starts_with("<!DOCTYPE") {
                if let Some(end) = rest.find('>') {
                    self.pos += end + 1;
                } else {
                    return Err(VlcError::InvalidArg("unterminated DOCTYPE".into()));
                }
            } else {
                break;
            }
        }
        Ok(())
    }

    fn parse_document(&mut self) -> VlcResult<XmlElement> {
        self.skip_misc()?;
        if !self.rest().starts_with('<') || self.rest().starts_with("</") {
            return Err(VlcError::InvalidArg("expected root XML element".into()));
        }
        let elem = self.parse_element()?;
        self.skip_misc()?;
        if !self.rest().is_empty() {
            return Err(VlcError::InvalidArg("trailing content after root XML element".into()));
        }
        Ok(elem)
    }

    fn parse_name(&mut self) -> VlcResult<&'a str> {
        let start = self.pos;
        while let Some(ch) = self.rest().chars().next() {
            if ch.is_alphanumeric() || ch == '_' || ch == '-' || ch == ':' || ch == '.' {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(VlcError::InvalidArg("expected XML name".into()));
        }
        Ok(&self.src[start..self.pos])
    }

    fn parse_element(&mut self) -> VlcResult<XmlElement> {
        if !self.rest().starts_with('<') {
            return Err(VlcError::InvalidArg("expected '<'".into()));
        }
        self.pos += 1;
        let name = self.parse_name()?.to_string();
        let mut elem = XmlElement::new(name.clone());

        loop {
            self.skip_ws();
            let rest = self.rest();
            if rest.starts_with("/>") {
                self.pos += 2;
                return Ok(elem);
            }
            if rest.starts_with('>') {
                self.pos += 1;
                break;
            }
            if rest.is_empty() {
                return Err(VlcError::InvalidArg("unterminated XML start tag".into()));
            }
            let attr_name = self.parse_name()?.to_string();
            self.skip_ws();
            if !self.rest().starts_with('=') {
                return Err(VlcError::InvalidArg(format!("expected '=' after attribute '{attr_name}'")));
            }
            self.pos += 1;
            self.skip_ws();
            let attr_val = self.parse_attr_value()?;
            elem.attributes.insert(attr_name, attr_val);
        }

        // Parse child nodes and character data until matching `</name>`.
        loop {
            let rest = self.rest();
            if rest.is_empty() {
                return Err(VlcError::InvalidArg(format!("unclosed XML element <{name}>")));
            }
            if rest.starts_with("</") {
                self.pos += 2;
                let close_name = self.parse_name()?;
                self.skip_ws();
                if !self.rest().starts_with('>') {
                    return Err(VlcError::InvalidArg("expected '>' in closing XML tag".into()));
                }
                self.pos += 1;
                if close_name != name {
                    return Err(VlcError::InvalidArg(format!(
                        "mismatched XML closing tag </{close_name}> for <{name}>"
                    )));
                }
                break;
            } else if rest.starts_with("<!--") {
                if let Some(end) = rest.find("-->") {
                    self.pos += end + 3;
                } else {
                    return Err(VlcError::InvalidArg("unterminated XML comment".into()));
                }
            } else if rest.starts_with("<![CDATA[") {
                if let Some(end) = rest.find("]]>") {
                    elem.text.push_str(&rest[9..end]);
                    self.pos += end + 3;
                } else {
                    return Err(VlcError::InvalidArg("unterminated CDATA section".into()));
                }
            } else if rest.starts_with("<?") {
                if let Some(end) = rest.find("?>") {
                    self.pos += end + 2;
                } else {
                    return Err(VlcError::InvalidArg("unterminated XML processing instruction".into()));
                }
            } else if rest.starts_with('<') {
                let child = self.parse_element()?;
                elem.children.push(child);
            } else {
                let next_lt = rest.find('<').unwrap_or(rest.len());
                let raw_text = &rest[..next_lt];
                self.pos += next_lt;
                elem.text.push_str(&unescape_xml(raw_text));
            }
        }

        Ok(elem)
    }

    fn parse_attr_value(&mut self) -> VlcResult<String> {
        let quote = self
            .rest()
            .chars()
            .next()
            .filter(|&c| c == '"' || c == '\'')
            .ok_or_else(|| VlcError::InvalidArg("expected quoted attribute value".into()))?;
        self.pos += 1;
        let rest = self.rest();
        let end = rest
            .find(quote)
            .ok_or_else(|| VlcError::InvalidArg("unterminated XML attribute value".into()))?;
        let raw = &rest[..end];
        self.pos += end + 1;
        Ok(unescape_xml(raw))
    }
}

/// Unescapes standard XML entities (`&lt;`, `&gt;`, `&amp;`, `&quot;`, `&apos;`, `&#...;`).
pub fn unescape_xml(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';') {
            let entity = &after[..semi];
            let decoded = match entity {
                "lt" => Some('<'),
                "gt" => Some('>'),
                "amp" => Some('&'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                    u32::from_str_radix(&entity[2..], 16)
                        .ok()
                        .and_then(char::from_u32)
                }
                _ if entity.starts_with('#') => {
                    entity[1..].parse::<u32>().ok().and_then(char::from_u32)
                }
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

// ---------------------------------------------------------------------------
// URL & URI Helpers (mirrors `vlc_url_t`, `UpnpResolveURL2`, `vlc_uri_*`)
// ---------------------------------------------------------------------------

/// Parsed URL components (`vlc_url_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UrlParts {
    pub protocol: String,
    pub host: String,
    pub port: u16,
    pub path: String,
}

/// Parses a URL such as `http://192.168.1.10:8200/rootDesc.xml`.
pub fn parse_url(raw: &str) -> UrlParts {
    let (protocol, after_scheme) = match raw.find("://") {
        Some(idx) => (raw[..idx].to_string(), &raw[idx + 3..]),
        None => (String::new(), raw),
    };

    let (authority, path) = match after_scheme.find('/') {
        Some(idx) => (&after_scheme[..idx], after_scheme[idx..].to_string()),
        None => match after_scheme.find('?') {
            Some(qidx) => (&after_scheme[..qidx], after_scheme[qidx..].to_string()),
            None => (after_scheme, "/".to_string()),
        },
    };

    // Strip optional userinfo (`user:pass@host`).
    let host_port = match authority.rfind('@') {
        Some(idx) => &authority[idx + 1..],
        None => authority,
    };

    let (host, explicit_port) = if host_port.starts_with('[') {
        // IPv6 literal `[::1]:8080`
        if let Some(end_bracket) = host_port.find(']') {
            let h = &host_port[1..end_bracket];
            let p = host_port[end_bracket + 1..]
                .strip_prefix(':')
                .and_then(|s| s.parse::<u16>().ok());
            (h.to_string(), p)
        } else {
            (host_port.to_string(), None)
        }
    } else if let Some(colon) = host_port.rfind(':') {
        if let Ok(p) = host_port[colon + 1..].parse::<u16>() {
            (host_port[..colon].to_string(), Some(p))
        } else {
            (host_port.to_string(), None)
        }
    } else {
        (host_port.to_string(), None)
    };

    let default_port = match protocol.as_str() {
        "http" => 80,
        "https" => 443,
        "rtsp" => 554,
        _ => 0,
    };

    UrlParts {
        protocol,
        host,
        port: explicit_port.unwrap_or(default_port),
        path,
    }
}

/// Mirrors `UpnpResolveURL2(base_url, rel_url, &out)`.
pub fn resolve_url(base_url: &str, rel_url: &str) -> VlcResult<String> {
    if rel_url.is_empty() {
        return Ok(base_url.to_string());
    }
    if rel_url.contains("://") {
        return Ok(rel_url.to_string());
    }
    let base = parse_url(base_url);
    if base.protocol.is_empty() || base.host.is_empty() {
        return Err(VlcError::InvalidArg(format!(
            "cannot resolve relative URL '{rel_url}' against invalid base '{base_url}'"
        )));
    }

    let authority = if base.host.contains(':') {
        format!("[{}]:{}", base.host, base.port)
    } else {
        format!("{}:{}", base.host, base.port)
    };

    if rel_url.starts_with('/') {
        Ok(format!("{}://{}{}", base.protocol, authority, rel_url))
    } else {
        let base_dir = match base.path.rfind('/') {
            Some(idx) => &base.path[..=idx],
            None => "/",
        };
        Ok(format!(
            "{}://{}{}{}",
            base.protocol, authority, base_dir, rel_url
        ))
    }
}

/// Percent-encodes a component (`vlc_uri_encode`).
pub fn uri_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(hex_upper((byte >> 4) & 0x0F));
            out.push(hex_upper(byte & 0x0F));
        }
    }
    out
}

/// Percent-decodes a URI component (`vlc_uri_decode`).
pub fn uri_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (from_hex(bytes[i + 1]), from_hex(bytes[i + 2])) {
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

fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

fn from_hex(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Top-level XML helpers from `upnp.cpp`
// ---------------------------------------------------------------------------

/// Extracts the `DIDL-Lite` document element from a SOAP `Browse` response.
///
/// Mirrors `parseBrowseResult(IXML_Document* p_doc)`:
/// 1. Reads the `<Result>` child element text.
/// 2. Attempts direct XML parsing; if that fails due to missing namespaces
///    (notably `xmlns:sec="urn:samsung:metadata:2009"`), wraps the payload in
///    `<Result xmlns:sec="urn:samsung:metadata:2009">...</Result>` and retries.
/// 3. Extracts and returns the `<DIDL-Lite>` element.
pub fn parse_browse_result(doc: &XmlDocument) -> Option<XmlElement> {
    let raw_didl = doc.get_child_element_value("Result")?;
    if raw_didl.trim().is_empty() {
        return None;
    }

    let result_doc = match XmlDocument::parse(raw_didl) {
        Ok(parsed) => parsed,
        Err(_) => {
            let wrapped = format!(
                "<?xml version=\"1.0\" ?><Result xmlns:sec=\"urn:samsung:metadata:2009\">{raw_didl}</Result>"
            );
            XmlDocument::parse(&wrapped).ok()?
        }
    };

    result_doc
        .get_elements_by_tag_name("DIDL-Lite")
        .into_iter()
        .next()
        .cloned()
}

/// Reads `<URLBase>` from an XML device description document (`parseBaseUrl`).
pub fn parse_base_url(doc: &XmlDocument) -> Option<&str> {
    doc.get_elements_by_tag_name("URLBase")
        .into_iter()
        .next()
        .map(|node| node.text.as_str())
        .filter(|s| !s.is_empty())
}

/// Checks whether `candidate` matches the version-stripped prefix of `reference`
/// (`strncmp(REFERENCE, candidate, strlen(REFERENCE) - 1) == 0`).
fn matches_upnp_type_prefix(reference: &str, candidate: &str) -> bool {
    let prefix_len = reference.len().saturating_sub(1);
    candidate.starts_with(&reference[..prefix_len])
}

// ---------------------------------------------------------------------------
// Namespace SD — UPnP Services Discovery
// ---------------------------------------------------------------------------

pub mod sd {
    use super::*;

    /// Discovered UPnP MediaServer or SAT>IP server (`SD::MediaServerDesc`).
    #[derive(Debug, Clone, PartialEq)]
    pub struct MediaServerDesc {
        pub udn: String,
        pub friendly_name: String,
        pub location: String,
        pub icon_url: String,
        pub input_item: Option<InputItem>,
        pub is_sat_ip: bool,
        pub sat_ip_host: String,
    }

    impl MediaServerDesc {
        pub fn new(
            udn: impl Into<String>,
            friendly_name: impl Into<String>,
            location: impl Into<String>,
            icon_url: impl Into<String>,
        ) -> Self {
            Self {
                udn: udn.into(),
                friendly_name: friendly_name.into(),
                location: location.into(),
                icon_url: icon_url.into(),
                input_item: None,
                is_sat_ip: false,
                sat_ip_host: String::new(),
            }
        }
    }

    /// Registry of discovered UPnP MediaServers (`SD::MediaServerList`).
    #[derive(Debug, Default)]
    pub struct MediaServerList {
        pub list: Vec<MediaServerDesc>,
        pub published_items: Vec<InputItem>,
        pub satip_channellist_url: Option<String>,
        pub diagnostics: Vec<String>,
    }

    impl MediaServerList {
        pub fn new(satip_channellist_url: Option<String>) -> Self {
            Self {
                list: Vec::new(),
                published_items: Vec::new(),
                satip_channellist_url,
                diagnostics: Vec::new(),
            }
        }

        /// Mirrors `MediaServerList::getServer`.
        pub fn get_server(&self, udn: &str) -> Option<&MediaServerDesc> {
            self.list.iter().find(|s| s.udn == udn)
        }

        /// Mirrors `MediaServerList::addServer`.
        pub fn add_server(&mut self, mut desc: MediaServerDesc) -> bool {
            if self.get_server(&desc.udn).is_some() {
                return false;
            }

            let mut item = if desc.is_sat_ip {
                let mut item = InputItem::new_directory(
                    desc.location.clone(),
                    desc.friendly_name.clone(),
                    InputItemNet::Net,
                );
                item.setting = Some(SATIP_SERVER_DEVICE_TYPE.to_string());
                item.add_option(format!("satip-host={}", desc.sat_ip_host));
                item
            } else {
                if !desc.location.starts_with("http://") && !desc.location.starts_with("https://")
                {
                    self.diagnostics.push(
                        "Unexpected underlying protocol, the UPNP module fully supports HTTP and has partial support for HTTPS".to_string(),
                    );
                    return false;
                }

                // Replace the first 4 bytes ("http") with "upnp":
                // "http://..." -> "upnp://...", "https://..." -> "upnps://..."
                let mut mrl = format!("upnp{}", &desc.location[4..]);
                if desc.location.contains('?') {
                    mrl.push_str("&ObjectID=0");
                } else {
                    mrl.push_str("?ObjectID=0");
                }

                let mut item = InputItem::new_directory(
                    mrl,
                    desc.friendly_name.clone(),
                    InputItemNet::Net,
                );
                item.setting = Some(MEDIA_SERVER_DEVICE_TYPE.to_string());
                item
            };

            if !desc.icon_url.is_empty() {
                item.set_artwork_url(desc.icon_url.clone());
            }
            item.set_description(desc.udn.clone());

            desc.input_item = Some(item.clone());
            self.published_items.push(item);
            self.list.push(desc);
            true
        }

        /// Mirrors `MediaServerList::removeServer`.
        pub fn remove_server(&mut self, udn: &str) -> bool {
            let Some(pos) = self.list.iter().position(|s| s.udn == udn) else {
                return false;
            };
            let removed = self.list.remove(pos);
            if let Some(ref item) = removed.input_item {
                self.published_items.retain(|p| p.uri != item.uri);
            }
            true
        }

        /// Mirrors `MediaServerList::getIconURL`.
        pub fn get_icon_url(device_elem: &XmlElement, base_url: &str) -> String {
            let mut best_icon = String::new();
            let mut max_width: u32 = 0;
            let mut max_height: u32 = 0;

            if let Some(icon_list) = device_elem.get_elements_by_tag_name("iconList").into_iter().next() {
                for icon in icon_list.get_elements_by_tag_name("icon") {
                    let Some(w_str) = icon.get_child_element_value("width") else {
                        continue;
                    };
                    let Some(h_str) = icon.get_child_element_value("height") else {
                        continue;
                    };
                    let width: u32 = w_str.trim().parse().unwrap_or(0);
                    let height: u32 = h_str.trim().parse().unwrap_or(0);
                    if width <= max_width || height <= max_height {
                        continue;
                    }
                    let Some(url) = icon.get_child_element_value("url") else {
                        continue;
                    };
                    max_width = width;
                    max_height = height;
                    best_icon = url.to_string();
                }
            }

            if best_icon.is_empty() {
                return best_icon;
            }

            let parsed = parse_url(base_url);
            format!(
                "{}://{}:{}{}",
                parsed.protocol, parsed.host, parsed.port, best_icon
            )
        }

        /// Mirrors `MediaServerList::parseSatipServer`.
        pub fn parse_satip_server(
            &mut self,
            device_elem: &XmlElement,
            base_url: &str,
            udn: &str,
            friendly_name: &str,
            icon_url: String,
        ) {
            let parsed_base = parse_url(base_url);

            // Part 1: user-configured custom SAT>IP playlist URL
            if let Some(custom_url) = self.satip_channellist_url.clone() {
                let mut server =
                    MediaServerDesc::new(udn, friendly_name, custom_url, icon_url);
                server.sat_ip_host = parsed_base.host;
                server.is_sat_ip = true;
                self.add_server(server);
                return;
            }

            // Part 2: device-advertised SAT>IP m3u playlist
            if let Some(m3u_url) = device_elem.get_child_element_value("satip:X_SATIPM3U") {
                let resolved = if !m3u_url.starts_with("http") {
                    match resolve_url(base_url, m3u_url) {
                        Ok(u) => u,
                        Err(_) => return,
                    }
                } else {
                    m3u_url.to_string()
                };

                let mut server = MediaServerDesc::new(udn, friendly_name, resolved, icon_url);
                server.sat_ip_host = parsed_base.host.clone();
                server.is_sat_ip = true;
                if self.add_server(server) {
                    self.diagnostics.push(format!(
                        "SAT>IP server '{}' added (playlist resolved)",
                        parsed_base.host
                    ));
                }
            }
        }

        /// Mirrors `MediaServerList::parseNewServer`.
        pub fn parse_new_server(&mut self, doc: &XmlDocument, location: &str) {
            if location.is_empty() {
                self.diagnostics.push("Empty location".to_string());
                return;
            }

            let base_url = parse_base_url(doc).unwrap_or(location);

            for device_elem in doc.get_elements_by_tag_name("device") {
                let Some(device_type) = device_elem.get_child_element_value("deviceType") else {
                    self.diagnostics.push("No deviceType found!".to_string());
                    continue;
                };

                if !matches_upnp_type_prefix(MEDIA_SERVER_DEVICE_TYPE, device_type)
                    && !matches_upnp_type_prefix(SATIP_SERVER_DEVICE_TYPE, device_type)
                {
                    continue;
                }

                let Some(udn) = device_elem.get_child_element_value("UDN") else {
                    self.diagnostics.push("No UDN!".to_string());
                    continue;
                };

                if self.get_server(udn).is_some() {
                    self.diagnostics
                        .push(format!("Server with uuid '{udn}' already exists."));
                    continue;
                }

                let Some(friendly_name) = device_elem.get_child_element_value("friendlyName")
                else {
                    self.diagnostics.push("No friendlyName!".to_string());
                    continue;
                };

                let icon_url = Self::get_icon_url(device_elem, base_url);

                if matches_upnp_type_prefix(SATIP_SERVER_DEVICE_TYPE, device_type) {
                    self.parse_satip_server(
                        device_elem,
                        base_url,
                        udn,
                        friendly_name,
                        icon_url.clone(),
                    );
                }

                for service_elem in device_elem.get_elements_by_tag_name("service") {
                    let Some(service_type) =
                        service_elem.get_child_element_value("serviceType")
                    else {
                        self.diagnostics
                            .push("No service type found.".to_string());
                        continue;
                    };

                    if !matches_upnp_type_prefix(CONTENT_DIRECTORY_SERVICE_TYPE, service_type) {
                        continue;
                    }

                    let Some(control_url) =
                        service_elem.get_child_element_value("controlURL")
                    else {
                        self.diagnostics.push("No control url found.".to_string());
                        continue;
                    };

                    if let Ok(resolved_url) = resolve_url(base_url, control_url) {
                        let server = MediaServerDesc::new(
                            udn,
                            friendly_name,
                            resolved_url,
                            icon_url.clone(),
                        );
                        self.add_server(server);
                    }
                }
            }
        }

        /// Handles UPnP discovery events (`MediaServerList::onEvent`) using a
        /// transport to fetch device descriptions.
        pub fn handle_event(
            &mut self,
            event_type: UpnpEventType,
            event: &UpnpEvent,
            user_data: &str,
            transport: &dyn UpnpTransport,
        ) -> VlcResult<()> {
            if user_data != MEDIA_SERVER_DEVICE_TYPE {
                return Ok(());
            }

            match event_type {
                UpnpEventType::DiscoveryAdvertisementAlive
                | UpnpEventType::DiscoverySearchResult => {
                    if let UpnpEvent::Discovery(disc) = event {
                        let doc = transport.download_xml_doc(&disc.location)?;
                        self.parse_new_server(&doc, &disc.location);
                    }
                }
                UpnpEventType::DiscoveryAdvertisementByeBye => {
                    if let UpnpEvent::Discovery(disc) = event {
                        self.remove_server(&disc.device_id);
                    }
                }
                UpnpEventType::EventSubscribeComplete => {
                    self.diagnostics.push("subscription complete".to_string());
                }
                UpnpEventType::DiscoverySearchTimeout => {
                    self.diagnostics.push("search timeout".to_string());
                }
                UpnpEventType::EventReceived
                | UpnpEventType::EventAutorenewalFailed
                | UpnpEventType::EventSubscriptionExpired => {
                    // Handled by the access layer.
                }
                other => {
                    self.diagnostics
                        .push(format!("Unhandled event: {other:?}"));
                }
            }

            Ok(())
        }
    }

    /// Mirrors `SD::SearchThread` dispatch for MediaServer + SAT>IP targets.
    pub fn run_search(transport: &dyn UpnpTransport) -> VlcResult<()> {
        transport.search_async(
            UPNP_SD_SEARCH_TIMEOUT_SECONDS,
            MEDIA_SERVER_DEVICE_TYPE,
            MEDIA_SERVER_DEVICE_TYPE,
        )?;
        let _ = transport.search_async(
            UPNP_SD_SEARCH_TIMEOUT_SECONDS,
            SATIP_SERVER_DEVICE_TYPE,
            MEDIA_SERVER_DEVICE_TYPE,
        );
        Ok(())
    }

    /// Lifecycle handle mirroring `services_discovery_sys_t` (`OpenSD` / `CloseSD`).
    #[derive(Debug)]
    pub struct ServicesDiscoverySys {
        pub server_list: MediaServerList,
        pub description: &'static str,
    }

    impl ServicesDiscoverySys {
        pub fn open(
            satip_channellist_url: Option<String>,
            transport: &dyn UpnpTransport,
        ) -> VlcResult<Self> {
            run_search(transport)?;
            Ok(Self {
                server_list: MediaServerList::new(satip_channellist_url),
                description: MODULE_DESCRIPTION,
            })
        }
    }
}

// ---------------------------------------------------------------------------
// Namespace Access — ContentDirectory Browser
// ---------------------------------------------------------------------------

pub mod access {
    use super::*;

    #[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd)]
    struct Slave {
        url: String,
        slave_type: SlaveType,
    }

    /// DIDL-Lite item/container class (`ItemDescriptionHolder::MEDIA_TYPE`).
    #[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
    pub enum MediaType {
        Video,
        Audio,
        Image,
        Container,
    }

    /// Extracts and applies DIDL-Lite metadata onto [`InputItem`]s (`Access::ItemDescriptionHolder`).
    #[derive(Debug, Clone)]
    pub struct ItemDescriptionHolder {
        slaves: BTreeSet<Slave>,
        pub object_id: Option<String>,
        pub title: Option<String>,
        pub artist: Option<String>,
        pub genre: Option<String>,
        pub album: Option<String>,
        pub date: Option<String>,
        pub orig_track_nb: Option<String>,
        pub album_artist: Option<String>,
        pub album_art: Option<String>,
        pub media_type: MediaType,
    }

    impl Default for ItemDescriptionHolder {
        fn default() -> Self {
            Self::new()
        }
    }

    impl ItemDescriptionHolder {
        pub fn new() -> Self {
            Self {
                slaves: BTreeSet::new(),
                object_id: None,
                title: None,
                artist: None,
                genre: None,
                album: None,
                date: None,
                orig_track_nb: None,
                album_artist: None,
                album_art: None,
                media_type: MediaType::Video,
            }
        }

        /// Mirrors `ItemDescriptionHolder::init`.
        pub fn init(&mut self, item_element: &XmlElement) -> bool {
            let Some(object_id) = item_element.get_attribute("id") else {
                return false;
            };
            self.object_id = Some(object_id.to_string());

            let Some(title) = item_element.get_child_element_value("dc:title") else {
                return false;
            };
            self.title = Some(title.to_string());

            let subtitles = item_element
                .get_child_element_value("sec:CaptionInfo")
                .or_else(|| item_element.get_child_element_value("sec:CaptionInfoEx"))
                .or_else(|| item_element.get_child_element_value("pv:subtitlefile"));
            if let Some(sub) = subtitles {
                self.add_slave(sub, SlaveType::Spu);
            }

            self.artist = item_element
                .get_child_element_value("upnp:artist")
                .map(str::to_string);
            self.genre = item_element
                .get_child_element_value("upnp:genre")
                .map(str::to_string);
            self.album = item_element
                .get_child_element_value("upnp:album")
                .map(str::to_string);
            self.date = item_element
                .get_child_element_value("dc:date")
                .map(str::to_string);
            self.orig_track_nb = item_element
                .get_child_element_value("upnp:originalTrackNumber")
                .map(str::to_string);
            self.album_artist = item_element
                .get_child_element_value("upnp:albumArtist")
                .map(str::to_string);
            self.album_art = item_element
                .get_child_element_value("upnp:albumArtURI")
                .map(str::to_string);

            let Some(media_class) = item_element.get_child_element_value("upnp:class") else {
                return false;
            };
            if media_class.starts_with("object.item.videoItem") {
                self.media_type = MediaType::Video;
            } else if media_class.starts_with("object.item.audioItem") {
                self.media_type = MediaType::Audio;
            } else if media_class.starts_with("object.item.imageItem") {
                self.media_type = MediaType::Image;
            } else if media_class.starts_with("object.container") {
                self.media_type = MediaType::Container;
            } else {
                return false;
            }
            true
        }

        pub fn add_slave(&mut self, slave_url: &str, slave_type: SlaveType) {
            self.slaves.insert(Slave {
                url: slave_url.to_string(),
                slave_type,
            });
        }

        pub fn add_subtitle_slave(&mut self, resource: &XmlElement) {
            if self.slaves.is_empty() {
                if let Some(uri) = resource.get_attribute("pv:subtitleFileUri") {
                    self.add_slave(uri, SlaveType::Spu);
                }
            }
        }

        pub fn set_artwork_url(&mut self, resource: &XmlElement) {
            if !resource.text.is_empty() {
                self.album_art = Some(resource.text.clone());
            } else if let Some(val) = resource.get_child_element_value("res") {
                self.album_art = Some(val.to_string());
            }
        }

        /// Applies parsed DIDL metadata and slaves onto `item`.
        pub fn apply(&self, item: &mut InputItem) {
            if let Some(ref v) = self.artist {
                item.meta.set("artist", v.clone());
            }
            if let Some(ref v) = self.genre {
                item.meta.set("genre", v.clone());
            }
            if let Some(ref v) = self.album {
                item.meta.set("album", v.clone());
            }
            if let Some(ref v) = self.date {
                item.meta.set("date", v.clone());
            }
            if let Some(ref v) = self.orig_track_nb {
                item.meta.set("track_number", v.clone());
            }
            if let Some(ref v) = self.album_artist {
                item.meta.set("album_artist", v.clone());
            }
            if let Some(ref v) = self.album_art {
                item.set_artwork_url(v.clone());
            }
            for s in &self.slaves {
                item.add_slave(InputItemSlave {
                    uri: s.url.clone(),
                    slave_type: s.slave_type,
                    priority: SlavePriority::MatchAll,
                });
            }
        }

        /// Creates a media [`InputItem`] from a `<res>` element (`createNewItem`).
        pub fn create_new_item(&self, resource: &XmlElement) -> Option<InputItem> {
            let resource_url = if !resource.text.is_empty() {
                resource.text.as_str()
            } else {
                resource.get_child_element_value("res")?
            };
            let title = self.title.as_deref()?;
            let duration = resource
                .get_attribute("duration")
                .and_then(parse_upnp_duration)
                .unwrap_or(INPUT_DURATION_INDEFINITE);

            Some(InputItem::new_ext(
                resource_url,
                title,
                duration,
                InputItemType::File,
                InputItemNet::Net,
            ))
        }

        /// Creates a directory [`InputItem`] (`createNewContainerItem`).
        pub fn create_new_container_item(&self, root_url: &str) -> Option<InputItem> {
            let object_id = self.object_id.as_deref()?;
            let title = self.title.as_deref()?;
            let encoded_id = uri_encode(object_id);
            let opt_delim = if root_url.contains('?') { '&' } else { '?' };
            let url = format!("{root_url}{opt_delim}ObjectID={encoded_id}");
            Some(InputItem::new_directory(url, title, InputItemNet::Net))
        }
    }

    /// Parses UPnP `H:MM:SS` (with optional `.frac`) duration strings into `VlcTick`.
    pub fn parse_upnp_duration(duration: &str) -> Option<VlcTick> {
        let core = duration.split('.').next().unwrap_or(duration).trim();
        let mut parts = core.split(':');
        let hours: i64 = parts.next()?.parse().ok()?;
        let minutes: i64 = parts.next()?.parse().ok()?;
        let seconds: i64 = parts.next()?.parse().ok()?;
        if hours < 0 || !(0..60).contains(&minutes) || !(0..60).contains(&seconds) {
            return None;
        }
        Some(vlc_tick_from_sec(hours * 3600 + minutes * 60 + seconds))
    }

    /// Interruptible async callback barrier (`Access::Upnp_i11e_cb`).
    pub struct UpnpI11eCb {
        state: Mutex<I11eState>,
        cvar: Condvar,
    }

    struct I11eState {
        ref_count: usize,
        completed: bool,
        interrupted: bool,
    }

    impl UpnpI11eCb {
        pub fn new() -> Arc<Self> {
            Arc::new(Self {
                state: Mutex::new(I11eState {
                    ref_count: 2,
                    completed: false,
                    interrupted: false,
                }),
                cvar: Condvar::new(),
            })
        }

        /// Signals completion from the async UPnP callback (`Upnp_i11e_cb::run`).
        pub fn complete(&self) -> bool {
            let Ok(mut guard) = self.state.lock() else {
                return false;
            };
            if guard.ref_count == 0 {
                return false;
            }
            guard.ref_count -= 1;
            if guard.interrupted || guard.ref_count == 0 {
                return false;
            }
            guard.completed = true;
            self.cvar.notify_all();
            true
        }

        /// Interrupts a pending wait (`vlc_interrupt_kill` counterpart).
        pub fn interrupt(&self) {
            if let Ok(mut guard) = self.state.lock() {
                guard.interrupted = true;
                self.cvar.notify_all();
            }
        }

        /// Waits with bounded timeout for completion or interruption (`waitAndRelease`).
        pub fn wait_timeout(&self, timeout: Duration) -> VlcResult<()> {
            let guard = self
                .state
                .lock()
                .map_err(|_| VlcError::Generic("mutex poisoned".into()))?;
            let (mut guard, wait_res) = self
                .cvar
                .wait_timeout_while(guard, timeout, |s| !s.completed && !s.interrupted)
                .map_err(|_| VlcError::Generic("condvar wait failed".into()))?;
            if guard.ref_count > 0 {
                guard.ref_count -= 1;
            }
            if guard.interrupted {
                return Err(VlcError::Eof);
            }
            if wait_res.timed_out() && !guard.completed {
                return Err(VlcError::Timeout);
            }
            Ok(())
        }
    }

    /// ContentDirectory client (`Access::MediaServer`).
    #[derive(Debug, Clone)]
    pub struct MediaServer {
        pub root_url: String,
        pub object_id: Option<String>,
        pub original_url: String,
        pub parent_options: Vec<String>,
        pub items: Vec<InputItem>,
        pub diagnostics: Vec<String>,
    }

    impl MediaServer {
        /// Mirrors `MediaServer::MediaServer(stream_t*, input_item_node_t*)`.
        pub fn new(access_url: &str, parent_options: Vec<String>) -> Self {
            let (root_url, object_id) = if let Some(pos) = access_url.find("ObjectID=") {
                let cut = if pos > 0 { pos - 1 } else { pos };
                let root = access_url[..cut].to_string();
                let decoded = uri_decode(&access_url[pos + "ObjectID=".len()..]);
                (root, Some(decoded))
            } else {
                (access_url.to_string(), None)
            };

            let original_url = if root_url.len() >= 4 && root_url.starts_with("upnp") {
                format!("http{}", &root_url[4..])
            } else {
                root_url.clone()
            };

            Self {
                root_url,
                object_id,
                original_url,
                parent_options,
                items: Vec::new(),
                diagnostics: Vec::new(),
            }
        }

        /// Mirrors `MediaServer::addContainer`.
        pub fn add_container(&mut self, container_elem: &XmlElement) -> bool {
            let mut holder = ItemDescriptionHolder::new();
            if !holder.init(container_elem) {
                return false;
            }
            let Some(mut item) = holder.create_new_container_item(&self.root_url) else {
                return false;
            };
            holder.apply(&mut item);
            item.copy_options_from(&self.parent_options);
            self.items.push(item);
            true
        }

        /// Mirrors `MediaServer::addItem`.
        pub fn add_item(&mut self, item_elem: &XmlElement) -> bool {
            let mut holder = ItemDescriptionHolder::new();
            if !holder.init(item_elem) {
                return false;
            }

            let resources = item_elem.get_elements_by_tag_name("res");
            if resources.is_empty() {
                return false;
            }

            let mut item: Option<InputItem> = None;

            for resource in resources {
                let Some(rez_type) = resource.get_attribute("protocolInfo") else {
                    continue;
                };

                if rez_type.starts_with("http-get:*:video/")
                    && holder.media_type == MediaType::Video
                {
                    if item.is_none() {
                        item = holder.create_new_item(resource);
                    }
                    holder.add_subtitle_slave(resource);
                } else if rez_type.starts_with("http-get:*:image/") {
                    match holder.media_type {
                        MediaType::Image => {
                            if item.is_none() {
                                item = holder.create_new_item(resource);
                            } else {
                                holder.set_artwork_url(resource);
                            }
                        }
                        MediaType::Video | MediaType::Audio => {
                            holder.set_artwork_url(resource);
                        }
                        MediaType::Container => {
                            self.diagnostics.push(
                                "Unexpected object.container in item enumeration".to_string(),
                            );
                            continue;
                        }
                    }
                } else if rez_type.starts_with("http-get:*:text/") {
                    if !resource.text.is_empty() {
                        holder.add_slave(&resource.text, SlaveType::Spu);
                    }
                } else if rez_type.starts_with("http-get:*:audio/") {
                    if holder.media_type == MediaType::Audio {
                        if item.is_none() {
                            item = holder.create_new_item(resource);
                        }
                    } else if !resource.text.is_empty() {
                        holder.add_slave(&resource.text, SlaveType::Generic);
                    }
                }
            }

            let Some(mut created) = item else {
                return false;
            };
            holder.apply(&mut created);
            created.copy_options_from(&self.parent_options);
            self.items.push(created);
            true
        }

        /// Mirrors `MediaServer::_browseAction`.
        pub fn browse_action(
            &self,
            transport: &dyn UpnpTransport,
            object_id: Option<&str>,
            browse_flag: &str,
            filter: &str,
            starting_index: &str,
            requested_count: &str,
            sort_criteria: &str,
        ) -> VlcResult<XmlDocument> {
            let obj_id = object_id.unwrap_or("0");
            let params = [
                ("ObjectID", obj_id),
                ("BrowseFlag", browse_flag),
                ("Filter", filter),
                ("StartingIndex", starting_index),
                ("RequestedCount", requested_count),
                ("SortCriteria", sort_criteria),
            ];
            transport.send_action(
                &self.original_url,
                CONTENT_DIRECTORY_SERVICE_TYPE,
                "Browse",
                &params,
            )
        }

        /// Mirrors `MediaServer::fetchContents` pagination and DIDL parsing.
        pub fn fetch_contents(&mut self, transport: &dyn UpnpTransport) -> bool {
            let mut starting_index: usize = 0;
            let mut requested_count: usize = DEFAULT_BROWSE_REQUESTED_COUNT;

            loop {
                let start_str = starting_index.to_string();
                let req_str = requested_count.to_string();

                let Ok(response) = self.browse_action(
                    transport,
                    self.object_id.as_deref(),
                    "BrowseDirectChildren",
                    "*",
                    &start_str,
                    &req_str,
                    "",
                ) else {
                    self.diagnostics
                        .push("No response from browse() action".to_string());
                    return false;
                };

                let total_matches: usize = response
                    .get_child_element_value("TotalMatches")
                    .and_then(|s| s.trim().parse().ok())
                    .unwrap_or(0);
                let number_returned: usize = response
                    .get_child_element_value("NumberReturned")
                    .and_then(|s| s.trim().parse().ok())
                    .unwrap_or(0);

                starting_index = starting_index.saturating_add(number_returned);
                let remaining = total_matches.saturating_sub(starting_index);
                requested_count = remaining;

                let Some(didl) = parse_browse_result(&response) else {
                    self.diagnostics
                        .push("browse() response parsing failed".to_string());
                    return false;
                };

                for container in didl.get_elements_by_tag_name("container") {
                    self.add_container(container);
                }
                for item in didl.get_elements_by_tag_name("item") {
                    self.add_item(item);
                }

                if remaining == 0 || number_returned == 0 {
                    break;
                }
            }

            true
        }
    }
}

// ---------------------------------------------------------------------------
// Namespace RD — UPnP Renderer Discovery
// ---------------------------------------------------------------------------

pub mod rd {
    use super::*;

    /// Crafts a `dlna://host:port` MRL from a renderer description URL (`RD::getUrl`).
    pub fn get_url(location: &str) -> Option<String> {
        let parsed = parse_url(location);
        if parsed.host.is_empty() {
            return None;
        }
        Some(format!("dlna://{}:{}", parsed.host, parsed.port))
    }

    /// Discovered UPnP/DLNA MediaRenderer (`RD::MediaRendererDesc`).
    #[derive(Debug, Clone, PartialEq)]
    pub struct MediaRendererDesc {
        pub udn: String,
        pub friendly_name: String,
        pub base_url: String,
        pub location: String,
        pub input_item: Option<RendererItem>,
    }

    impl MediaRendererDesc {
        pub fn new(
            udn: impl Into<String>,
            friendly_name: impl Into<String>,
            base_url: impl Into<String>,
            location: impl Into<String>,
        ) -> Self {
            Self {
                udn: udn.into(),
                friendly_name: friendly_name.into(),
                base_url: base_url.into(),
                location: location.into(),
                input_item: None,
            }
        }
    }

    /// Registry of discovered UPnP MediaRenderers (`RD::MediaRendererList`).
    #[derive(Debug, Default)]
    pub struct MediaRendererList {
        pub list: Vec<MediaRendererDesc>,
        pub published_items: Vec<RendererItem>,
        pub diagnostics: Vec<String>,
    }

    impl MediaRendererList {
        pub fn new() -> Self {
            Self::default()
        }

        /// Mirrors `MediaRendererList::getRenderer`.
        pub fn get_renderer(&self, udn: &str) -> Option<&MediaRendererDesc> {
            self.list.iter().find(|r| r.udn == udn)
        }

        /// Mirrors `MediaRendererList::addRenderer`.
        pub fn add_renderer(&mut self, mut desc: MediaRendererDesc) -> bool {
            let Some(mrl) = get_url(&desc.location) else {
                return false;
            };
            let extra_sout = format!("base_url={},url={}", desc.base_url, desc.location);
            let item = RendererItem::new(
                "stream_out_dlna",
                desc.friendly_name.clone(),
                mrl,
                extra_sout,
                None,
                "",
                DLNA_RENDERER_DEFAULT_FLAGS,
            );
            desc.input_item = Some(item.clone());
            self.published_items.push(item);
            self.list.push(desc);
            true
        }

        /// Mirrors `MediaRendererList::removeRenderer`.
        pub fn remove_renderer(&mut self, udn: &str) -> bool {
            let Some(pos) = self.list.iter().position(|r| r.udn == udn) else {
                return false;
            };
            let removed = self.list.remove(pos);
            if let Some(ref item) = removed.input_item {
                self.published_items.retain(|p| p.uri != item.uri || p.name != item.name);
            }
            true
        }

        /// Mirrors `MediaRendererList::parseNewRenderer`.
        pub fn parse_new_renderer(&mut self, doc: &XmlDocument, location: &str) {
            if location.is_empty() {
                return;
            }
            let base_url = parse_base_url(doc).unwrap_or(location);

            for device_elem in doc.get_elements_by_tag_name("device") {
                let friendly_name = device_elem
                    .get_child_element_value("friendlyName")
                    .unwrap_or_default();
                if friendly_name.is_empty() {
                    self.diagnostics.push("No friendlyName!".to_string());
                }

                let Some(udn) = device_elem.get_child_element_value("UDN") else {
                    self.diagnostics.push("No UDN".to_string());
                    continue;
                };

                if self.get_renderer(udn).is_some() {
                    self.diagnostics
                        .push(format!("Renderer with UDN '{udn}' already exists."));
                    continue;
                }

                let renderer =
                    MediaRendererDesc::new(udn, friendly_name, base_url, location);
                self.add_renderer(renderer);
            }
        }

        /// Handles UPnP renderer discovery events (`MediaRendererList::onEvent`).
        pub fn handle_event(
            &mut self,
            event_type: UpnpEventType,
            event: &UpnpEvent,
            user_data: &str,
            transport: &dyn UpnpTransport,
        ) -> VlcResult<()> {
            if user_data != MEDIA_RENDERER_DEVICE_TYPE {
                return Ok(());
            }

            match event_type {
                UpnpEventType::DiscoverySearchResult => {
                    if let UpnpEvent::Discovery(disc) = event {
                        let doc = transport.download_xml_doc(&disc.location)?;
                        self.parse_new_renderer(&doc, &disc.location);
                    }
                }
                UpnpEventType::DiscoveryAdvertisementByeBye => {
                    if let UpnpEvent::Discovery(disc) = event {
                        self.remove_renderer(&disc.device_id);
                    }
                }
                UpnpEventType::DiscoverySearchTimeout => {
                    self.diagnostics.push("search timeout".to_string());
                }
                _ => {}
            }
            Ok(())
        }
    }

    /// Mirrors `RD::SearchThread`.
    pub fn run_search(transport: &dyn UpnpTransport) -> VlcResult<()> {
        transport.search_async(
            UPNP_SEARCH_TIMEOUT_SECONDS,
            MEDIA_RENDERER_DEVICE_TYPE,
            MEDIA_RENDERER_DEVICE_TYPE,
        )
    }

    /// Lifecycle handle mirroring `renderer_discovery_sys_t` (`OpenRD` / `CloseRD`).
    #[derive(Debug)]
    pub struct RendererDiscoverySys {
        pub renderer_list: MediaRendererList,
    }

    impl RendererDiscoverySys {
        pub fn open(transport: &dyn UpnpTransport) -> VlcResult<Self> {
            run_search(transport)?;
            Ok(Self {
                renderer_list: MediaRendererList::new(),
            })
        }
    }
}

impl fmt::Display for UpnpEventType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

// ---------------------------------------------------------------------------
// Deterministic Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    struct MockTransport {
        device_docs: HashMap<String, String>,
        browse_pages: HashMap<String, String>,
    }

    impl UpnpTransport for MockTransport {
        fn download_xml_doc(&self, location: &str) -> VlcResult<XmlDocument> {
            let xml = self
                .device_docs
                .get(location)
                .ok_or_else(|| VlcError::NotFound(location.to_string()))?;
            XmlDocument::parse(xml)
        }

        fn send_action(
            &self,
            _control_url: &str,
            _service_type: &str,
            _action_name: &str,
            params: &[(&str, &str)],
        ) -> VlcResult<XmlDocument> {
            let start = params
                .iter()
                .find(|(k, _)| *k == "StartingIndex")
                .map(|(_, v)| *v)
                .unwrap_or("0");
            let xml = self
                .browse_pages
                .get(start)
                .ok_or_else(|| VlcError::NotFound(format!("page {start}")))?;
            XmlDocument::parse(xml)
        }

        fn search_async(&self, _timeout_secs: u32, _target: &str, _cookie: &str) -> VlcResult<()> {
            Ok(())
        }
    }

    #[test]
    fn parse_browse_result_recovers_missing_sec_namespace() {
        // Escaped DIDL fragment referencing undeclared `sec:CaptionInfo`
        let soap_xml = r#"<u:BrowseResponse xmlns:u="urn:schemas-upnp-org:service:ContentDirectory:1">
            <Result>&lt;DIDL-Lite xmlns="urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:upnp="urn:schemas-upnp-org:metadata-1-0/upnp/"&gt;&lt;item id="42"&gt;&lt;dc:title&gt;Demo&lt;/dc:title&gt;&lt;sec:CaptionInfo&gt;http://host/sub.srt&lt;/sec:CaptionInfo&gt;&lt;/item&gt;&lt;/DIDL-Lite&gt;</Result>
        </u:BrowseResponse>"#;
        let doc = XmlDocument::parse(soap_xml).expect("valid SOAP XML");
        let didl = parse_browse_result(&doc).expect("DIDL-Lite extracted");
        assert_eq!(didl.name, "DIDL-Lite");
        let items = didl.get_elements_by_tag_name("item");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].get_attribute("id"), Some("42"));
        assert_eq!(
            items[0].get_child_element_value("sec:CaptionInfo"),
            Some("http://host/sub.srt")
        );
    }

    #[test]
    fn sd_media_server_discovery_icon_and_scheme_rewrite() {
        let desc_xml = r#"<?xml version="1.0"?>
        <root xmlns="urn:schemas-upnp-org:device-1-0">
            <device>
                <deviceType>urn:schemas-upnp-org:device:MediaServer:1</deviceType>
                <friendlyName>NAS Box</friendlyName>
                <UDN>uuid:nas-001</UDN>
                <iconList>
                    <icon><width>48</width><height>48</height><url>/small.png</url></icon>
                    <icon><width>120</width><height>120</height><url>/large.png</url></icon>
                </iconList>
                <serviceList>
                    <service>
                        <serviceType>urn:schemas-upnp-org:service:ContentDirectory:1</serviceType>
                        <controlURL>/ctl/ContentDir</controlURL>
                    </service>
                </serviceList>
            </device>
        </root>"#;

        let mut transport = MockTransport {
            device_docs: HashMap::new(),
            browse_pages: HashMap::new(),
        };
        transport.device_docs.insert(
            "https://192.168.1.50:8200/rootDesc.xml".to_string(),
            desc_xml.to_string(),
        );

        let mut list = sd::MediaServerList::new(None);
        let ev = UpnpEvent::Discovery(UpnpDiscoveryEvent {
            location: "https://192.168.1.50:8200/rootDesc.xml".to_string(),
            device_id: "uuid:nas-001".to_string(),
        });
        list.handle_event(
            UpnpEventType::DiscoverySearchResult,
            &ev,
            MEDIA_SERVER_DEVICE_TYPE,
            &transport,
        )
        .expect("discovery handled");

        assert_eq!(list.list.len(), 1);
        let srv = &list.list[0];
        assert_eq!(srv.friendly_name, "NAS Box");
        assert_eq!(srv.icon_url, "https://192.168.1.50:8200/large.png");
        let item = srv.input_item.as_ref().expect("input item created");
        assert_eq!(
            item.uri,
            "upnps://192.168.1.50:8200/ctl/ContentDir?ObjectID=0"
        );
        assert!(list.remove_server("uuid:nas-001"));
        assert!(list.list.is_empty());
    }

    #[test]
    fn access_browse_pagination_and_item_metadata() {
        let page0 = r#"<BrowseResponse>
            <TotalMatches>2</TotalMatches>
            <NumberReturned>1</NumberReturned>
            <Result>&lt;DIDL-Lite&gt;
                &lt;container id="dir/1"&gt;
                    &lt;dc:title&gt;Movies&lt;/dc:title&gt;
                    &lt;upnp:class&gt;object.container.storageFolder&lt;/upnp:class&gt;
                &lt;/container&gt;
            &lt;/DIDL-Lite&gt;</Result>
        </BrowseResponse>"#;
        let page1 = r#"<BrowseResponse>
            <TotalMatches>2</TotalMatches>
            <NumberReturned>1</NumberReturned>
            <Result>&lt;DIDL-Lite&gt;
                &lt;item id="vid/9"&gt;
                    &lt;dc:title&gt;Big Buck Bunny&lt;/dc:title&gt;
                    &lt;upnp:class&gt;object.item.videoItem&lt;/upnp:class&gt;
                    &lt;upnp:artist&gt;Blender&lt;/upnp:artist&gt;
                    &lt;res protocolInfo="http-get:*:video/mp4:*" duration="0:09:56" pv:subtitleFileUri="http://192.168.1.50/sub.srt"&gt;http://192.168.1.50/bbb.mp4&lt;/res&gt;
                    &lt;res protocolInfo="http-get:*:image/jpeg:*"&gt;http://192.168.1.50/poster.jpg&lt;/res&gt;
                &lt;/item&gt;
            &lt;/DIDL-Lite&gt;</Result>
        </BrowseResponse>"#;

        let mut transport = MockTransport {
            device_docs: HashMap::new(),
            browse_pages: HashMap::new(),
        };
        transport.browse_pages.insert("0".to_string(), page0.to_string());
        transport.browse_pages.insert("1".to_string(), page1.to_string());

        let mut server = access::MediaServer::new(
            "upnp://192.168.1.50:8200/ctl/ContentDir?ObjectID=root%2F0",
            vec!["network-caching=1000".to_string()],
        );
        assert_eq!(server.object_id.as_deref(), Some("root/0"));
        assert_eq!(
            server.original_url,
            "http://192.168.1.50:8200/ctl/ContentDir"
        );
        assert!(server.fetch_contents(&transport));
        assert_eq!(server.items.len(), 2);

        assert_eq!(
            server.items[0].uri,
            "upnp://192.168.1.50:8200/ctl/ContentDir?ObjectID=dir%2F1"
        );
        assert_eq!(server.items[0].item_type, InputItemType::Directory);

        let vid = &server.items[1];
        assert_eq!(vid.name, "Big Buck Bunny");
        assert_eq!(vid.duration, vlc_tick_from_sec(9 * 60 + 56));
        assert_eq!(vid.meta.get("artist"), Some("Blender"));
        assert_eq!(vid.artwork_url.as_deref(), Some("http://192.168.1.50/poster.jpg"));
        assert_eq!(vid.slaves.len(), 1);
        assert_eq!(vid.slaves[0].uri, "http://192.168.1.50/sub.srt");
        assert_eq!(vid.options, vec!["network-caching=1000".to_string()]);
    }

    #[test]
    fn rd_renderer_discovery_and_dlna_url() {
        assert_eq!(
            rd::get_url("http://192.168.1.77:49152/desc.xml").as_deref(),
            Some("dlna://192.168.1.77:49152")
        );

        let desc_xml = r#"<root>
            <URLBase>http://192.168.1.77:49152</URLBase>
            <device>
                <friendlyName>Living Room TV</friendlyName>
                <UDN>uuid:tv-99</UDN>
            </device>
        </root>"#;
        let doc = XmlDocument::parse(desc_xml).expect("renderer XML");
        let mut rd_list = rd::MediaRendererList::new();
        rd_list.parse_new_renderer(&doc, "http://192.168.1.77:49152/desc.xml");

        assert_eq!(rd_list.list.len(), 1);
        let item = rd_list.list[0]
            .input_item
            .as_ref()
            .expect("renderer item built");
        assert_eq!(item.sout_type, "stream_out_dlna");
        assert_eq!(item.uri, "dlna://192.168.1.77:49152");
        assert_eq!(
            item.extra_sout,
            "base_url=http://192.168.1.77:49152,url=http://192.168.1.77:49152/desc.xml"
        );
        assert_eq!(item.flags, DLNA_RENDERER_DEFAULT_FLAGS);
    }

    #[test]
    fn upnp_i11e_cb_completes_and_interrupts_cleanly() {
        let cb = access::UpnpI11eCb::new();
        assert!(cb.complete());
        assert!(cb.wait_timeout(Duration::from_millis(2)).is_ok());

        let cb_int = access::UpnpI11eCb::new();
        cb_int.interrupt();
        assert_eq!(cb_int.wait_timeout(Duration::from_millis(2)), Err(VlcError::Eof));
    }
}
