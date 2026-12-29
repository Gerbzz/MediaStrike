//! Pure-Rust port of `videolan/vlc` `src/misc/renderer_discovery.c`
//! (with public interface contracts from `include/vlc_renderer_discovery.h`).
//!
//! Upstream provenance:
//! - File: `src/misc/renderer_discovery.c`
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::any::Any;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Renderer item capability flag: renderer accepts audio streams (`VLC_RENDERER_CAN_AUDIO`).
pub const VLC_RENDERER_CAN_AUDIO: i32 = 0x0001;

/// Renderer item capability flag: renderer accepts video streams (`VLC_RENDERER_CAN_VIDEO`).
pub const VLC_RENDERER_CAN_VIDEO: i32 = 0x0002;

/// Probe callback return value indicating probing should continue (`VLC_PROBE_CONTINUE`).
pub const VLC_PROBE_CONTINUE: i32 = -1;

/// Probe callback return value indicating probing should stop (`VLC_PROBE_STOP`).
pub const VLC_PROBE_STOP: i32 = 0;

/// Parsed URI components needed by `vlc_renderer_item_new` (mirrors `vlc_url_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedRendererUrl<'a> {
    protocol: &'a str,
    host: &'a str,
    port: u32,
}

/// Parses a renderer URI into `(protocol, host, port)` following `vlc_UrlParse` rules
/// required by `vlc_renderer_item_new`: both `protocol` and `host` must be present and
/// non-empty, bracketed IPv6 host literals have brackets stripped, and an omitted port
/// defaults to `0`.
fn parse_renderer_uri(uri: &str) -> VlcResult<ParsedRendererUrl<'_>> {
    let Some((protocol, rest)) = uri.split_once("://") else {
        return Err(VlcError::InvalidArg(format!(
            "renderer URI missing '://' scheme separator: {uri}"
        )));
    };

    if protocol.is_empty()
        || !protocol
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic())
        || !protocol
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
    {
        return Err(VlcError::InvalidArg(format!(
            "invalid renderer URI protocol: {protocol}"
        )));
    }

    let authority_end = rest
        .find(['/', '?', '#'])
        .unwrap_or(rest.len());
    let authority = &rest[..authority_end];

    let host_port = match authority.rfind('@') {
        Some(idx) => &authority[idx + 1..],
        None => authority,
    };

    let (host, port) = if let Some(after_open) = host_port.strip_prefix('[') {
        let Some(close_idx) = after_open.find(']') else {
            return Err(VlcError::InvalidArg(format!(
                "unclosed IPv6 host literal in renderer URI: {uri}"
            )));
        };
        let host = &after_open[..close_idx];
        let trailing = &after_open[close_idx + 1..];
        let port = if trailing.is_empty() {
            0
        } else if let Some(port_str) = trailing.strip_prefix(':') {
            parse_port(port_str, uri)?
        } else {
            return Err(VlcError::InvalidArg(format!(
                "unexpected trailing authority characters in renderer URI: {uri}"
            )));
        };
        (host, port)
    } else if let Some((host, port_str)) = host_port.split_once(':') {
        let port = parse_port(port_str, uri)?;
        (host, port)
    } else {
        (host_port, 0)
    };

    if host.is_empty() {
        return Err(VlcError::InvalidArg(format!(
            "renderer URI missing host: {uri}"
        )));
    }

    Ok(ParsedRendererUrl {
        protocol,
        host,
        port,
    })
}

fn parse_port(port_str: &str, uri: &str) -> VlcResult<u32> {
    if port_str.is_empty() {
        return Ok(0);
    }
    port_str.parse::<u32>().map_err(|_| {
        VlcError::InvalidArg(format!("invalid port '{port_str}' in renderer URI: {uri}"))
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct VlcRendererItemInner {
    name: String,
    item_type: String,
    sout: String,
    icon_uri: Option<String>,
    demux_filter: Option<String>,
    flags: i32,
}

/// Reference-counted renderer item (`vlc_renderer_item_t`).
///
/// Cloning or calling [`VlcRendererItem::hold`] / [`vlc_renderer_item_hold`] increments
/// the underlying atomic reference count (`Arc`), and dropping or calling
/// [`VlcRendererItem::release`] / [`vlc_renderer_item_release`] decrements it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcRendererItem {
    inner: Arc<VlcRendererItemInner>,
}

impl VlcRendererItem {
    /// Creates a new renderer item (`vlc_renderer_item_new`).
    ///
    /// `uri` must contain a valid protocol and a valid host. When `name` is `None`,
    /// the display name defaults to `"{protocol} ({host})"`.
    pub fn new(
        item_type: &str,
        name: Option<&str>,
        uri: &str,
        extra_sout: Option<&str>,
        demux_filter: Option<&str>,
        icon_uri: Option<&str>,
        flags: i32,
    ) -> VlcResult<Self> {
        let url = parse_renderer_uri(uri)?;

        let resolved_name = match name {
            Some(n) => n.to_owned(),
            None => format!("{} ({})", url.protocol, url.host),
        };

        let (dev_key, dev_val) = match name {
            Some(n) => ("device-name=", n),
            None => ("", ""),
        };
        let (extra_comma, extra_val) = match extra_sout {
            Some(extra) => (",", extra),
            None => ("", ""),
        };

        let sout = format!(
            "{}{{ip={},port={},{}{}{}{}}}",
            url.protocol, url.host, url.port, dev_key, dev_val, extra_comma, extra_val
        );

        Ok(Self {
            inner: Arc::new(VlcRendererItemInner {
                name: resolved_name,
                item_type: item_type.to_owned(),
                sout,
                icon_uri: icon_uri.map(str::to_owned),
                demux_filter: demux_filter.map(str::to_owned),
                flags,
            }),
        })
    }

    /// Returns the human-readable name (`vlc_renderer_item_name`).
    pub fn name(&self) -> &str {
        &self.inner.name
    }

    /// Returns the renderer item type (`vlc_renderer_item_type`).
    pub fn item_type(&self) -> &str {
        &self.inner.item_type
    }

    /// Returns the sout command string (`vlc_renderer_item_sout`).
    pub fn sout(&self) -> &str {
        &self.inner.sout
    }

    /// Returns the optional icon URI (`vlc_renderer_item_icon_uri`).
    pub fn icon_uri(&self) -> Option<&str> {
        self.inner.icon_uri.as_deref()
    }

    /// Returns the optional demux filter (`vlc_renderer_item_demux_filter`).
    pub fn demux_filter(&self) -> Option<&str> {
        self.inner.demux_filter.as_deref()
    }

    /// Returns the renderer capability flags (`vlc_renderer_item_flags`).
    pub fn flags(&self) -> i32 {
        self.inner.flags
    }

    /// Increments the atomic reference count and returns a new handle (`vlc_renderer_item_hold`).
    pub fn hold(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Decrements the atomic reference count by consuming this handle (`vlc_renderer_item_release`).
    pub fn release(self) {
        drop(self);
    }

    /// Returns the current strong reference count.
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }
}

/// Creates a new renderer item (`vlc_renderer_item_new`).
pub fn vlc_renderer_item_new(
    item_type: &str,
    name: Option<&str>,
    uri: &str,
    extra_sout: Option<&str>,
    demux_filter: Option<&str>,
    icon_uri: Option<&str>,
    flags: i32,
) -> VlcResult<VlcRendererItem> {
    VlcRendererItem::new(
        item_type,
        name,
        uri,
        extra_sout,
        demux_filter,
        icon_uri,
        flags,
    )
}

/// Returns the human-readable name of a renderer item (`vlc_renderer_item_name`).
pub fn vlc_renderer_item_name(item: &VlcRendererItem) -> &str {
    item.name()
}

/// Returns the type of a renderer item (`vlc_renderer_item_type`).
pub fn vlc_renderer_item_type(item: &VlcRendererItem) -> &str {
    item.item_type()
}

/// Returns the sout command string of a renderer item (`vlc_renderer_item_sout`).
pub fn vlc_renderer_item_sout(item: &VlcRendererItem) -> &str {
    item.sout()
}

/// Returns the icon URI of a renderer item (`vlc_renderer_item_icon_uri`).
pub fn vlc_renderer_item_icon_uri(item: &VlcRendererItem) -> Option<&str> {
    item.icon_uri()
}

/// Returns the demux filter of a renderer item (`vlc_renderer_item_demux_filter`).
pub fn vlc_renderer_item_demux_filter(item: &VlcRendererItem) -> Option<&str> {
    item.demux_filter()
}

/// Returns the flags of a renderer item (`vlc_renderer_item_flags`).
pub fn vlc_renderer_item_flags(item: &VlcRendererItem) -> i32 {
    item.flags()
}

/// Holds a renderer item, creating a new reference (`vlc_renderer_item_hold`).
pub fn vlc_renderer_item_hold(item: &VlcRendererItem) -> VlcRendererItem {
    item.hold()
}

/// Releases a renderer item reference (`vlc_renderer_item_release`).
pub fn vlc_renderer_item_release(item: VlcRendererItem) {
    item.release();
}

/// Single probed renderer discovery entry (`struct vlc_rd_probe`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcRdProbe {
    pub name: String,
    pub longname: String,
}

/// Probe accumulator collecting discovered renderer discovery modules (`vlc_probe_t`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct VlcProbe {
    entries: Vec<VlcRdProbe>,
}

impl VlcProbe {
    /// Creates an empty probe accumulator.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the probed entries collected so far.
    pub fn entries(&self) -> &[VlcRdProbe] {
        &self.entries
    }
}

/// Appends a renderer discovery module name and longname to a probe (`vlc_rd_probe_add`).
///
/// Always returns `Ok(VLC_PROBE_CONTINUE)` on success, matching upstream `vlc_rd_probe_add`.
pub fn vlc_rd_probe_add(
    probe: &mut VlcProbe,
    name: &str,
    longname: &str,
) -> VlcResult<i32> {
    probe.entries.push(VlcRdProbe {
        name: name.to_owned(),
        longname: longname.to_owned(),
    });
    Ok(VLC_PROBE_CONTINUE)
}

/// Runs renderer probe callbacks and returns parallel `(names, longnames)` lists
/// (`vlc_rd_get_names`).
///
/// Stops early if a probe returns `VLC_PROBE_STOP` (`0`). Returns
/// `Err(VlcError::Generic(...))` when zero entries are produced, matching
/// `if (i_count == 0) return VLC_EGENERIC;`.
pub fn vlc_rd_get_names<F>(
    probes: impl IntoIterator<Item = F>,
) -> VlcResult<(Vec<String>, Vec<String>)>
where
    F: FnMut(&mut VlcProbe) -> i32,
{
    let mut collector = VlcProbe::new();
    for mut probe_fn in probes {
        if probe_fn(&mut collector) == VLC_PROBE_STOP {
            break;
        }
    }

    if collector.entries.is_empty() {
        return Err(VlcError::Generic(
            "no renderer discovery modules probed".to_owned(),
        ));
    }

    let mut names = Vec::with_capacity(collector.entries.len());
    let mut longnames = Vec::with_capacity(collector.entries.len());
    for entry in collector.entries {
        names.push(entry.name);
        longnames.push(entry.longname);
    }

    Ok((names, longnames))
}

/// Parsed configuration chain entry (`config_chain_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigChainEntry {
    pub name: String,
    pub value: Option<String>,
}

/// Parses a VLC module-and-chain string (e.g. `"mdns{foo=bar,baz=1}"`) into
/// `(module_name, config_chain)`, mirroring `config_ChainCreate`.
pub fn parse_config_chain(input: Option<&str>) -> (Option<String>, Vec<ConfigChainEntry>) {
    let Some(raw) = input.map(str::trim) else {
        return (None, Vec::new());
    };
    if raw.is_empty() {
        return (None, Vec::new());
    }

    let Some(open_idx) = raw.find('{') else {
        return (Some(raw.to_owned()), Vec::new());
    };

    let name_part = raw[..open_idx].trim();
    let module_name = if name_part.is_empty() {
        None
    } else {
        Some(name_part.to_owned())
    };

    let rest = &raw[open_idx + 1..];
    let chain_body = match rest.rfind('}') {
        Some(close_idx) => &rest[..close_idx],
        None => rest,
    };

    let mut cfg = Vec::new();
    for token in split_chain_tokens(chain_body) {
        let trimmed = token.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            let key = k.trim();
            if !key.is_empty() {
                cfg.push(ConfigChainEntry {
                    name: key.to_owned(),
                    value: Some(unquote_chain_value(v.trim())),
                });
            }
        } else {
            cfg.push(ConfigChainEntry {
                name: trimmed.to_owned(),
                value: None,
            });
        }
    }

    (module_name, cfg)
}

fn split_chain_tokens(body: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    let mut start = 0;

    for (idx, b) in body.bytes().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        if b == b'\\' {
            escaped = true;
            continue;
        }
        match quote {
            Some(q) if b == q => quote = None,
            Some(_) => {}
            None if b == b'\'' || b == b'"' => quote = Some(b),
            None if b == b',' => {
                tokens.push(&body[start..idx]);
                start = idx + 1;
            }
            None => {}
        }
    }
    tokens.push(&body[start..]);
    tokens
}

fn unquote_chain_value(val: &str) -> String {
    if val.len() >= 2
        && ((val.starts_with('"') && val.ends_with('"'))
            || (val.starts_with('\'') && val.ends_with('\'')))
    {
        val[1..val.len() - 1].to_owned()
    } else {
        val.to_owned()
    }
}

/// Owner callback interface notified when renderer items are added or removed
/// (`struct vlc_renderer_discovery_owner`).
pub trait VlcRendererDiscoveryOwner: Send + Sync {
    /// Invoked when a renderer discovery module discovers a new item.
    fn item_added(&self, rd: &VlcRendererDiscovery, item: &VlcRendererItem);

    /// Invoked when a renderer discovery module removes an item.
    fn item_removed(&self, rd: &VlcRendererDiscovery, item: &VlcRendererItem);
}

/// Closure-backed [`VlcRendererDiscoveryOwner`] adapter.
pub struct VlcRendererDiscoveryCallbackOwner {
    on_added: Box<dyn Fn(&VlcRendererDiscovery, &VlcRendererItem) + Send + Sync>,
    on_removed: Box<dyn Fn(&VlcRendererDiscovery, &VlcRendererItem) + Send + Sync>,
}

impl VlcRendererDiscoveryCallbackOwner {
    /// Builds an owner from `item_added` and `item_removed` callbacks.
    pub fn new<FA, FR>(on_added: FA, on_removed: FR) -> Self
    where
        FA: Fn(&VlcRendererDiscovery, &VlcRendererItem) + Send + Sync + 'static,
        FR: Fn(&VlcRendererDiscovery, &VlcRendererItem) + Send + Sync + 'static,
    {
        Self {
            on_added: Box::new(on_added),
            on_removed: Box::new(on_removed),
        }
    }
}

impl VlcRendererDiscoveryOwner for VlcRendererDiscoveryCallbackOwner {
    fn item_added(&self, rd: &VlcRendererDiscovery, item: &VlcRendererItem) {
        (self.on_added)(rd, item);
    }

    fn item_removed(&self, rd: &VlcRendererDiscovery, item: &VlcRendererItem) {
        (self.on_removed)(rd, item);
    }
}

/// Module interface implemented by `"renderer_discovery"` capability providers.
pub trait VlcRdModule: Send + Sync {
    /// Canonical module name (e.g. `"microdns"`, `"bonjour"`).
    fn name(&self) -> &str;

    /// Optional human-readable module long name.
    fn longname(&self) -> &str {
        self.name()
    }

    /// Initializes the discovery module for `rd`.
    fn open(&self, rd: &mut VlcRendererDiscovery) -> VlcResult<()>;

    /// Tears down the discovery module for `rd`.
    fn close(&self, _rd: &mut VlcRendererDiscovery) {}
}

/// Registry of available `"renderer_discovery"` modules.
#[derive(Default)]
pub struct VlcRdModuleRegistry {
    modules: Mutex<Vec<Arc<dyn VlcRdModule>>>,
}

impl VlcRdModuleRegistry {
    /// Creates an empty module registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a renderer discovery module.
    pub fn register(&self, module: Arc<dyn VlcRdModule>) {
        if let Ok(mut guard) = self.modules.lock() {
            guard.push(module);
        }
    }

    fn find(&self, name: Option<&str>) -> Option<Arc<dyn VlcRdModule>> {
        let guard = self.modules.lock().ok()?;
        match name {
            Some(target) if !target.is_empty() => {
                guard.iter().find(|m| m.name() == target).cloned()
            }
            _ => guard.first().cloned(),
        }
    }
}

/// Active renderer discovery instance (`vlc_renderer_discovery_t`).
pub struct VlcRendererDiscovery {
    module: Option<Arc<dyn VlcRdModule>>,
    owner: Arc<dyn VlcRendererDiscoveryOwner>,
    name: Option<String>,
    cfg: Vec<ConfigChainEntry>,
    sys: Option<Box<dyn Any + Send + Sync>>,
}

impl VlcRendererDiscovery {
    /// Returns the parsed module name (`psz_name`).
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Returns the parsed configuration chain (`p_cfg`).
    pub fn cfg(&self) -> &[ConfigChainEntry] {
        &self.cfg
    }

    /// Stores module-private state (`p_sys`).
    pub fn set_sys<T: Any + Send + Sync>(&mut self, state: T) {
        self.sys = Some(Box::new(state));
    }

    /// Returns a shared reference to module-private state (`p_sys`).
    pub fn sys<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.sys.as_deref().and_then(|s| s.downcast_ref::<T>())
    }

    /// Returns a mutable reference to module-private state (`p_sys`).
    pub fn sys_mut<T: Any + Send + Sync>(&mut self) -> Option<&mut T> {
        self.sys.as_deref_mut().and_then(|s| s.downcast_mut::<T>())
    }

    /// Clears and returns module-private state (`p_sys`).
    pub fn take_sys<T: Any + Send + Sync>(&mut self) -> Option<Box<T>> {
        let boxed = self.sys.take()?;
        boxed.downcast::<T>().ok()
    }

    /// Emits an item-added event to the owner (`vlc_rd_add_item`).
    pub fn add_item(&self, item: &VlcRendererItem) {
        vlc_rd_add_item(self, item);
    }

    /// Emits an item-removed event to the owner (`vlc_rd_remove_item`).
    pub fn remove_item(&self, item: &VlcRendererItem) {
        vlc_rd_remove_item(self, item);
    }
}

/// Emits a renderer item addition notification (`vlc_rd_add_item`).
pub fn vlc_rd_add_item(rd: &VlcRendererDiscovery, item: &VlcRendererItem) {
    let owner = Arc::clone(&rd.owner);
    owner.item_added(rd, item);
}

/// Emits a renderer item removal notification (`vlc_rd_remove_item`).
pub fn vlc_rd_remove_item(rd: &VlcRendererDiscovery, item: &VlcRendererItem) {
    let owner = Arc::clone(&rd.owner);
    owner.item_removed(rd, item);
}

/// Creates and starts a new renderer discovery module (`vlc_rd_new`).
///
/// Parses `name` as a module-and-config chain (`module{k=v,...}`), resolves a matching
/// `"renderer_discovery"` module from `registry`, and opens it.
pub fn vlc_rd_new(
    registry: &VlcRdModuleRegistry,
    name: Option<&str>,
    owner: Arc<dyn VlcRendererDiscoveryOwner>,
) -> VlcResult<VlcRendererDiscovery> {
    let (parsed_name, cfg) = parse_config_chain(name);
    let module = registry.find(parsed_name.as_deref()).ok_or_else(|| {
        VlcError::NotFound(format!(
            "no suitable renderer discovery module for '{}'",
            name.unwrap_or("")
        ))
    })?;

    let mut rd = VlcRendererDiscovery {
        module: Some(Arc::clone(&module)),
        owner,
        name: parsed_name,
        cfg,
        sys: None,
    };

    if let Err(err) = module.open(&mut rd) {
        rd.module = None;
        rd.sys = None;
        return Err(err);
    }

    Ok(rd)
}

/// Closes and releases a renderer discovery instance (`vlc_rd_release`).
pub fn vlc_rd_release(mut rd: VlcRendererDiscovery) {
    if let Some(module) = rd.module.take() {
        module.close(&mut rd);
    }
    rd.sys = None;
    drop(rd);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn item_creation_sout_formatting_and_refcount() {
        let item = vlc_renderer_item_new(
            "chromecast",
            Some("Living Room TV"),
            "chromecast://192.168.1.50:8009",
            Some("tls=1"),
            Some("cc_demux"),
            Some("http://192.168.1.50/icon.png"),
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO,
        )
        .expect("valid renderer item");

        assert_eq!(vlc_renderer_item_name(&item), "Living Room TV");
        assert_eq!(vlc_renderer_item_type(&item), "chromecast");
        assert_eq!(
            vlc_renderer_item_sout(&item),
            "chromecast{ip=192.168.1.50,port=8009,device-name=Living Room TV,tls=1}"
        );
        assert_eq!(vlc_renderer_item_demux_filter(&item), Some("cc_demux"));
        assert_eq!(
            vlc_renderer_item_icon_uri(&item),
            Some("http://192.168.1.50/icon.png")
        );
        assert_eq!(
            vlc_renderer_item_flags(&item),
            VLC_RENDERER_CAN_AUDIO | VLC_RENDERER_CAN_VIDEO
        );
        assert_eq!(item.ref_count(), 1);

        let held = vlc_renderer_item_hold(&item);
        assert_eq!(item.ref_count(), 2);
        vlc_renderer_item_release(held);
        assert_eq!(item.ref_count(), 1);
    }

    #[test]
    fn item_default_name_ipv6_and_invalid_uri() {
        let item = vlc_renderer_item_new(
            "upnp",
            None,
            "http://[::1]/renderer",
            None,
            None,
            None,
            VLC_RENDERER_CAN_AUDIO,
        )
        .expect("IPv6 URI should parse");

        assert_eq!(item.name(), "http (::1)");
        assert_eq!(item.sout(), "http{ip=::1,port=0,}");

        assert!(
            vlc_renderer_item_new("chromecast", None, "not-a-uri", None, None, None, 0).is_err()
        );
        assert!(
            vlc_renderer_item_new("chromecast", None, "chromecast:///no-host", None, None, None, 0)
                .is_err()
        );
    }

    #[test]
    fn probe_add_and_get_names() {
        let empty = vlc_rd_get_names(std::iter::empty::<fn(&mut VlcProbe) -> i32>());
        assert!(matches!(empty, Err(VlcError::Generic(_))));

        let p1 = |probe: &mut VlcProbe| {
            vlc_rd_probe_add(probe, "microdns", "mDNS Network Discovery").unwrap()
        };
        let p2 = |probe: &mut VlcProbe| {
            let _ = vlc_rd_probe_add(probe, "bonjour", "Bonjour Discovery").unwrap();
            VLC_PROBE_STOP
        };
        let p3 = |probe: &mut VlcProbe| {
            vlc_rd_probe_add(probe, "unreachable", "Should not run after STOP").unwrap()
        };

        let (names, longnames) =
            vlc_rd_get_names([p1 as fn(&mut VlcProbe) -> i32, p2, p3]).expect("probe succeeds");
        assert_eq!(names, vec!["microdns", "bonjour"]);
        assert_eq!(
            longnames,
            vec!["mDNS Network Discovery", "Bonjour Discovery"]
        );
    }

    #[test]
    fn rd_lifecycle_config_chain_and_owner_events() {
        struct MockRdModule {
            closed: Arc<AtomicBool>,
        }

        impl VlcRdModule for MockRdModule {
            fn name(&self) -> &str {
                "microdns"
            }

            fn open(&self, rd: &mut VlcRendererDiscovery) -> VlcResult<()> {
                rd.set_sys(42_u32);
                let item = vlc_renderer_item_new(
                    "chromecast",
                    Some("Studio"),
                    "chromecast://10.0.0.2:8009",
                    None,
                    None,
                    None,
                    VLC_RENDERER_CAN_AUDIO,
                )?;
                rd.add_item(&item);
                rd.remove_item(&item);
                Ok(())
            }

            fn close(&self, rd: &mut VlcRendererDiscovery) {
                assert_eq!(rd.sys::<u32>(), Some(&42));
                self.closed.store(true, Ordering::SeqCst);
            }
        }

        let closed = Arc::new(AtomicBool::new(false));
        let registry = VlcRdModuleRegistry::new();
        registry.register(Arc::new(MockRdModule {
            closed: Arc::clone(&closed),
        }));

        let added = Arc::new(Mutex::new(Vec::<String>::new()));
        let removed = Arc::new(Mutex::new(Vec::<String>::new()));
        let added_c = Arc::clone(&added);
        let removed_c = Arc::clone(&removed);

        let owner = Arc::new(VlcRendererDiscoveryCallbackOwner::new(
            move |_rd, item| {
                added_c.lock().unwrap().push(item.name().to_owned());
            },
            move |_rd, item| {
                removed_c.lock().unwrap().push(item.name().to_owned());
            },
        ));

        assert!(vlc_rd_new(&registry, Some("missing_mod"), owner.clone()).is_err());

        let rd = vlc_rd_new(&registry, Some("microdns{timeout=500,ipv6}"), owner)
            .expect("module opens");
        assert_eq!(rd.name(), Some("microdns"));
        assert_eq!(
            rd.cfg(),
            &[
                ConfigChainEntry {
                    name: "timeout".to_owned(),
                    value: Some("500".to_owned()),
                },
                ConfigChainEntry {
                    name: "ipv6".to_owned(),
                    value: None,
                },
            ]
        );
        assert_eq!(added.lock().unwrap().as_slice(), &["Studio"]);
        assert_eq!(removed.lock().unwrap().as_slice(), &["Studio"]);

        vlc_rd_release(rd);
        assert!(closed.load(Ordering::SeqCst));
    }
}
