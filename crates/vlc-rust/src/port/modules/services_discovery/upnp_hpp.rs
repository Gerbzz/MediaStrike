//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/upnp.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/services_discovery/upnp.hpp`
//! - Copyright (C) 2004-2018 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::BTreeSet;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// UPnP MediaServer device type URN.
pub const MEDIA_SERVER_DEVICE_TYPE: &str = "urn:schemas-upnp-org:device:MediaServer:1";
/// UPnP MediaRenderer device type URN.
pub const MEDIA_RENDERER_DEVICE_TYPE: &str = "urn:schemas-upnp-org:device:MediaRenderer:1";
/// UPnP ContentDirectory service type URN.
pub const CONTENT_DIRECTORY_SERVICE_TYPE: &str = "urn:schemas-upnp-org:service:ContentDirectory:1";
/// SAT>IP server device type URN.
pub const SATIP_SERVER_DEVICE_TYPE: &str = "urn:ses-com:device:SatIPServer:1";

/// libupnp success status code (`UPNP_E_SUCCESS`).
pub const UPNP_E_SUCCESS: i32 = 0;
/// libupnp generic error status code.
pub const UPNP_E_INTERNAL_ERROR: i32 = -100;
/// Default discovery search timeout in seconds (`UPNP_SEARCH_TIMEOUT_SECONDS`).
pub const UPNP_SEARCH_TIMEOUT_SECONDS: u32 = 15;

/// UPnP callback event type (`Upnp_EventType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum UpnpEventType {
    DiscoveryAdvertisementAlive,
    DiscoverySearchResult,
    DiscoveryAdvertisementByebye,
    DiscoverySearchTimeout,
    EventSubscribeComplete,
    EventReceived,
    EventAutorenewalFailed,
    EventSubscriptionExpired,
    ControlActionComplete,
    Other(i32),
}

/// Payload carried by UPnP listener/callback events (`UpnpEventPtr`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum UpnpEvent {
    #[default]
    None,
    Discovery {
        device_id: String,
        location: String,
        document: Option<XmlElement>,
    },
    ActionComplete {
        action_result: Option<XmlElement>,
    },
}

/// Listener interface mirrored from `UpnpInstanceWrapper::Listener`.
pub trait UpnpListener {
    fn on_event(
        &mut self,
        event_type: UpnpEventType,
        event: &UpnpEvent,
        user_data: Option<&str>,
    ) -> i32;
}

/// Minimal pure-Rust XML element node mirroring the `IXML_Element` / `IXML_Document`
/// queries used by the UPnP discovery, access, and renderer modules.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XmlElement {
    pub tag: String,
    pub text: Option<String>,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<XmlElement>,
}

impl XmlElement {
    pub fn new(tag: impl Into<String>) -> Self {
        Self {
            tag: tag.into(),
            text: None,
            attributes: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn with_text(tag: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            tag: tag.into(),
            text: Some(text.into()),
            attributes: Vec::new(),
            children: Vec::new(),
        }
    }

    pub fn with_attr(mut self, key: impl Into<String>, val: impl Into<String>) -> Self {
        self.attributes.push((key.into(), val.into()));
        self
    }

    pub fn with_child(mut self, child: XmlElement) -> Self {
        self.children.push(child);
        self
    }

    pub fn attribute(&self, name: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// Equivalent to `xml_getChildElementValue(p_parent, psz_tag_name)`.
    pub fn child_value(&self, tag_name: &str) -> Option<&str> {
        self.elements_by_tag_name(tag_name)
            .into_iter()
            .next()
            .and_then(|elem| elem.text.as_deref())
    }

    /// Equivalent to `ixmlElement_getElementsByTagName` / `ixmlDocument_getElementsByTagName`.
    pub fn elements_by_tag_name<'a>(&'a self, tag_name: &str) -> Vec<&'a XmlElement> {
        let mut out = Vec::new();
        self.collect_by_tag_name(tag_name, &mut out);
        out
    }

    fn collect_by_tag_name<'a>(&'a self, tag_name: &str, out: &mut Vec<&'a XmlElement>) {
        if self.tag == tag_name {
            out.push(self);
        }
        for child in &self.children {
            child.collect_by_tag_name(tag_name, out);
        }
    }
}

/// Item type classification mirroring VLC `input_item_type_e`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
}

/// Slave media classification mirroring `slave_type`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum SlaveType {
    Spu,
    Generic,
}

/// Auxiliary slave resource attached to an `InputItem` (`input_item_slave`).
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct InputItemSlave {
    pub uri: String,
    pub slave_type: SlaveType,
}

/// Pure-Rust representation of `input_item_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub item_type: InputItemType,
    pub is_net: bool,
    pub setting: Option<String>,
    pub options: Vec<String>,
    pub slaves: Vec<InputItemSlave>,
    pub meta: VlcMeta,
}

impl InputItem {
    pub fn new_directory(uri: impl Into<String>, name: impl Into<String>, is_net: bool) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration: VLC_TICK_INVALID,
            item_type: InputItemType::Directory,
            is_net,
            ..Self::default()
        }
    }

    pub fn new_ext(
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
        item_type: InputItemType,
        is_net: bool,
    ) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration,
            item_type,
            is_net,
            ..Self::default()
        }
    }

    pub fn set_setting(&mut self, setting: impl Into<String>) {
        self.setting = Some(setting.into());
    }

    pub fn add_option(&mut self, opt: impl Into<String>) {
        self.options.push(opt.into());
    }

    pub fn set_artwork_url(&mut self, url: impl Into<String>) {
        self.meta.set("artwork_url", url);
    }

    pub fn set_description(&mut self, desc: impl Into<String>) {
        self.meta.set("description", desc);
    }
}

/// Pure-Rust representation of `vlc_renderer_item_t`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcRendererItem {
    pub sout_name: String,
    pub name: String,
    pub uri: String,
    pub extra_sout: String,
    pub icon_uri: String,
    pub flags: u32,
}

/// Parse URL into `(scheme, host, port_opt, path_and_query)`.
fn parse_url_parts(url: &str) -> Option<(&str, &str, Option<u16>, &str)> {
    let scheme_end = url.find("://")?;
    let scheme = &url[..scheme_end];
    let after_scheme = &url[scheme_end + 3..];
    let (authority, rest) = match after_scheme.find('/') {
        Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
        None => (after_scheme, ""),
    };
    if authority.is_empty() {
        return None;
    }
    let (host, port) = if let Some(colon) = authority.rfind(':') {
        let port_str = &authority[colon + 1..];
        if let Ok(p) = port_str.parse::<u16>() {
            (&authority[..colon], Some(p))
        } else {
            (authority, None)
        }
    } else {
        (authority, None)
    };
    Some((scheme, host, port, rest))
}

/// Resolve a relative URL against a base URL (`UpnpResolveURL2` semantics).
fn resolve_url(base_url: &str, rel_url: &str) -> String {
    if rel_url.starts_with("http://") || rel_url.starts_with("https://") {
        return rel_url.to_owned();
    }
    if let Some((scheme, host, port, path)) = parse_url_parts(base_url) {
        let origin = match port {
            Some(p) => format!("{scheme}://{host}:{p}"),
            None => format!("{scheme}://{host}"),
        };
        if rel_url.starts_with('/') {
            return format!("{origin}{rel_url}");
        }
        let base_dir = match path.rfind('/') {
            Some(idx) => &path[..=idx],
            None => "/",
        };
        return format!("{origin}{base_dir}{rel_url}");
    }
    rel_url.to_owned()
}

/// Percent-encode a string for `ObjectID=` query parameters (`vlc_uri_encode`).
fn uri_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input.as_bytes() {
        let unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if unreserved {
            out.push(b as char);
        } else {
            out.push('%');
            out.push(hex_upper(b >> 4));
            out.push(hex_upper(b & 0x0F));
        }
    }
    out
}

fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        10..=15 => (b'A' + (nibble - 10)) as char,
        _ => '0',
    }
}

/// Percent-decode a query parameter value (`vlc_uri_decode`).
fn uri_decode(input: &str) -> String {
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

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Parse UPnP `HH:MM:SS` duration string into `VlcTick`.
fn parse_duration_hms(raw: &str) -> Option<VlcTick> {
    let trimmed = raw.trim();
    let mut parts = trimmed.split(':');
    let h: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let s_part = parts.next()?;
    let s_int = s_part.split('.').next().unwrap_or(s_part);
    let s: i64 = s_int.parse().ok()?;
    Some(vlc_tick_from_sec(h * 3600 + m * 60 + s))
}

/// Extract `<URLBase>` from a device description document (`parseBaseUrl`).
fn parse_base_url(doc: &XmlElement) -> Option<&str> {
    doc.child_value("URLBase")
}

/// Services Discovery (`namespace SD`) types and discovery list state machine.
pub mod sd {
    use super::*;

    /// Pure-Rust representation of `services_discovery_t` state needed by `MediaServerList`.
    #[derive(Debug, Clone, Default)]
    pub struct ServicesDiscoveryContext {
        pub satip_channellist_url: Option<String>,
        pub items: Vec<InputItem>,
        pub logs: Vec<String>,
    }

    impl ServicesDiscoveryContext {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn add_item(&mut self, item: InputItem) {
            self.items.push(item);
        }

        pub fn remove_item_by_uri_and_name(&mut self, uri: &str, name: &str) {
            self.items
                .retain(|item| !(item.uri == uri && item.name == name));
        }
    }

    /// Discovered UPnP MediaServer or SAT>IP server descriptor (`SD::MediaServerDesc`).
    #[derive(Debug, Clone, PartialEq, Eq)]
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

        /// Builds the VLC directory access MRL (`upnp://...` / `upnps://...`) for this server.
        pub fn build_mrl(&self) -> VlcResult<String> {
            if self.is_sat_ip {
                return Ok(self.location.clone());
            }
            if !self.location.starts_with("http://") && !self.location.starts_with("https://") {
                return Err(VlcError::Unsupported(format!(
                    "unexpected underlying protocol for location: {}",
                    self.location
                )));
            }
            let suffix = self.location.strip_prefix("http").unwrap_or(&self.location);
            let mut mrl = format!("upnp{suffix}");
            if self.location.contains('?') {
                mrl.push_str("&ObjectID=0");
            } else {
                mrl.push_str("?ObjectID=0");
            }
            Ok(mrl)
        }
    }

    /// UPnP MediaServer discovery list (`SD::MediaServerList`).
    #[derive(Debug, Clone, Default)]
    pub struct MediaServerList {
        sd: ServicesDiscoveryContext,
        list: Vec<MediaServerDesc>,
    }

    impl MediaServerList {
        pub fn new(sd: ServicesDiscoveryContext) -> Self {
            Self {
                sd,
                list: Vec::new(),
            }
        }

        pub fn sd(&self) -> &ServicesDiscoveryContext {
            &self.sd
        }

        pub fn sd_mut(&mut self) -> &mut ServicesDiscoveryContext {
            &mut self.sd
        }

        pub fn servers(&self) -> &[MediaServerDesc] {
            &self.list
        }

        pub fn add_server(&mut self, mut desc: MediaServerDesc) -> bool {
            if self.get_server(&desc.udn).is_some() {
                return false;
            }

            let mut input_item = if desc.is_sat_ip {
                let mut item =
                    InputItem::new_directory(&desc.location, &desc.friendly_name, true);
                item.set_setting(SATIP_SERVER_DEVICE_TYPE);
                item.add_option(format!("satip-host={}", desc.sat_ip_host));
                item
            } else {
                let Ok(mrl) = desc.build_mrl() else {
                    self.sd.logs.push(
                        "Unexpected underlying protocol, the UPNP module supports HTTP/HTTPS"
                            .to_owned(),
                    );
                    return false;
                };
                let mut item = InputItem::new_directory(mrl, &desc.friendly_name, true);
                item.set_setting(MEDIA_SERVER_DEVICE_TYPE);
                item
            };

            if !desc.icon_url.is_empty() {
                input_item.set_artwork_url(&desc.icon_url);
            }
            input_item.set_description(&desc.udn);

            desc.input_item = Some(input_item.clone());
            self.sd.add_item(input_item);
            self.list.push(desc);
            true
        }

        pub fn remove_server(&mut self, udn: &str) {
            let Some(pos) = self.list.iter().position(|s| s.udn == udn) else {
                return;
            };
            let removed = self.list.remove(pos);
            if let Some(item) = &removed.input_item {
                self.sd
                    .remove_item_by_uri_and_name(&item.uri, &item.name);
            }
        }

        pub fn get_server(&self, udn: &str) -> Option<&MediaServerDesc> {
            self.list.iter().find(|s| s.udn == udn)
        }

        pub fn get_server_mut(&mut self, udn: &str) -> Option<&mut MediaServerDesc> {
            self.list.iter_mut().find(|s| s.udn == udn)
        }

        pub fn parse_new_server(&mut self, doc: &XmlElement, location: &str) {
            if location.is_empty() {
                self.sd.logs.push("Empty location".to_owned());
                return;
            }

            let base_url = parse_base_url(doc).unwrap_or(location).to_owned();
            let device_list = doc.elements_by_tag_name("device");
            let media_prefix = &MEDIA_SERVER_DEVICE_TYPE[..MEDIA_SERVER_DEVICE_TYPE.len() - 1];
            let satip_prefix = &SATIP_SERVER_DEVICE_TYPE[..SATIP_SERVER_DEVICE_TYPE.len() - 1];
            let cd_prefix =
                &CONTENT_DIRECTORY_SERVICE_TYPE[..CONTENT_DIRECTORY_SERVICE_TYPE.len() - 1];

            for device_elem in device_list {
                let Some(device_type) = device_elem.child_value("deviceType") else {
                    continue;
                };
                if !device_type.starts_with(media_prefix) && !device_type.starts_with(satip_prefix)
                {
                    continue;
                }
                let Some(udn) = device_elem.child_value("UDN") else {
                    continue;
                };
                if self.get_server(udn).is_some() {
                    continue;
                }
                let Some(friendly_name) = device_elem.child_value("friendlyName") else {
                    continue;
                };

                let icon_url = Self::get_icon_url(device_elem, &base_url);

                if device_type.starts_with(satip_prefix) {
                    self.parse_satip_server(device_elem, &base_url, udn, friendly_name, &icon_url);
                }

                for service_elem in device_elem.elements_by_tag_name("service") {
                    let Some(service_type) = service_elem.child_value("serviceType") else {
                        continue;
                    };
                    if !service_type.starts_with(cd_prefix) {
                        continue;
                    }
                    let Some(control_url) = service_elem.child_value("controlURL") else {
                        continue;
                    };
                    let resolved = resolve_url(&base_url, control_url);
                    let server = MediaServerDesc::new(udn, friendly_name, resolved, &icon_url);
                    let _ = self.add_server(server);
                }
            }
        }

        pub fn parse_satip_server(
            &mut self,
            device_elem: &XmlElement,
            base_url: &str,
            udn: &str,
            friendly_name: &str,
            icon_url: &str,
        ) {
            let host = parse_url_parts(base_url)
                .map(|(_, h, _, _)| h.to_owned())
                .unwrap_or_default();

            if let Some(custom_playlist) = self.sd.satip_channellist_url.clone() {
                let mut server =
                    MediaServerDesc::new(udn, friendly_name, custom_playlist, icon_url);
                server.sat_ip_host = host;
                server.is_sat_ip = true;
                let _ = self.add_server(server);
                return;
            }

            if let Some(m3u_url) = device_elem.child_value("satip:X_SATIPM3U") {
                let resolved = if m3u_url.starts_with("http") {
                    m3u_url.to_owned()
                } else {
                    resolve_url(base_url, m3u_url)
                };
                let mut server = MediaServerDesc::new(udn, friendly_name, resolved, icon_url);
                server.sat_ip_host = host;
                server.is_sat_ip = true;
                let _ = self.add_server(server);
            }
        }

        pub fn get_icon_url(device_elem: &XmlElement, base_url: &str) -> String {
            let mut best_url = String::new();
            let mut max_width: u32 = 0;
            let mut max_height: u32 = 0;

            if let Some(icon_list) = device_elem.elements_by_tag_name("iconList").into_iter().next()
            {
                for icon in icon_list.elements_by_tag_name("icon") {
                    let Some(w_str) = icon.child_value("width") else {
                        continue;
                    };
                    let Some(h_str) = icon.child_value("height") else {
                        continue;
                    };
                    let (Ok(width), Ok(height)) =
                        (w_str.trim().parse::<u32>(), h_str.trim().parse::<u32>())
                    else {
                        continue;
                    };
                    if width <= max_width || height <= max_height {
                        continue;
                    }
                    let Some(url) = icon.child_value("url") else {
                        continue;
                    };
                    max_width = width;
                    max_height = height;
                    best_url = url.to_owned();
                }
            }

            if best_url.is_empty() {
                return best_url;
            }
            if let Some((scheme, host, port, _)) = parse_url_parts(base_url) {
                let port_num = port.unwrap_or(0);
                format!("{scheme}://{host}:{port_num}{best_url}")
            } else {
                best_url
            }
        }
    }

    impl UpnpListener for MediaServerList {
        fn on_event(
            &mut self,
            event_type: UpnpEventType,
            event: &UpnpEvent,
            user_data: Option<&str>,
        ) -> i32 {
            if user_data != Some(MEDIA_SERVER_DEVICE_TYPE) {
                return 0;
            }

            match event_type {
                UpnpEventType::DiscoveryAdvertisementAlive
                | UpnpEventType::DiscoverySearchResult => {
                    if let UpnpEvent::Discovery {
                        location,
                        document: Some(doc),
                        ..
                    } = event
                    {
                        self.parse_new_server(doc, location);
                    }
                }
                UpnpEventType::DiscoveryAdvertisementByebye => {
                    if let UpnpEvent::Discovery { device_id, .. } = event {
                        self.remove_server(device_id);
                    }
                }
                UpnpEventType::EventSubscribeComplete => {
                    self.sd.logs.push("subscription complete".to_owned());
                }
                UpnpEventType::DiscoverySearchTimeout => {
                    self.sd.logs.push("search timeout".to_owned());
                }
                UpnpEventType::EventReceived
                | UpnpEventType::EventAutorenewalFailed
                | UpnpEventType::EventSubscriptionExpired => {}
                UpnpEventType::ControlActionComplete | UpnpEventType::Other(_) => {
                    self.sd.logs.push(format!("unhandled event: {event_type:?}"));
                }
            }
            UPNP_E_SUCCESS
        }
    }
}

/// Directory access (`namespace Access`) interruptible callback & ContentDirectory browser.
pub mod access {
    use super::*;

    type CallbackFn = Box<dyn FnMut(UpnpEventType, &UpnpEvent) + Send + 'static>;

    struct UpnpI11eInner {
        ref_count: usize,
        signaled: bool,
        interrupted: bool,
        callback: Option<CallbackFn>,
    }

    /// Interruptible UPnP async callback handle (`Access::Upnp_i11e_cb`).
    ///
    /// Maintains a 2-owner refcount (`caller` + `libupnp` async worker) protected by a
    /// mutex and condition variable so either completion or interrupt releases cleanly.
    #[derive(Clone)]
    pub struct UpnpI11eCb {
        inner: Arc<Mutex<UpnpI11eInner>>,
        cvar: Arc<Condvar>,
    }

    impl UpnpI11eCb {
        pub fn new<F>(callback: F) -> Self
        where
            F: FnMut(UpnpEventType, &UpnpEvent) + Send + 'static,
        {
            Self {
                inner: Arc::new(Mutex::new(UpnpI11eInner {
                    ref_count: 2,
                    signaled: false,
                    interrupted: false,
                    callback: Some(Box::new(callback)),
                })),
                cvar: Arc::new(Condvar::new()),
            }
        }

        /// Interrupts a pending `wait_and_release` call (`vlc_interrupt_kill` counterpart).
        pub fn interrupt(&self) {
            if let Ok(mut guard) = self.inner.lock() {
                guard.interrupted = true;
                self.cvar.notify_all();
            }
        }

        /// Blocks until `run` finishes or `interrupt` is signaled, then releases the caller ref.
        pub fn wait_and_release(&self) {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            while !guard.signaled && !guard.interrupted {
                match self.cvar.wait(guard) {
                    Ok(g) => guard = g,
                    Err(_) => return,
                }
            }
            guard.ref_count = guard.ref_count.saturating_sub(1);
            if guard.ref_count == 0 {
                guard.callback = None;
            }
        }

        /// Bounded wait variant returning `true` if signaled or interrupted before `timeout`.
        pub fn wait_and_release_timeout(&self, timeout: Duration) -> bool {
            let Ok(guard) = self.inner.lock() else {
                return false;
            };
            let result = self
                .cvar
                .wait_timeout_while(guard, timeout, |g| !g.signaled && !g.interrupted);
            let Ok((mut guard, wait_res)) = result else {
                return false;
            };
            let ready = !wait_res.timed_out();
            guard.ref_count = guard.ref_count.saturating_sub(1);
            if guard.ref_count == 0 {
                guard.callback = None;
            }
            ready
        }

        /// Current reference count (2 initially, 0 once both caller and async side complete).
        pub fn ref_count(&self) -> usize {
            self.inner.lock().map(|g| g.ref_count).unwrap_or(0)
        }

        /// Async completion callback entrypoint (`Upnp_i11e_cb::run`).
        pub fn run(&self, event_type: UpnpEventType, event: &UpnpEvent) -> i32 {
            let Ok(mut guard) = self.inner.lock() else {
                return UPNP_E_INTERNAL_ERROR;
            };
            guard.ref_count = guard.ref_count.saturating_sub(1);
            if guard.ref_count == 0 {
                guard.callback = None;
                return 0;
            }
            if let Some(cb) = guard.callback.as_mut() {
                cb(event_type, event);
            }
            guard.signaled = true;
            self.cvar.notify_all();
            0
        }
    }

    #[derive(Debug, Copy, Clone, Eq, PartialEq)]
    enum MediaType {
        Video,
        Audio,
        Image,
        Container,
    }

    struct ItemDescriptionHolder<'a> {
        object_id: &'a str,
        title: &'a str,
        artist: Option<&'a str>,
        genre: Option<&'a str>,
        album: Option<&'a str>,
        date: Option<&'a str>,
        orig_track_nb: Option<&'a str>,
        album_artist: Option<&'a str>,
        album_art: Option<&'a str>,
        media_type: MediaType,
        slaves: BTreeSet<InputItemSlave>,
    }

    impl<'a> ItemDescriptionHolder<'a> {
        fn parse(elem: &'a XmlElement) -> Option<Self> {
            let object_id = elem.attribute("id")?;
            let title = elem.child_value("dc:title")?;
            let media_class = elem.child_value("upnp:class")?;
            let media_type = if media_class.starts_with("object.item.videoItem") {
                MediaType::Video
            } else if media_class.starts_with("object.item.audioItem") {
                MediaType::Audio
            } else if media_class.starts_with("object.item.imageItem") {
                MediaType::Image
            } else if media_class.starts_with("object.container") {
                MediaType::Container
            } else {
                return None;
            };

            let mut holder = Self {
                object_id,
                title,
                artist: elem.child_value("upnp:artist"),
                genre: elem.child_value("upnp:genre"),
                album: elem.child_value("upnp:album"),
                date: elem.child_value("dc:date"),
                orig_track_nb: elem.child_value("upnp:originalTrackNumber"),
                album_artist: elem.child_value("upnp:albumArtist"),
                album_art: elem.child_value("upnp:albumArtURI"),
                media_type,
                slaves: BTreeSet::new(),
            };

            let sub = elem
                .child_value("sec:CaptionInfo")
                .or_else(|| elem.child_value("sec:CaptionInfoEx"))
                .or_else(|| elem.child_value("pv:subtitlefile"));
            if let Some(sub_uri) = sub {
                holder.add_slave(sub_uri, SlaveType::Spu);
            }
            Some(holder)
        }

        fn add_slave(&mut self, uri: &str, slave_type: SlaveType) {
            self.slaves.insert(InputItemSlave {
                uri: uri.to_owned(),
                slave_type,
            });
        }

        fn add_subtitle_slave(&mut self, resource: &XmlElement) {
            if self.slaves.is_empty() {
                if let Some(uri) = resource.attribute("pv:subtitleFileUri") {
                    self.add_slave(uri, SlaveType::Spu);
                }
            }
        }

        fn set_artwork_url(&mut self, resource: &'a XmlElement) {
            self.album_art = resource.text.as_deref();
        }

        fn apply(&self, item: &mut InputItem) {
            if let Some(v) = self.artist {
                item.meta.set("artist", v);
            }
            if let Some(v) = self.genre {
                item.meta.set("genre", v);
            }
            if let Some(v) = self.album {
                item.meta.set("album", v);
            }
            if let Some(v) = self.date {
                item.meta.set("date", v);
            }
            if let Some(v) = self.orig_track_nb {
                item.meta.set("track_number", v);
            }
            if let Some(v) = self.album_artist {
                item.meta.set("album_artist", v);
            }
            if let Some(v) = self.album_art {
                item.set_artwork_url(v);
            }
            for slave in &self.slaves {
                item.slaves.push(slave.clone());
            }
        }

        fn create_new_item(&self, resource: &XmlElement) -> Option<InputItem> {
            let resource_url = resource.text.as_deref()?;
            let duration = resource
                .attribute("duration")
                .and_then(parse_duration_hms)
                .unwrap_or(VLC_TICK_INVALID);
            Some(InputItem::new_ext(
                resource_url,
                self.title,
                duration,
                InputItemType::File,
                true,
            ))
        }

        fn create_new_container_item(&self, root_url: &str) -> InputItem {
            let encoded_id = uri_encode(self.object_id);
            let delim = if root_url.contains('?') { '&' } else { '?' };
            let url = format!("{root_url}{delim}ObjectID={encoded_id}");
            InputItem::new_directory(url, self.title, true)
        }
    }

    /// Directory node collecting browsed containers and items (`input_item_node_t`).
    #[derive(Debug, Clone, Default)]
    pub struct InputItemNode {
        pub parent_options: Vec<String>,
        pub children: Vec<InputItem>,
    }

    /// UPnP ContentDirectory access browser (`Access::MediaServer`).
    #[derive(Debug, Clone)]
    pub struct MediaServer {
        root_url: String,
        object_id: Option<String>,
        original_url: String,
        node: InputItemNode,
    }

    impl MediaServer {
        pub fn new(access_url: impl Into<String>, parent_options: Vec<String>) -> Self {
            let raw_url = access_url.into();
            let (root_url, object_id) = match raw_url.find("ObjectID=") {
                Some(idx) if idx > 0 => {
                    let root = raw_url[..idx - 1].to_owned();
                    let decoded = uri_decode(&raw_url[idx + "ObjectID=".len()..]);
                    (root, Some(decoded))
                }
                Some(idx) => {
                    let decoded = uri_decode(&raw_url[idx + "ObjectID=".len()..]);
                    (String::new(), Some(decoded))
                }
                None => (raw_url, None),
            };

            let original_url = if let Some(rest) = root_url.strip_prefix("upnp") {
                format!("http{rest}")
            } else {
                root_url.clone()
            };

            Self {
                root_url,
                object_id,
                original_url,
                node: InputItemNode {
                    parent_options,
                    children: Vec::new(),
                },
            }
        }

        pub fn root_url(&self) -> &str {
            &self.root_url
        }

        pub fn object_id(&self) -> Option<&str> {
            self.object_id.as_deref()
        }

        pub fn original_url(&self) -> &str {
            &self.original_url
        }

        pub fn node(&self) -> &InputItemNode {
            &self.node
        }

        pub fn add_container(&mut self, container_elem: &XmlElement) -> bool {
            let Some(holder) = ItemDescriptionHolder::parse(container_elem) else {
                return false;
            };
            let mut item = holder.create_new_container_item(&self.root_url);
            holder.apply(&mut item);
            item.options.extend(self.node.parent_options.iter().cloned());
            self.node.children.push(item);
            true
        }

        pub fn add_item(&mut self, item_elem: &XmlElement) -> bool {
            let Some(mut holder) = ItemDescriptionHolder::parse(item_elem) else {
                return false;
            };
            let resource_list = item_elem.elements_by_tag_name("res");
            if resource_list.is_empty() {
                return false;
            }

            let mut item: Option<InputItem> = None;
            for resource in resource_list {
                let Some(rez_type) = resource.attribute("protocolInfo") else {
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
                        MediaType::Container => {}
                    }
                } else if rez_type.starts_with("http-get:*:text/") {
                    if let Some(sub_url) = resource.text.as_deref() {
                        holder.add_slave(sub_url, SlaveType::Spu);
                    }
                } else if rez_type.starts_with("http-get:*:audio/") {
                    if holder.media_type == MediaType::Audio {
                        if item.is_none() {
                            item = holder.create_new_item(resource);
                        }
                    } else if let Some(audio_url) = resource.text.as_deref() {
                        holder.add_slave(audio_url, SlaveType::Generic);
                    }
                }
            }

            let Some(mut item) = item else {
                return false;
            };
            holder.apply(&mut item);
            item.options.extend(self.node.parent_options.iter().cloned());
            self.node.children.push(item);
            true
        }

        /// Callback counterpart of `MediaServer::sendActionCb`.
        pub fn send_action_cb(
            event_type: UpnpEventType,
            event: &UpnpEvent,
            out_doc: &mut Option<XmlElement>,
        ) -> i32 {
            if event_type != UpnpEventType::ControlActionComplete {
                return 0;
            }
            if let UpnpEvent::ActionComplete {
                action_result: Some(doc),
            } = event
            {
                *out_doc = Some(doc.clone());
            }
            0
        }

        /// Builds a SOAP `Browse` action document (`MediaServer::_browseAction` request payload).
        pub fn build_browse_action(
            &self,
            object_id: Option<&str>,
            browse_flag: &str,
            filter: &str,
            starting_index: &str,
            requested_count: &str,
            sort_criteria: &str,
        ) -> XmlElement {
            XmlElement::new("u:Browse")
                .with_attr("xmlns:u", CONTENT_DIRECTORY_SERVICE_TYPE)
                .with_child(XmlElement::with_text(
                    "ObjectID",
                    object_id.unwrap_or("0"),
                ))
                .with_child(XmlElement::with_text("BrowseFlag", browse_flag))
                .with_child(XmlElement::with_text("Filter", filter))
                .with_child(XmlElement::with_text("StartingIndex", starting_index))
                .with_child(XmlElement::with_text("RequestedCount", requested_count))
                .with_child(XmlElement::with_text("SortCriteria", sort_criteria))
        }

        /// Paginates and parses `Browse` responses via a transport callback (`MediaServer::fetchContents`).
        pub fn fetch_contents_with<F>(&mut self, mut browse_fn: F) -> bool
        where
            F: FnMut(&XmlElement) -> Option<XmlElement>,
        {
            let mut starting_index: i64 = 0;
            let mut requested_count: i64 = 5000;

            loop {
                let action = self.build_browse_action(
                    self.object_id.as_deref(),
                    "BrowseDirectChildren",
                    "*",
                    &starting_index.to_string(),
                    &requested_count.to_string(),
                    "",
                );

                let Some(response) = browse_fn(&action) else {
                    return false;
                };

                let total_matches: i64 = response
                    .child_value("TotalMatches")
                    .and_then(|s| s.trim().parse().ok())
                    .unwrap_or(0);
                let number_returned: i64 = response
                    .child_value("NumberReturned")
                    .and_then(|s| s.trim().parse().ok())
                    .unwrap_or(0);

                starting_index = starting_index.saturating_add(number_returned);
                requested_count = total_matches.saturating_sub(starting_index);

                let didl = response
                    .elements_by_tag_name("DIDL-Lite")
                    .into_iter()
                    .next()
                    .cloned();
                let Some(didl_doc) = didl else {
                    return false;
                };

                for container in didl_doc.elements_by_tag_name("container") {
                    self.add_container(container);
                }
                for item in didl_doc.elements_by_tag_name("item") {
                    self.add_item(item);
                }

                if requested_count <= 0 || number_returned <= 0 {
                    break;
                }
            }
            true
        }

        /// Single-response convenience wrapper over `fetch_contents_with`.
        pub fn fetch_contents(&mut self, response: &XmlElement) -> bool {
            let mut delivered = false;
            self.fetch_contents_with(|_| {
                if delivered {
                    None
                } else {
                    delivered = true;
                    Some(response.clone())
                }
            })
        }
    }
}

/// Renderer Discovery (`namespace RD`) types and discovery list state machine.
pub mod rd {
    use super::*;

    /// Pure-Rust representation of `vlc_renderer_discovery_t`.
    #[derive(Debug, Clone, Default)]
    pub struct RendererDiscoveryContext {
        pub items: Vec<VlcRendererItem>,
        pub logs: Vec<String>,
    }

    impl RendererDiscoveryContext {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn add_item(&mut self, item: VlcRendererItem) {
            self.items.push(item);
        }

        pub fn remove_item(&mut self, uri: &str, name: &str) {
            self.items
                .retain(|item| !(item.uri == uri && item.name == name));
        }
    }

    /// Crafts a `dlna://host:port` MRL from a renderer description URL (`RD::getUrl`).
    pub fn get_url(location: &str) -> Option<String> {
        let (_, host, port, _) = parse_url_parts(location)?;
        let port_num = port.unwrap_or(0);
        Some(format!("dlna://{host}:{port_num}"))
    }

    /// Discovered UPnP MediaRenderer descriptor (`RD::MediaRendererDesc`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct MediaRendererDesc {
        pub udn: String,
        pub friendly_name: String,
        pub base_url: String,
        pub location: String,
        pub input_item: Option<VlcRendererItem>,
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

    /// UPnP MediaRenderer discovery list (`RD::MediaRendererList`).
    #[derive(Debug, Clone, Default)]
    pub struct MediaRendererList {
        rd: RendererDiscoveryContext,
        list: Vec<MediaRendererDesc>,
    }

    impl MediaRendererList {
        pub fn new(rd: RendererDiscoveryContext) -> Self {
            Self {
                rd,
                list: Vec::new(),
            }
        }

        pub fn rd(&self) -> &RendererDiscoveryContext {
            &self.rd
        }

        pub fn renderers(&self) -> &[MediaRendererDesc] {
            &self.list
        }

        pub fn add_renderer(&mut self, mut desc: MediaRendererDesc) -> bool {
            if self.get_renderer(&desc.udn).is_some() {
                return false;
            }
            let Some(uri) = get_url(&desc.location) else {
                return false;
            };
            let extra_sout = format!("base_url={},url={}", desc.base_url, desc.location);
            let item = VlcRendererItem {
                sout_name: "stream_out_dlna".to_owned(),
                name: desc.friendly_name.clone(),
                uri,
                extra_sout,
                icon_uri: String::new(),
                flags: 3,
            };
            desc.input_item = Some(item.clone());
            self.rd.add_item(item);
            self.list.push(desc);
            true
        }

        pub fn remove_renderer(&mut self, udn: &str) {
            let Some(pos) = self.list.iter().position(|r| r.udn == udn) else {
                return;
            };
            let removed = self.list.remove(pos);
            if let Some(item) = &removed.input_item {
                self.rd.remove_item(&item.uri, &item.name);
            }
        }

        pub fn get_renderer(&self, udn: &str) -> Option<&MediaRendererDesc> {
            self.list.iter().find(|r| r.udn == udn)
        }

        pub fn parse_new_renderer(&mut self, doc: &XmlElement, location: &str) {
            if location.is_empty() {
                return;
            }
            let base_url = parse_base_url(doc).unwrap_or(location).to_owned();

            for device_elem in doc.elements_by_tag_name("device") {
                let device_name = device_elem.child_value("friendlyName").unwrap_or("");
                let Some(udn) = device_elem.child_value("UDN") else {
                    self.rd.logs.push("No UDN".to_owned());
                    continue;
                };
                if self.get_renderer(udn).is_some() {
                    continue;
                }
                let renderer =
                    MediaRendererDesc::new(udn, device_name, &base_url, location);
                let _ = self.add_renderer(renderer);
            }
        }
    }

    impl UpnpListener for MediaRendererList {
        fn on_event(
            &mut self,
            event_type: UpnpEventType,
            event: &UpnpEvent,
            user_data: Option<&str>,
        ) -> i32 {
            if user_data != Some(MEDIA_RENDERER_DEVICE_TYPE) {
                return 0;
            }

            match event_type {
                UpnpEventType::DiscoverySearchResult => {
                    if let UpnpEvent::Discovery {
                        location,
                        document: Some(doc),
                        ..
                    } = event
                    {
                        self.parse_new_renderer(doc, location);
                    }
                }
                UpnpEventType::DiscoveryAdvertisementByebye => {
                    if let UpnpEvent::Discovery { device_id, .. } = event {
                        self.remove_renderer(device_id);
                    }
                }
                UpnpEventType::DiscoverySearchTimeout => {
                    self.rd.logs.push("search timeout".to_owned());
                }
                _ => {}
            }
            UPNP_E_SUCCESS
        }
    }
}

pub use access::{InputItemNode, MediaServer, UpnpI11eCb};
pub use rd::{MediaRendererDesc, MediaRendererList, RendererDiscoveryContext};
pub use sd::{MediaServerDesc, MediaServerList, ServicesDiscoveryContext};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_server_mrl_and_lifecycle() {
        let mut list = MediaServerList::new(ServicesDiscoveryContext::new());

        let http_srv = MediaServerDesc::new(
            "uuid:srv-1",
            "Living Room NAS",
            "http://192.168.1.50:8200/ctl/ContentDir",
            "http://192.168.1.50:8200/icon.png",
        );
        assert_eq!(
            http_srv.build_mrl().unwrap(),
            "upnp://192.168.1.50:8200/ctl/ContentDir?ObjectID=0"
        );

        let https_query_srv = MediaServerDesc::new(
            "uuid:srv-2",
            "Secure Media",
            "https://nas.local:8443/ctl?token=abc",
            "",
        );
        assert_eq!(
            https_query_srv.build_mrl().unwrap(),
            "upnps://nas.local:8443/ctl?token=abc&ObjectID=0"
        );

        assert!(list.add_server(http_srv));
        assert!(!list.add_server(MediaServerDesc::new("uuid:srv-1", "Dup", "http://x", "")));
        assert!(list.get_server("uuid:srv-1").is_some());
        assert_eq!(list.sd().items.len(), 1);

        list.remove_server("uuid:srv-1");
        assert!(list.get_server("uuid:srv-1").is_none());
        assert!(list.sd().items.is_empty());
    }

    #[test]
    fn media_server_list_xml_parse_and_byebye_event() {
        let doc = XmlElement::new("root")
            .with_child(XmlElement::with_text("URLBase", "http://10.0.0.5:9000/"))
            .with_child(
                XmlElement::new("device")
                    .with_child(XmlElement::with_text("deviceType", MEDIA_SERVER_DEVICE_TYPE))
                    .with_child(XmlElement::with_text("UDN", "uuid:nas-9000"))
                    .with_child(XmlElement::with_text("friendlyName", "Plex Box"))
                    .with_child(
                        XmlElement::new("iconList")
                            .with_child(
                                XmlElement::new("icon")
                                    .with_child(XmlElement::with_text("width", "48"))
                                    .with_child(XmlElement::with_text("height", "48"))
                                    .with_child(XmlElement::with_text("url", "/small.png")),
                            )
                            .with_child(
                                XmlElement::new("icon")
                                    .with_child(XmlElement::with_text("width", "120"))
                                    .with_child(XmlElement::with_text("height", "120"))
                                    .with_child(XmlElement::with_text("url", "/large.png")),
                            ),
                    )
                    .with_child(
                        XmlElement::new("serviceList").with_child(
                            XmlElement::new("service")
                                .with_child(XmlElement::with_text(
                                    "serviceType",
                                    CONTENT_DIRECTORY_SERVICE_TYPE,
                                ))
                                .with_child(XmlElement::with_text(
                                    "controlURL",
                                    "/ContentDirectory/Control",
                                )),
                        ),
                    ),
            );

        let mut list = MediaServerList::new(ServicesDiscoveryContext::new());
        let alive_evt = UpnpEvent::Discovery {
            device_id: "uuid:nas-9000".to_owned(),
            location: "http://10.0.0.5:9000/desc.xml".to_owned(),
            document: Some(doc),
        };
        assert_eq!(
            list.on_event(
                UpnpEventType::DiscoverySearchResult,
                &alive_evt,
                Some(MEDIA_SERVER_DEVICE_TYPE)
            ),
            UPNP_E_SUCCESS
        );

        let srv = list.get_server("uuid:nas-9000").expect("server added");
        assert_eq!(srv.friendly_name, "Plex Box");
        assert_eq!(srv.icon_url, "http://10.0.0.5:9000/large.png");
        assert_eq!(
            srv.location,
            "http://10.0.0.5:9000/ContentDirectory/Control"
        );

        let bye_evt = UpnpEvent::Discovery {
            device_id: "uuid:nas-9000".to_owned(),
            location: String::new(),
            document: None,
        };
        list.on_event(
            UpnpEventType::DiscoveryAdvertisementByebye,
            &bye_evt,
            Some(MEDIA_SERVER_DEVICE_TYPE),
        );
        assert!(list.servers().is_empty());
    }

    #[test]
    fn access_media_server_browse_and_i11e_cb() {
        let mut server = MediaServer::new(
            "upnp://10.0.0.5:9000/ctl?ObjectID=Movies%20HD",
            vec!["network-caching=1000".to_owned()],
        );
        assert_eq!(server.root_url(), "upnp://10.0.0.5:9000/ctl");
        assert_eq!(server.object_id(), Some("Movies HD"));
        assert_eq!(server.original_url(), "http://10.0.0.5:9000/ctl");

        let response = XmlElement::new("u:BrowseResponse")
            .with_child(XmlElement::with_text("TotalMatches", "2"))
            .with_child(XmlElement::with_text("NumberReturned", "2"))
            .with_child(
                XmlElement::new("DIDL-Lite")
                    .with_child(
                        XmlElement::new("container")
                            .with_attr("id", "dir/42")
                            .with_child(XmlElement::with_text("dc:title", "Sci-Fi"))
                            .with_child(XmlElement::with_text(
                                "upnp:class",
                                "object.container.storageFolder",
                            )),
                    )
                    .with_child(
                        XmlElement::new("item")
                            .with_attr("id", "vid/7")
                            .with_child(XmlElement::with_text("dc:title", "Demo Film"))
                            .with_child(XmlElement::with_text(
                                "upnp:class",
                                "object.item.videoItem",
                            ))
                            .with_child(
                                XmlElement::with_text("res", "http://10.0.0.5/demo.mkv")
                                    .with_attr("protocolInfo", "http-get:*:video/x-matroska:*")
                                    .with_attr("duration", "01:02:03")
                                    .with_attr("pv:subtitleFileUri", "http://10.0.0.5/demo.srt"),
                            ),
                    ),
            );

        assert!(server.fetch_contents(&response));
        assert_eq!(server.node().children.len(), 2);
        assert_eq!(
            server.node().children[0].uri,
            "upnp://10.0.0.5:9000/ctl?ObjectID=dir%2F42"
        );
        assert_eq!(server.node().children[1].duration, vlc_tick_from_sec(3723));
        assert_eq!(server.node().children[1].slaves.len(), 1);

        let mut captured: Option<XmlElement> = None;
        let cb = UpnpI11eCb::new(|ev_ty, ev| {
            let mut tmp = None;
            MediaServer::send_action_cb(ev_ty, ev, &mut tmp);
            assert!(tmp.is_some());
        });
        assert_eq!(cb.ref_count(), 2);
        let action_evt = UpnpEvent::ActionComplete {
            action_result: Some(XmlElement::new("Result")),
        };
        MediaServer::send_action_cb(UpnpEventType::ControlActionComplete, &action_evt, &mut captured);
        assert!(captured.is_some());
        assert_eq!(cb.run(UpnpEventType::ControlActionComplete, &action_evt), 0);
        assert!(cb.wait_and_release_timeout(Duration::from_millis(5)));
        assert_eq!(cb.ref_count(), 0);
    }

    #[test]
    fn renderer_list_parse_and_remove() {
        let mut rd_list = MediaRendererList::new(RendererDiscoveryContext::new());
        let doc = XmlElement::new("root").with_child(
            XmlElement::new("device")
                .with_child(XmlElement::with_text("friendlyName", "Living Room TV"))
                .with_child(XmlElement::with_text("UDN", "uuid:tv-1")),
        );

        let evt = UpnpEvent::Discovery {
            device_id: "uuid:tv-1".to_owned(),
            location: "http://192.168.1.99:49152/description.xml".to_owned(),
            document: Some(doc),
        };
        assert_eq!(
            rd_list.on_event(
                UpnpEventType::DiscoverySearchResult,
                &evt,
                Some(MEDIA_RENDERER_DEVICE_TYPE)
            ),
            UPNP_E_SUCCESS
        );

        let renderer = rd_list.get_renderer("uuid:tv-1").expect("renderer added");
        assert_eq!(renderer.friendly_name, "Living Room TV");
        assert_eq!(
            renderer.input_item.as_ref().unwrap().uri,
            "dlna://192.168.1.99:49152"
        );
        assert_eq!(rd_list.rd().items.len(), 1);

        rd_list.remove_renderer("uuid:tv-1");
        assert!(rd_list.renderers().is_empty());
        assert!(rd_list.rd().items.is_empty());
    }
}
