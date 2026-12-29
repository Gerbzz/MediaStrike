//! Pure-Rust port of `videolan/vlc` `include/vlc_renderer_discovery.h`.
//!
//! Upstream file: `include/vlc_renderer_discovery.h`
//! Copyright (C) 2016 VLC authors and VideoLAN
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).
//!
//! Declares VLC renderer item structures, capability flags, renderer discovery
//! owner callbacks, discovery module lifecycle, and renderer probe helpers.

#![allow(non_camel_case_types)]

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::prelude::*;

/// Renderer item capability flag: renderer supports audio playback (`VLC_RENDERER_CAN_AUDIO`).
pub const VLC_RENDERER_CAN_AUDIO: u32 = 0x0001;

/// Renderer item capability flag: renderer supports video playback (`VLC_RENDERER_CAN_VIDEO`).
pub const VLC_RENDERER_CAN_VIDEO: u32 = 0x0002;

/// Capability name used by `VLC_RD_PROBE_SUBMODULE`.
pub const VLC_RD_PROBE_CAPABILITY: &str = "renderer probe";

/// Default capability priority score used by `VLC_RD_PROBE_SUBMODULE`.
pub const VLC_RD_PROBE_SCORE: i32 = 100;

/// Parsed components of a validated renderer URI (`protocol://host[:port][/path]`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ParsedRendererUri {
    pub protocol: String,
    pub host: String,
    pub port: Option<u16>,
    pub path: String,
}

/// Validates and parses a renderer URI containing a valid protocol and host.
pub fn parse_renderer_uri(uri: &str) -> VlcResult<ParsedRendererUri> {
    let trimmed = uri.trim();
    let (protocol, rest) = trimmed
        .split_once("://")
        .ok_or_else(|| VlcError::InvalidArg("renderer URI missing '://' protocol separator".into()))?;

    if !is_valid_uri_scheme(protocol) {
        return Err(VlcError::InvalidArg(format!(
            "invalid renderer URI protocol: {protocol:?}"
        )));
    }

    let (authority, path) = match rest.find(['/', '?', '#']) {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };

    // Strip optional userinfo (`user@host`).
    let host_port = match authority.rsplit_once('@') {
        Some((_, hp)) => hp,
        None => authority,
    };

    if host_port.is_empty() {
        return Err(VlcError::InvalidArg("renderer URI missing host".into()));
    }

    let (host, port) = if let Some(after_open) = host_port.strip_prefix('[') {
        let close_idx = after_open
            .find(']')
            .ok_or_else(|| VlcError::InvalidArg("unclosed IPv6 host in renderer URI".into()))?;
        let ipv6_host = &after_open[..close_idx];
        if ipv6_host.is_empty() {
            return Err(VlcError::InvalidArg("empty IPv6 host in renderer URI".into()));
        }
        let remainder = &after_open[close_idx + 1..];
        let parsed_port = if remainder.is_empty() {
            None
        } else if let Some(port_str) = remainder.strip_prefix(':') {
            Some(parse_port(port_str)?)
        } else {
            return Err(VlcError::InvalidArg(format!(
                "unexpected trailing authority characters: {remainder:?}"
            )));
        };
        (format!("[{ipv6_host}]"), parsed_port)
    } else if let Some((h, port_str)) = host_port.rsplit_once(':') {
        if h.is_empty() {
            return Err(VlcError::InvalidArg("renderer URI missing host before port".into()));
        }
        (h.to_string(), Some(parse_port(port_str)?))
    } else {
        (host_port.to_string(), None)
    };

    if host.chars().any(char::is_whitespace) {
        return Err(VlcError::InvalidArg(
            "renderer URI host must not contain whitespace".into(),
        ));
    }

    Ok(ParsedRendererUri {
        protocol: protocol.to_ascii_lowercase(),
        host,
        port,
        path: path.to_string(),
    })
}

fn is_valid_uri_scheme(scheme: &str) -> bool {
    let mut chars = scheme.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn parse_port(port_str: &str) -> VlcResult<u16> {
    if port_str.is_empty() {
        return Err(VlcError::InvalidArg("empty port in renderer URI".into()));
    }
    let port: u16 = port_str
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid port in renderer URI: {port_str:?}")))?;
    if port == 0 {
        return Err(VlcError::InvalidArg("renderer URI port cannot be 0".into()));
    }
    Ok(port)
}

/// Builds a VLC stream-output (`sout`) chain string matching `vlc_renderer_item_new`.
fn build_renderer_sout(parsed: &ParsedRendererUri, extra_sout: Option<&str>) -> String {
    let mut options = Vec::new();
    options.push(format!("ip={}", parsed.host));
    if let Some(port) = parsed.port {
        options.push(format!("port={port}"));
    }
    if let Some(extra) = extra_sout {
        let trimmed = extra.trim();
        if !trimmed.is_empty() {
            options.push(trimmed.to_string());
        }
    }
    format!("{} {{{}}}", parsed.protocol, options.join(","))
}

/// A discovered renderer target (`vlc_renderer_item_t`).
///
/// Managed via `Arc<VlcRendererItem>` to mirror `vlc_renderer_item_hold` and
/// `vlc_renderer_item_release`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcRendererItem {
    item_type: String,
    name: String,
    uri: String,
    sout: String,
    demux_filter: Option<String>,
    icon_uri: Option<String>,
    flags: u32,
}

/// C-style alias for [`VlcRendererItem`].
pub type vlc_renderer_item_t = VlcRendererItem;

impl VlcRendererItem {
    /// Creates a new renderer item (`vlc_renderer_item_new`).
    ///
    /// `item_type` and `name` must be non-empty, and `uri` must contain a valid
    /// protocol and host.
    pub fn new(
        item_type: &str,
        name: &str,
        uri: &str,
        extra_sout: Option<&str>,
        demux_filter: Option<&str>,
        icon_uri: Option<&str>,
        flags: u32,
    ) -> VlcResult<Arc<Self>> {
        if item_type.trim().is_empty() {
            return Err(VlcError::InvalidArg("renderer item type must not be empty".into()));
        }
        if name.trim().is_empty() {
            return Err(VlcError::InvalidArg("renderer item name must not be empty".into()));
        }

        let parsed_uri = parse_renderer_uri(uri)?;
        let sout = build_renderer_sout(&parsed_uri, extra_sout);

        let clean_opt = |opt: Option<&str>| -> Option<String> {
            opt.map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
        };

        Ok(Arc::new(Self {
            item_type: item_type.to_string(),
            name: name.to_string(),
            uri: uri.trim().to_string(),
            sout,
            demux_filter: clean_opt(demux_filter),
            icon_uri: clean_opt(icon_uri),
            flags,
        }))
    }

    /// Returns the human-readable name (`vlc_renderer_item_name`).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the non-translated renderer type (`vlc_renderer_item_type`),
    /// such as `"chromecast"`, `"upnp"`, or `"airplay"`.
    pub fn item_type(&self) -> &str {
        &self.item_type
    }

    /// Returns the renderer URI.
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// Returns the demux filter associated with this item (`vlc_renderer_item_demux_filter`).
    pub fn demux_filter(&self) -> Option<&str> {
        self.demux_filter.as_deref()
    }

    /// Returns the sout command for this renderer item (`vlc_renderer_item_sout`).
    pub fn sout(&self) -> &str {
        &self.sout
    }

    /// Returns the icon URI for this renderer item (`vlc_renderer_item_icon_uri`).
    pub fn icon_uri(&self) -> Option<&str> {
        self.icon_uri.as_deref()
    }

    /// Returns the capability bitflags (`vlc_renderer_item_flags`).
    pub fn flags(&self) -> u32 {
        self.flags
    }

    /// Returns `true` if `VLC_RENDERER_CAN_AUDIO` is set.
    pub fn can_audio(&self) -> bool {
        (self.flags & VLC_RENDERER_CAN_AUDIO) != 0
    }

    /// Returns `true` if `VLC_RENDERER_CAN_VIDEO` is set.
    pub fn can_video(&self) -> bool {
        (self.flags & VLC_RENDERER_CAN_VIDEO) != 0
    }
}

/// C-style wrapper for [`VlcRendererItem::new`].
pub fn vlc_renderer_item_new(
    psz_type: &str,
    psz_name: &str,
    psz_uri: &str,
    psz_extra_sout: Option<&str>,
    psz_demux_filter: Option<&str>,
    psz_icon_uri: Option<&str>,
    i_flags: u32,
) -> VlcResult<Arc<VlcRendererItem>> {
    VlcRendererItem::new(
        psz_type,
        psz_name,
        psz_uri,
        psz_extra_sout,
        psz_demux_filter,
        psz_icon_uri,
        i_flags,
    )
}

/// Increments the reference count and returns a new handle (`vlc_renderer_item_hold`).
pub fn vlc_renderer_item_hold(item: &Arc<VlcRendererItem>) -> Arc<VlcRendererItem> {
    Arc::clone(item)
}

/// Releases a renderer item reference (`vlc_renderer_item_release`).
pub fn vlc_renderer_item_release(item: Arc<VlcRendererItem>) {
    drop(item);
}

/// Returns the human-readable name of a renderer item (`vlc_renderer_item_name`).
pub fn vlc_renderer_item_name(item: &VlcRendererItem) -> &str {
    item.name()
}

/// Returns the type of a renderer item (`vlc_renderer_item_type`).
pub fn vlc_renderer_item_type(item: &VlcRendererItem) -> &str {
    item.item_type()
}

/// Returns the demux filter of a renderer item (`vlc_renderer_item_demux_filter`).
pub fn vlc_renderer_item_demux_filter(item: &VlcRendererItem) -> Option<&str> {
    item.demux_filter()
}

/// Returns the sout command of a renderer item (`vlc_renderer_item_sout`).
pub fn vlc_renderer_item_sout(item: &VlcRendererItem) -> &str {
    item.sout()
}

/// Returns the icon URI of a renderer item (`vlc_renderer_item_icon_uri`).
pub fn vlc_renderer_item_icon_uri(item: &VlcRendererItem) -> Option<&str> {
    item.icon_uri()
}

/// Returns the flags of a renderer item (`vlc_renderer_item_flags`).
pub fn vlc_renderer_item_flags(item: &VlcRendererItem) -> u32 {
    item.flags()
}

/// Metadata snapshot describing a `vlc_renderer_discovery_t` instance passed to owner callbacks.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcRendererDiscoveryInfo {
    pub name: String,
    pub module_name: String,
    pub config: BTreeMap<String, String>,
}

/// Owner callback interface (`struct vlc_renderer_discovery_owner`).
pub trait VlcRendererDiscoveryOwner: Send {
    /// Invoked when a discovery module adds a renderer item.
    fn item_added(&mut self, rd: &VlcRendererDiscoveryInfo, item: Arc<VlcRendererItem>);

    /// Invoked when a discovery module removes a renderer item.
    fn item_removed(&mut self, rd: &VlcRendererDiscoveryInfo, item: Arc<VlcRendererItem>);
}

/// Closure-backed [`VlcRendererDiscoveryOwner`] for ergonomic callback wiring.
pub struct CallbackRendererDiscoveryOwner<FAdded, FRemoved>
where
    FAdded: FnMut(&VlcRendererDiscoveryInfo, Arc<VlcRendererItem>) + Send,
    FRemoved: FnMut(&VlcRendererDiscoveryInfo, Arc<VlcRendererItem>) + Send,
{
    on_added: FAdded,
    on_removed: FRemoved,
}

impl<FAdded, FRemoved> CallbackRendererDiscoveryOwner<FAdded, FRemoved>
where
    FAdded: FnMut(&VlcRendererDiscoveryInfo, Arc<VlcRendererItem>) + Send,
    FRemoved: FnMut(&VlcRendererDiscoveryInfo, Arc<VlcRendererItem>) + Send,
{
    pub fn new(on_added: FAdded, on_removed: FRemoved) -> Self {
        Self {
            on_added,
            on_removed,
        }
    }
}

impl<FAdded, FRemoved> VlcRendererDiscoveryOwner for CallbackRendererDiscoveryOwner<FAdded, FRemoved>
where
    FAdded: FnMut(&VlcRendererDiscoveryInfo, Arc<VlcRendererItem>) + Send,
    FRemoved: FnMut(&VlcRendererDiscoveryInfo, Arc<VlcRendererItem>) + Send,
{
    fn item_added(&mut self, rd: &VlcRendererDiscoveryInfo, item: Arc<VlcRendererItem>) {
        (self.on_added)(rd, item);
    }

    fn item_removed(&mut self, rd: &VlcRendererDiscoveryInfo, item: Arc<VlcRendererItem>) {
        (self.on_removed)(rd, item);
    }
}

/// Recorded discovery event for tracking or inspecting renderer item lifecycle.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RendererDiscoveryEvent {
    ItemAdded {
        discovery_name: String,
        item: Arc<VlcRendererItem>,
    },
    ItemRemoved {
        discovery_name: String,
        item: Arc<VlcRendererItem>,
    },
}

/// A simple stateful [`VlcRendererDiscoveryOwner`] that maintains active items and an event log.
#[derive(Debug, Default)]
pub struct CollectingRendererOwner {
    pub active_items: Vec<Arc<VlcRendererItem>>,
    pub events: Vec<RendererDiscoveryEvent>,
}

impl CollectingRendererOwner {
    pub fn new() -> Self {
        Self::default()
    }
}

impl VlcRendererDiscoveryOwner for CollectingRendererOwner {
    fn item_added(&mut self, rd: &VlcRendererDiscoveryInfo, item: Arc<VlcRendererItem>) {
        if !self.active_items.iter().any(|existing| existing == &item) {
            self.active_items.push(Arc::clone(&item));
        }
        self.events.push(RendererDiscoveryEvent::ItemAdded {
            discovery_name: rd.name.clone(),
            item,
        });
    }

    fn item_removed(&mut self, rd: &VlcRendererDiscoveryInfo, item: Arc<VlcRendererItem>) {
        self.active_items.retain(|existing| existing != &item);
        self.events.push(RendererDiscoveryEvent::ItemRemoved {
            discovery_name: rd.name.clone(),
            item,
        });
    }
}

/// Registered renderer discovery probe entry (`vlc_rd_probe_add`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcRendererProbeEntry {
    pub name: String,
    pub longname: String,
}

/// Renderer discovery probe collector (`vlc_probe_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct VlcProbe {
    pub entries: Vec<VlcRendererProbeEntry>,
}

/// C-style alias for [`VlcProbe`].
pub type vlc_probe_t = VlcProbe;

impl VlcProbe {
    pub fn new() -> Self {
        Self::default()
    }
}

/// Adds a renderer discovery module descriptor to `probe` (`vlc_rd_probe_add`).
pub fn vlc_rd_probe_add(probe: &mut VlcProbe, name: &str, longname: &str) -> VlcResult<()> {
    if name.trim().is_empty() {
        return Err(VlcError::InvalidArg(
            "renderer discovery probe name must not be empty".into(),
        ));
    }
    if longname.trim().is_empty() {
        return Err(VlcError::InvalidArg(
            "renderer discovery probe longname must not be empty".into(),
        ));
    }
    if !probe.entries.iter().any(|entry| entry.name == name) {
        probe.entries.push(VlcRendererProbeEntry {
            name: name.to_string(),
            longname: longname.to_string(),
        });
    }
    Ok(())
}

/// Returns `(names, longnames)` of discovered renderer modules (`vlc_rd_get_names`).
pub fn vlc_rd_get_names(probe: &VlcProbe) -> VlcResult<(Vec<String>, Vec<String>)> {
    if probe.entries.is_empty() {
        return Err(VlcError::Generic(
            "no renderer discovery modules probed".into(),
        ));
    }
    let mut names = Vec::with_capacity(probe.entries.len());
    let mut longnames = Vec::with_capacity(probe.entries.len());
    for entry in &probe.entries {
        names.push(entry.name.clone());
        longnames.push(entry.longname.clone());
    }
    Ok((names, longnames))
}

/// Parses a VLC module specification string such as `"microdns{port=5353,ttl=120}"`
/// into `(module_name, config_chain)`.
pub fn parse_module_config_chain(spec: &str) -> VlcResult<(String, BTreeMap<String, String>)> {
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Err(VlcError::InvalidArg(
            "renderer discovery module name must not be empty".into(),
        ));
    }

    if let Some((name_part, rest)) = trimmed.split_once('{') {
        let name = name_part.trim();
        if name.is_empty() {
            return Err(VlcError::InvalidArg(
                "renderer discovery module name before '{' must not be empty".into(),
            ));
        }
        let inner = rest.strip_suffix('}').ok_or_else(|| {
            VlcError::InvalidArg("unterminated '{' in renderer discovery config chain".into())
        })?;
        let mut config = BTreeMap::new();
        for pair in inner.split(',') {
            let pair = pair.trim();
            if pair.is_empty() {
                continue;
            }
            match pair.split_once('=') {
                Some((k, v)) => {
                    let key = k.trim();
                    if key.is_empty() {
                        return Err(VlcError::InvalidArg(
                            "empty config key in renderer discovery config chain".into(),
                        ));
                    }
                    config.insert(key.to_string(), v.trim().to_string());
                }
                None => {
                    config.insert(pair.to_string(), "true".to_string());
                }
            }
        }
        Ok((name.to_string(), config))
    } else {
        Ok((trimmed.to_string(), BTreeMap::new()))
    }
}

/// Active renderer discovery instance (`struct vlc_renderer_discovery_t`).
pub struct VlcRendererDiscovery {
    info: VlcRendererDiscoveryInfo,
    owner: Box<dyn VlcRendererDiscoveryOwner>,
    items: Vec<Arc<VlcRendererItem>>,
    meta: VlcMeta,
}

/// C-style alias for [`VlcRendererDiscovery`].
pub type vlc_renderer_discovery_t = VlcRendererDiscovery;

impl VlcRendererDiscovery {
    /// Creates a new renderer discovery module instance (`vlc_rd_new`).
    ///
    /// Optionally validates `name` against `probe` when `Some(probe)` is provided.
    pub fn new(
        probe: Option<&VlcProbe>,
        name: &str,
        owner: Box<dyn VlcRendererDiscoveryOwner>,
    ) -> VlcResult<Self> {
        let (module_name, config) = parse_module_config_chain(name)?;

        if let Some(p) = probe {
            if !p.entries.iter().any(|e| e.name == module_name) {
                return Err(VlcError::NotFound(format!(
                    "renderer discovery module {module_name:?} not found"
                )));
            }
        }

        let mut meta = VlcMeta::new();
        meta.set("module", module_name.clone());
        meta.set("name", name.trim().to_string());

        Ok(Self {
            info: VlcRendererDiscoveryInfo {
                name: name.trim().to_string(),
                module_name,
                config,
            },
            owner,
            items: Vec::new(),
            meta,
        })
    }

    /// Returns metadata describing this discovery instance.
    pub fn info(&self) -> &VlcRendererDiscoveryInfo {
        &self.info
    }

    /// Returns the discovery specification name (`psz_name`).
    pub fn name(&self) -> &str {
        &self.info.name
    }

    /// Returns the resolved module name (`p_module`).
    pub fn module_name(&self) -> &str {
        &self.info.module_name
    }

    /// Returns parsed configuration parameters (`p_cfg`).
    pub fn config(&self) -> &BTreeMap<String, String> {
        &self.info.config
    }

    /// Returns the currently discovered items held by this instance.
    pub fn items(&self) -> &[Arc<VlcRendererItem>] {
        &self.items
    }

    /// Returns the associated metadata map.
    pub fn meta(&self) -> &VlcMeta {
        &self.meta
    }

    /// Returns a reference to the owner implementation.
    pub fn owner(&self) -> &dyn VlcRendererDiscoveryOwner {
        self.owner.as_ref()
    }

    /// Returns a mutable reference to the owner implementation.
    pub fn owner_mut(&mut self) -> &mut dyn VlcRendererDiscoveryOwner {
        self.owner.as_mut()
    }

    /// Adds a newly discovered renderer item and notifies the owner (`vlc_rd_add_item`).
    pub fn add_item(&mut self, item: Arc<VlcRendererItem>) {
        if !self.items.iter().any(|existing| existing == &item) {
            self.items.push(Arc::clone(&item));
        }
        self.owner.item_added(&self.info, item);
    }

    /// Removes a renderer item and notifies the owner (`vlc_rd_remove_item`).
    pub fn remove_item(&mut self, item: Arc<VlcRendererItem>) {
        self.items.retain(|existing| existing != &item);
        self.owner.item_removed(&self.info, item);
    }
}

/// C-style wrapper for [`VlcRendererDiscovery::new`].
pub fn vlc_rd_new(
    probe: Option<&VlcProbe>,
    psz_name: &str,
    owner: Box<dyn VlcRendererDiscoveryOwner>,
) -> VlcResult<VlcRendererDiscovery> {
    VlcRendererDiscovery::new(probe, psz_name, owner)
}

/// Releases a renderer discovery instance (`vlc_rd_release`).
pub fn vlc_rd_release(rd: VlcRendererDiscovery) {
    drop(rd);
}

/// Inline helper wrapper for [`VlcRendererDiscovery::add_item`] (`vlc_rd_add_item`).
pub fn vlc_rd_add_item(rd: &mut VlcRendererDiscovery, item: Arc<VlcRendererItem>) {
    rd.add_item(item);
}

/// Inline helper wrapper for [`VlcRendererDiscovery::remove_item`] (`vlc_rd_remove_item`).
pub fn vlc_rd_remove_item(rd: &mut VlcRendererDiscovery, item: Arc<VlcRendererItem>) {
    rd.remove_item(item);
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn renderer_item_creation_and_refcount() {
        let item = vlc_renderer_item_new(
            "chromecast",
            "Living Room TV",
            "chromecast://192.168.1.42:8009",
            Some("video=1"),
            Some("cc_demux"),
            Some("http://192.168.1.42:8008/icon.png"),
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO,
        )
        .expect("valid renderer item");

        assert_eq!(vlc_renderer_item_type(&item), "chromecast");
        assert_eq!(vlc_renderer_item_name(&item), "Living Room TV");
        assert_eq!(vlc_renderer_item_demux_filter(&item), Some("cc_demux"));
        assert_eq!(
            vlc_renderer_item_icon_uri(&item),
            Some("http://192.168.1.42:8008/icon.png")
        );
        assert_eq!(
            vlc_renderer_item_flags(&item),
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO
        );
        assert!(item.can_audio());
        assert!(item.can_video());
        assert_eq!(
            vlc_renderer_item_sout(&item),
            "chromecast {ip=192.168.1.42,port=8009,video=1}"
        );

        assert_eq!(Arc::strong_count(&item), 1);
        let held = vlc_renderer_item_hold(&item);
        assert_eq!(Arc::strong_count(&item), 2);
        vlc_renderer_item_release(held);
        assert_eq!(Arc::strong_count(&item), 1);
    }

    #[test]
    fn renderer_item_uri_validation_rejects_invalid_inputs() {
        assert!(vlc_renderer_item_new("", "Name", "http://host", None, None, None, 0).is_err());
        assert!(
            vlc_renderer_item_new("chromecast", "", "http://host", None, None, None, 0).is_err()
        );
        assert!(
            vlc_renderer_item_new("chromecast", "Name", "not-a-uri", None, None, None, 0).is_err()
        );
        assert!(
            vlc_renderer_item_new("chromecast", "Name", "http://", None, None, None, 0).is_err()
        );
        assert!(
            vlc_renderer_item_new("chromecast", "Name", "http://[::1]:0", None, None, None, 0)
                .is_err()
        );

        let ipv6 = vlc_renderer_item_new(
            "chromecast",
            "Studio Speaker",
            "chromecast://[fe80::1]:8009",
            None,
            None,
            None,
            VLC_RENDERER_CAN_AUDIO,
        )
        .expect("IPv6 URI should succeed");
        assert_eq!(ipv6.sout(), "chromecast {ip=[fe80::1],port=8009}");
        assert!(ipv6.can_audio());
        assert!(!ipv6.can_video());
    }

    #[test]
    fn probe_registry_and_get_names() {
        let mut probe = VlcProbe::new();
        assert!(vlc_rd_get_names(&probe).is_err());

        vlc_rd_probe_add(&mut probe, "microdns_renderer", "mDNS renderer Discovery")
            .expect("add microdns");
        vlc_rd_probe_add(&mut probe, "sap_renderer", "SAP renderer Discovery")
            .expect("add sap");
        // Duplicate probe name is ignored cleanly.
        vlc_rd_probe_add(&mut probe, "microdns_renderer", "Duplicate")
            .expect("deduplicate probe");

        let (names, longnames) = vlc_rd_get_names(&probe).expect("get names");
        assert_eq!(names, vec!["microdns_renderer", "sap_renderer"]);
        assert_eq!(
            longnames,
            vec!["mDNS renderer Discovery", "SAP renderer Discovery"]
        );
        assert_eq!(VLC_RD_PROBE_CAPABILITY, "renderer probe");
        assert_eq!(VLC_RD_PROBE_SCORE, 100);
    }

    #[test]
    fn discovery_lifecycle_add_and_remove_callbacks() {
        let mut probe = VlcProbe::new();
        vlc_rd_probe_add(&mut probe, "microdns", "mDNS Discovery").unwrap();

        assert!(vlc_rd_new(Some(&probe), "unknown_mod", Box::new(CollectingRendererOwner::new())).is_err());

        let mut rd = vlc_rd_new(
            Some(&probe),
            "microdns{timeout=5,ipv6}",
            Box::new(CollectingRendererOwner::new()),
        )
        .expect("create discovery");

        assert_eq!(rd.module_name(), "microdns");
        assert_eq!(rd.config().get("timeout").map(String::as_str), Some("5"));
        assert_eq!(rd.config().get("ipv6").map(String::as_str), Some("true"));

        let item = vlc_renderer_item_new(
            "chromecast",
            "Kitchen Display",
            "chromecast://10.0.0.15:8009",
            None,
            None,
            None,
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO,
        )
        .unwrap();

        vlc_rd_add_item(&mut rd, Arc::clone(&item));
        assert_eq!(rd.items().len(), 1);

        vlc_rd_remove_item(&mut rd, Arc::clone(&item));
        assert!(rd.items().is_empty());

        let saw_added = Arc::new(AtomicUsize::new(0));
        let saw_removed = Arc::new(AtomicUsize::new(0));
        let added_flag = Arc::clone(&saw_added);
        let removed_flag = Arc::clone(&saw_removed);
        let owner = CallbackRendererDiscoveryOwner::new(
            move |info, added| {
                assert_eq!(info.module_name, "microdns");
                assert_eq!(added.name(), "Kitchen Display");
                added_flag.fetch_add(1, Ordering::SeqCst);
            },
            move |info, removed| {
                assert_eq!(info.module_name, "microdns");
                assert_eq!(removed.name(), "Kitchen Display");
                removed_flag.fetch_add(1, Ordering::SeqCst);
            },
        );
        let mut cb_rd = vlc_rd_new(Some(&probe), "microdns", Box::new(owner)).unwrap();
        vlc_rd_add_item(&mut cb_rd, Arc::clone(&item));
        vlc_rd_remove_item(&mut cb_rd, item);
        vlc_rd_release(cb_rd);
        vlc_rd_release(rd);
        assert_eq!(saw_added.load(Ordering::SeqCst), 1);
        assert_eq!(saw_removed.load(Ordering::SeqCst), 1);
    }
}
