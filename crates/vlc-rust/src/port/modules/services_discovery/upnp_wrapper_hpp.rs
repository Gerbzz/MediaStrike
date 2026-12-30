//! Pure-Rust port of `videolan/vlc` `modules/services_discovery/upnp-wrapper.hpp`.
//!
//! Original C++ header: `modules/services_discovery/upnp-wrapper.hpp`
//! (and accompanying singleton semantics from `upnp-wrapper.cpp`).
//!
//! Copyright (C) 2004-2026 VLC authors and VideoLAN
//! Authors: Rémi Denis-Courmont, Christian Henz, Mirsal Ennaime,
//!          Hugo Beauzée-Luyssen, Shaleen Jain
//!
//! This module is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.

use std::any::Any;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::{Arc, Mutex, OnceLock};

use crate::prelude::*;

/// Handle type corresponding to `UpnpClient_Handle`.
pub type UpnpClientHandle = i32;

/// Invalid UPnP client handle sentinel.
pub const UPNP_INVALID_HANDLE: UpnpClientHandle = -1;

/// UPnP success status code (`UPNP_E_SUCCESS`).
pub const UPNP_E_SUCCESS: i32 = 0;

/// UPnP invalid handle error code (`UPNP_E_INVALID_HANDLE`).
pub const UPNP_E_INVALID_HANDLE: i32 = -100;

/// UPnP invalid parameter error code (`UPNP_E_INVALID_PARAM`).
pub const UPNP_E_INVALID_PARAM: i32 = -101;

/// UPnP out-of-handles error code (`UPNP_E_OUTOF_HANDLE`).
pub const UPNP_E_OUTOF_HANDLE: i32 = -102;

/// UPnP initialization failure error code (`UPNP_E_INIT`).
pub const UPNP_E_INIT: i32 = -105;

/// UPnP shutdown error code (`UPNP_E_FINISH`).
pub const UPNP_E_FINISH: i32 = -116;

/// UPnP init failed error code (`UPNP_E_INIT_FAILED`).
pub const UPNP_E_INIT_FAILED: i32 = -117;

/// Default port passed to `UpnpInit2` (`0` selects an ephemeral port).
pub const UPNP_DEFAULT_PORT: u16 = 0;

/// Maximum SOAP/XML content length passed to `UpnpSetMaxContentLength(INT_MAX)`.
pub const UPNP_MAX_CONTENT_LENGTH: usize = i32::MAX as usize;

/// SSDP IPv4 multicast discovery address (`239.255.255.250`).
pub const SSDP_MULTICAST_ADDR_V4: Ipv4Addr = Ipv4Addr::new(239, 255, 255, 250);

/// POSIX `IFF_UP` interface flag.
pub const IFF_UP: u32 = 0x1;

/// POSIX `IFF_LOOPBACK` interface flag.
pub const IFF_LOOPBACK: u32 = 0x8;

/// POSIX `IFF_POINTOPOINT` interface flag.
pub const IFF_POINTOPOINT: u32 = 0x10;

/// POSIX `IFF_RUNNING` interface flag.
pub const IFF_RUNNING: u32 = 0x40;

/// Mirrors the `UPNP_VERSION` check determining whether `UpnpEventPtr` is
/// `const void*` (libupnp 17.x or specific 1.x ranges) vs `void*`.
pub const fn upnp_event_ptr_is_const(major: u32, version: u32) -> bool {
    major == 17 || (major == 1 && (version < 11426 || (version > 11429 && version < 11800)))
}

/// UPnP callback event types (`Upnp_EventType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum UpnpEventType {
    ControlActionRequest,
    ControlActionComplete,
    ControlGetVarRequest,
    ControlGetVarComplete,
    DiscoveryAdvertisementAlive,
    DiscoveryAdvertisementByebye,
    DiscoverySearchResult,
    DiscoverySearchTimeout,
    EventSubscriptionRequest,
    EventReceived,
    EventRenewalComplete,
    EventSubscribeComplete,
    EventUnsubscribeComplete,
    EventAutorunSubscribe,
    EventSubscriptionExpired,
    Raw(i32),
}

/// Pure-Rust representation of an event payload passed to `UpnpListener::on_event`
/// (replaces untyped `UpnpEventPtr`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct UpnpEvent {
    pub err_code: i32,
    pub expires: i32,
    pub device_id: String,
    pub device_type: String,
    pub service_id: String,
    pub service_type: String,
    pub location: String,
    pub os: String,
    pub date: String,
    pub ext: String,
    pub sid: String,
    pub timestamp: VlcTick,
}

impl Default for UpnpEvent {
    fn default() -> Self {
        Self::new()
    }
}

impl UpnpEvent {
    /// Creates an empty `UpnpEvent` with `UPNP_E_SUCCESS` and invalid timestamp.
    pub fn new() -> Self {
        Self {
            err_code: UPNP_E_SUCCESS,
            expires: 0,
            device_id: String::new(),
            device_type: String::new(),
            service_id: String::new(),
            service_type: String::new(),
            location: String::new(),
            os: String::new(),
            date: String::new(),
            ext: String::new(),
            sid: String::new(),
            timestamp: VLC_TICK_INVALID,
        }
    }
}

/// Listener interface corresponding to `UpnpInstanceWrapper::Listener`.
pub trait UpnpListener: Send + Sync {
    /// Invoked by `UpnpInstanceWrapper::callback` when a UPnP event arrives.
    fn on_event(
        &self,
        event_type: UpnpEventType,
        event: &UpnpEvent,
        user_data: Option<&(dyn Any + Send + Sync)>,
    ) -> i32;
}

/// Shared reference-counted listener handle (`std::shared_ptr<Listener>`).
pub type ListenerPtr = Arc<dyn UpnpListener>;

fn same_listener(a: &ListenerPtr, b: &ListenerPtr) -> bool {
    let pa: *const () = Arc::as_ptr(a).cast();
    let pb: *const () = Arc::as_ptr(b).cast();
    pa == pb
}

struct RegistryInner {
    instance: Option<Arc<UpnpInstanceWrapper>>,
    refcount: usize,
    listeners: Vec<ListenerPtr>,
    next_handle: UpnpClientHandle,
}

impl std::fmt::Debug for RegistryInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RegistryInner")
            .field("has_instance", &self.instance.is_some())
            .field("refcount", &self.refcount)
            .field("listener_count", &self.listeners.len())
            .field("next_handle", &self.next_handle)
            .finish()
    }
}

impl Default for RegistryInner {
    fn default() -> Self {
        Self {
            instance: None,
            refcount: 0,
            listeners: Vec::new(),
            next_handle: 1,
        }
    }
}

impl std::fmt::Debug for UpnpInstanceRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let guard = self.inner.lock();
        match guard {
            Ok(inner) => f
                .debug_struct("UpnpInstanceRegistry")
                .field("has_instance", &inner.instance.is_some())
                .field("refcount", &inner.refcount)
                .field("listener_count", &inner.listeners.len())
                .finish(),
            Err(_) => f
                .debug_struct("UpnpInstanceRegistry")
                .field("poisoned", &true)
                .finish(),
        }
    }
}

/// Thread-safe manager backing the `UpnpInstanceWrapper` singleton and listeners.
///
/// The process-wide singleton uses a global `OnceLock<UpnpInstanceRegistry>`, while
/// independent registries may also be instantiated for isolated testing.
#[derive(Clone, Default)]
pub struct UpnpInstanceRegistry {
    inner: Arc<Mutex<RegistryInner>>,
}

impl UpnpInstanceRegistry {
    /// Creates a new isolated UPnP instance registry.
    pub fn new() -> Self {
        Self::default()
    }

    /// Acquires the singleton `UpnpInstanceWrapper`, initializing it on first use
    /// and incrementing its reference count.
    pub fn get(&self, miface: Option<&str>) -> VlcResult<Arc<UpnpInstanceWrapper>> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("UPnP registry lock poisoned".to_string()))?;

        if inner.instance.is_none() {
            let selected_iface = miface
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .or_else(get_preferred_adapter);

            let handle = inner.next_handle;
            inner.next_handle = if handle == i32::MAX { 1 } else { handle + 1 };

            let wrapper = Arc::new(UpnpInstanceWrapper {
                handle,
                interface: selected_iface,
                port: UPNP_DEFAULT_PORT,
                max_content_length: UPNP_MAX_CONTENT_LENGTH,
                relax_xml_parser: true,
                registry: self.clone(),
            });
            inner.instance = Some(wrapper);
        }

        inner.refcount = inner.refcount.saturating_add(1);
        inner
            .instance
            .as_ref()
            .cloned()
            .ok_or_else(|| VlcError::Generic("failed to acquire UPnP instance".to_string()))
    }

    /// Acquires the singleton wrapped in an RAII guard that calls `release` on drop.
    pub fn acquire(&self, miface: Option<&str>) -> VlcResult<UpnpInstanceGuard> {
        let instance = self.get(miface)?;
        Ok(UpnpInstanceGuard {
            instance,
            released: false,
        })
    }

    /// Decrements the reference count and tears down the singleton when it hits zero.
    /// Returns `true` if the singleton instance was destroyed by this call.
    pub fn release(&self) -> bool {
        let Ok(mut inner) = self.inner.lock() else {
            return false;
        };
        if inner.refcount == 0 {
            return false;
        }
        inner.refcount -= 1;
        if inner.refcount == 0 {
            inner.instance = None;
            return true;
        }
        false
    }

    /// Returns the current reference count.
    pub fn refcount(&self) -> usize {
        self.inner.lock().map(|g| g.refcount).unwrap_or(0)
    }

    /// Registers a listener if not already registered (pointer-identity deduplication).
    pub fn add_listener(&self, listener: ListenerPtr) {
        if let Ok(mut inner) = self.inner.lock() {
            if !inner
                .listeners
                .iter()
                .any(|existing| same_listener(existing, &listener))
            {
                inner.listeners.push(listener);
            }
        }
    }

    /// Unregisters a previously registered listener.
    pub fn remove_listener(&self, listener: &ListenerPtr) {
        if let Ok(mut inner) = self.inner.lock() {
            if let Some(pos) = inner
                .listeners
                .iter()
                .position(|existing| same_listener(existing, listener))
            {
                inner.listeners.remove(pos);
            }
        }
    }

    /// Returns the number of currently registered listeners.
    pub fn listener_count(&self) -> usize {
        self.inner.lock().map(|g| g.listeners.len()).unwrap_or(0)
    }

    /// Dispatches an event to all registered listeners, mirroring `UpnpInstanceWrapper::Callback`.
    ///
    /// Listeners are snapshotted under the lock and invoked without holding the lock
    /// to prevent deadlocks if a listener registers or removes listeners re-entrantly.
    pub fn callback(
        &self,
        event_type: UpnpEventType,
        event: &UpnpEvent,
        user_data: Option<&(dyn Any + Send + Sync)>,
    ) -> i32 {
        let listeners: Vec<ListenerPtr> = match self.inner.lock() {
            Ok(inner) => inner.listeners.clone(),
            Err(_) => return UPNP_E_FINISH,
        };
        for listener in &listeners {
            let _ = listener.on_event(event_type, event, user_data);
        }
        UPNP_E_SUCCESS
    }
}

static GLOBAL_REGISTRY: OnceLock<UpnpInstanceRegistry> = OnceLock::new();

fn global_registry() -> &'static UpnpInstanceRegistry {
    GLOBAL_REGISTRY.get_or_init(UpnpInstanceRegistry::new)
}

/// Singleton wrapper around the UPnP client control-point instance.
///
/// Mirrors `UpnpInstanceWrapper` in `upnp-wrapper.hpp`.
#[derive(Debug)]
pub struct UpnpInstanceWrapper {
    handle: UpnpClientHandle,
    interface: Option<String>,
    port: u16,
    max_content_length: usize,
    relax_xml_parser: bool,
    registry: UpnpInstanceRegistry,
}

impl UpnpInstanceWrapper {
    /// Increments the singleton reference count and returns the process-wide instance.
    pub fn get(miface: Option<&str>) -> VlcResult<Arc<Self>> {
        global_registry().get(miface)
    }

    /// Acquires the process-wide singleton wrapped in an RAII `UpnpInstanceGuard`.
    pub fn acquire(miface: Option<&str>) -> VlcResult<UpnpInstanceGuard> {
        global_registry().acquire(miface)
    }

    /// Decrements the reference count on the owning registry, tearing down the
    /// singleton when the last reference is released.
    pub fn release(&self) -> bool {
        self.registry.release()
    }

    /// Returns the UPnP client handle (`UpnpInstanceWrapper::handle()`).
    pub fn handle(&self) -> UpnpClientHandle {
        self.handle
    }

    /// Returns the configured multicast interface name, if one was specified.
    pub fn interface(&self) -> Option<&str> {
        self.interface.as_deref()
    }

    /// Returns the UPnP listen port (`0` means auto-selected).
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Returns the configured maximum content length (`INT_MAX`).
    pub fn max_content_length(&self) -> usize {
        self.max_content_length
    }

    /// Returns whether relaxed XML parsing is enabled (`ixmlRelaxParser(1)`).
    pub fn relax_xml_parser(&self) -> bool {
        self.relax_xml_parser
    }

    /// Registers a listener (`UpnpInstanceWrapper::addListener`).
    pub fn add_listener(&self, listener: ListenerPtr) {
        self.registry.add_listener(listener);
    }

    /// Removes a listener (`UpnpInstanceWrapper::removeListener`).
    pub fn remove_listener(&self, listener: &ListenerPtr) {
        self.registry.remove_listener(listener);
    }

    /// Dispatches an event across all listeners of the global singleton
    /// (`UpnpInstanceWrapper::Callback`).
    pub fn callback(
        event_type: UpnpEventType,
        event: &UpnpEvent,
        user_data: Option<&(dyn Any + Send + Sync)>,
    ) -> i32 {
        global_registry().callback(event_type, event, user_data)
    }

    /// Returns the current reference count of the global singleton.
    pub fn global_refcount() -> usize {
        global_registry().refcount()
    }

    /// Returns the number of listeners registered on the global singleton.
    pub fn global_listener_count() -> usize {
        global_registry().listener_count()
    }
}

/// RAII guard that automatically calls `UpnpInstanceWrapper::release` when dropped.
#[derive(Debug)]
pub struct UpnpInstanceGuard {
    instance: Arc<UpnpInstanceWrapper>,
    released: bool,
}

impl UpnpInstanceGuard {
    /// Returns a reference to the wrapped `UpnpInstanceWrapper`.
    pub fn instance(&self) -> &Arc<UpnpInstanceWrapper> {
        &self.instance
    }

    /// Explicitly releases the guard early.
    pub fn release_now(mut self) -> bool {
        self.released = true;
        self.instance.release()
    }
}

impl Drop for UpnpInstanceGuard {
    fn drop(&mut self) {
        if !self.released {
            self.released = true;
            let _ = self.instance.release();
        }
    }
}

// ============================================================================
// XML helper (`xml_getChildElementValue`)
// ============================================================================

/// Node in an XML DOM tree (pure-Rust equivalent of `IXML_Node`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum XmlNode {
    Element(XmlElement),
    Text(String),
}

/// Element in an XML DOM tree (pure-Rust equivalent of `IXML_Element`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct XmlElement {
    pub tag_name: String,
    pub children: Vec<XmlNode>,
}

impl XmlElement {
    /// Creates an empty element with the given tag name.
    pub fn new(tag_name: impl Into<String>) -> Self {
        Self {
            tag_name: tag_name.into(),
            children: Vec::new(),
        }
    }

    /// Creates an element containing a single text child node.
    pub fn with_text(tag_name: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            tag_name: tag_name.into(),
            children: vec![XmlNode::Text(text.into())],
        }
    }

    /// Appends a child node to this element.
    pub fn push_child(&mut self, node: XmlNode) {
        self.children.push(node);
    }

    /// Appends a child element to this element.
    pub fn push_element(&mut self, element: XmlElement) {
        self.children.push(XmlNode::Element(element));
    }

    /// Appends a text node to this element.
    pub fn push_text(&mut self, text: impl Into<String>) {
        self.children.push(XmlNode::Text(text.into()));
    }

    /// Collects all descendant elements matching `tag_name` (or `"*"` for any)
    /// in depth-first pre-order, mirroring `ixmlElement_getElementsByTagName`.
    pub fn get_elements_by_tag_name(&self, tag_name: &str) -> Vec<&XmlElement> {
        let mut out = Vec::new();
        self.collect_elements_by_tag_name(tag_name, &mut out);
        out
    }

    fn collect_elements_by_tag_name<'a>(&'a self, tag_name: &str, out: &mut Vec<&'a XmlElement>) {
        for child in &self.children {
            if let XmlNode::Element(elem) = child {
                if tag_name == "*" || elem.tag_name == tag_name {
                    out.push(elem);
                }
                elem.collect_elements_by_tag_name(tag_name, out);
            }
        }
    }
}

/// Returns the text value of the first descendant element matching `tag_name`,
/// or `None` if no matching element exists or its first child is not a text node.
///
/// Mirrors `xml_getChildElementValue(IXML_Element* p_parent, const char* psz_tag_name)`.
#[doc(alias = "xml_getChildElementValue")]
pub fn xml_get_child_element_value<'a>(
    parent: &'a XmlElement,
    tag_name: &str,
) -> Option<&'a str> {
    if tag_name.is_empty() {
        return None;
    }
    let elements = parent.get_elements_by_tag_name(tag_name);
    let first_elem = elements.first()?;
    match first_elem.children.first()? {
        XmlNode::Text(value) => Some(value.as_str()),
        XmlNode::Element(_) => None,
    }
}

// ============================================================================
// Platform network adapter selection helpers
// ============================================================================

/// Windows interface operational status (`IF_OPER_STATUS`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum IfOperStatus {
    Up,
    Down,
    Testing,
    Unknown,
    Dormant,
    NotPresent,
    LowerLayerDown,
}

/// Windows `IP_ADAPTER_ADDRESSES` structure layout variant.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WindowsAdapterLayout {
    /// Windows XP / Server 2003 layout (`IP_ADAPTER_ADDRESSES_XP`).
    Xp,
    /// Windows Vista / Longhorn and later layout (`IP_ADAPTER_ADDRESSES_LH`).
    VistaPlus,
}

/// Pure-Rust representation of Windows `IP_ADAPTER_ADDRESSES`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct WindowsAdapterAddress {
    pub friendly_name: String,
    pub oper_status: IfOperStatus,
    pub layout: WindowsAdapterLayout,
    pub if_index: u32,
    pub ipv6_if_index: u32,
    pub has_gateway: bool,
    pub ipv4_enabled: bool,
    pub ipv6_enabled: bool,
    pub multicast_addresses: Vec<IpAddr>,
}

/// Checks whether a Windows adapter joins the SSDP IPv4 multicast address `239.255.255.250`.
///
/// Mirrors `getMulticastAddress(IP_ADAPTER_ADDRESSES*)`.
#[doc(alias = "getMulticastAddress")]
pub fn get_multicast_address(adapter: &WindowsAdapterAddress) -> Option<IpAddr> {
    let target = IpAddr::V4(SSDP_MULTICAST_ADDR_V4);
    adapter
        .multicast_addresses
        .iter()
        .copied()
        .find(|&addr| addr == target)
}

/// Evaluates whether a Windows network adapter is suitable for UPnP discovery.
///
/// Mirrors `isAdapterSuitable(IP_ADAPTER_ADDRESSES*)`.
#[doc(alias = "isAdapterSuitable")]
pub fn is_adapter_suitable(adapter: &WindowsAdapterAddress, enable_ipv6: bool) -> bool {
    if adapter.oper_status != IfOperStatus::Up {
        return false;
    }

    match adapter.layout {
        WindowsAdapterLayout::Xp => {
            if enable_ipv6 {
                adapter.ipv6_if_index != 0 || adapter.if_index != 0
            } else {
                adapter.if_index != 0
            }
        }
        WindowsAdapterLayout::VistaPlus => {
            if !adapter.has_gateway {
                return false;
            }
            if enable_ipv6 {
                adapter.ipv6_enabled || adapter.ipv4_enabled
            } else {
                adapter.ipv4_enabled
            }
        }
    }
}

/// Selects the first suitable Windows adapter that supports the `239.255.255.250`
/// multicast group, returning its friendly name.
///
/// Mirrors the Windows `getPreferedAdapter()` loop.
pub fn select_preferred_windows_adapter(
    adapters: &[WindowsAdapterAddress],
    enable_ipv6: bool,
) -> Option<String> {
    for adapter in adapters {
        if is_adapter_suitable(adapter, enable_ipv6) && get_multicast_address(adapter).is_some() {
            return Some(adapter.friendly_name.clone());
        }
    }
    None
}

/// Pure-Rust representation of a POSIX `struct ifaddrs` entry.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InterfaceAddress {
    pub name: String,
    pub flags: u32,
    pub address: Option<IpAddr>,
}

/// Checks whether raw interface flags satisfy `IFF_UP | IFF_RUNNING` and exclude
/// `IFF_LOOPBACK | IFF_POINTOPOINT`.
pub const fn has_necessary_interface_flags(flags: u32) -> bool {
    (flags & IFF_UP) != 0
        && (flags & IFF_RUNNING) != 0
        && (flags & IFF_LOOPBACK) == 0
        && (flags & IFF_POINTOPOINT) == 0
}

/// Checks whether an interface has the required operational flags for UPnP discovery.
///
/// Mirrors `necessaryFlagsSetOnInterface(struct ifaddrs*)`.
#[doc(alias = "necessaryFlagsSetOnInterface")]
pub fn necessary_flags_set_on_interface(iface: &InterfaceAddress) -> bool {
    has_necessary_interface_flags(iface.flags)
}

/// Returns `true` if `addr` is in the IPv4 link-local range `169.254.0.0/16` (`IN_LINKLOCAL`).
pub const fn is_ipv4_link_local(addr: Ipv4Addr) -> bool {
    let octets = addr.octets();
    octets[0] == 169 && octets[1] == 254
}

/// Returns `true` if `addr` is in the IPv6 link-local range `fe80::/10` (`IN6_IS_ADDR_LINKLOCAL`).
pub const fn is_ipv6_link_local(addr: Ipv6Addr) -> bool {
    let segments = addr.segments();
    (segments[0] & 0xffc0) == 0xfe80
}

/// Returns `true` if the interface carries a non-link-local routable IPv4 (or IPv6
/// when `enable_ipv6` is set) address.
///
/// Mirrors `routableAddressSetOnInterface(struct ifaddrs*)`.
#[doc(alias = "routableAddressSetOnInterface")]
pub fn routable_address_set_on_interface(iface: &InterfaceAddress, enable_ipv6: bool) -> bool {
    match iface.address {
        None => false,
        Some(IpAddr::V4(addr4)) => !is_ipv4_link_local(addr4),
        Some(IpAddr::V6(addr6)) => enable_ipv6 && !is_ipv6_link_local(addr6),
    }
}

/// Selects the preferred iOS/tvOS interface name: the first interface with a routable
/// address and necessary flags, or falling back to the first interface with necessary flags.
///
/// Mirrors the iOS/tvOS `getPreferedAdapter()` selection loop.
pub fn select_preferred_darwin_mobile_adapter(
    interfaces: &[InterfaceAddress],
    enable_ipv6: bool,
) -> Option<String> {
    let mut candidate: Option<&InterfaceAddress> = None;
    for iface in interfaces {
        if necessary_flags_set_on_interface(iface) {
            if candidate.is_none() {
                candidate = Some(iface);
            }
            if routable_address_set_on_interface(iface, enable_ipv6) {
                candidate = Some(iface);
                break;
            }
        }
    }
    candidate.map(|iface| iface.name.clone())
}

/// Returns the default preferred network adapter name for UPnP discovery when no
/// explicit `"miface"` is configured.
///
/// In pure-Rust `std` without OS FFI probes, returns `None` (matching the `*nix`
/// and Android behavior in `upnp-wrapper.hpp`, letting UPnP use its default interface).
#[doc(alias = "getPreferedAdapter")]
pub fn get_preferred_adapter() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct CountingListener {
        calls: AtomicUsize,
        last_err_code: Mutex<Option<i32>>,
    }

    impl CountingListener {
        fn new() -> Self {
            Self {
                calls: AtomicUsize::new(0),
                last_err_code: Mutex::new(None),
            }
        }

        fn call_count(&self) -> usize {
            self.calls.load(Ordering::SeqCst)
        }
    }

    impl UpnpListener for CountingListener {
        fn on_event(
            &self,
            _event_type: UpnpEventType,
            event: &UpnpEvent,
            _user_data: Option<&(dyn Any + Send + Sync)>,
        ) -> i32 {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if let Ok(mut guard) = self.last_err_code.lock() {
                *guard = Some(event.err_code);
            }
            UPNP_E_SUCCESS
        }
    }

    #[test]
    fn singleton_refcount_and_listener_dispatch() {
        let registry = UpnpInstanceRegistry::new();
        let a = registry.get(Some("eth0")).expect("first get succeeds");
        let b = registry.get(Some("wlan0")).expect("second get reuses singleton");

        assert_eq!(a.handle(), b.handle());
        assert_eq!(a.interface(), Some("eth0"));
        assert_eq!(b.max_content_length(), UPNP_MAX_CONTENT_LENGTH);
        assert!(b.relax_xml_parser());
        assert_eq!(registry.refcount(), 2);

        let listener_concrete = Arc::new(CountingListener::new());
        let listener: ListenerPtr = listener_concrete.clone();
        a.add_listener(listener.clone());
        // Duplicate registration should be ignored.
        b.add_listener(listener.clone());
        assert_eq!(registry.listener_count(), 1);

        let mut evt = UpnpEvent::new();
        evt.err_code = 42;
        evt.device_id = "uuid:1234".to_string();
        let rc = registry.callback(UpnpEventType::DiscoverySearchResult, &evt, None);
        assert_eq!(rc, UPNP_E_SUCCESS);
        assert_eq!(listener_concrete.call_count(), 1);
        assert_eq!(*listener_concrete.last_err_code.lock().unwrap(), Some(42));

        b.remove_listener(&listener);
        assert_eq!(registry.listener_count(), 0);
        assert!(!b.release());
        assert_eq!(registry.refcount(), 1);
        assert!(a.release());
        assert_eq!(registry.refcount(), 0);
    }

    #[test]
    fn xml_get_child_element_value_behaves_like_ixml() {
        let mut device = XmlElement::new("device");
        device.push_element(XmlElement::with_text("friendlyName", "Living Room Media"));
        let mut nested = XmlElement::new("serviceList");
        let mut service = XmlElement::new("service");
        service.push_element(XmlElement::with_text("serviceType", "urn:schemas-upnp-org:service:ContentDirectory:1"));
        nested.push_element(service);
        device.push_element(nested);
        device.push_element(XmlElement::new("emptyTag"));

        assert_eq!(
            xml_get_child_element_value(&device, "friendlyName"),
            Some("Living Room Media")
        );
        assert_eq!(
            xml_get_child_element_value(&device, "serviceType"),
            Some("urn:schemas-upnp-org:service:ContentDirectory:1")
        );
        assert_eq!(xml_get_child_element_value(&device, "emptyTag"), None);
        assert_eq!(xml_get_child_element_value(&device, "missing"), None);
        assert_eq!(xml_get_child_element_value(&device, ""), None);
    }

    #[test]
    fn windows_adapter_suitability_and_multicast_selection() {
        let down_adapter = WindowsAdapterAddress {
            friendly_name: "Disconnected".to_string(),
            oper_status: IfOperStatus::Down,
            layout: WindowsAdapterLayout::VistaPlus,
            if_index: 1,
            ipv6_if_index: 0,
            has_gateway: true,
            ipv4_enabled: true,
            ipv6_enabled: false,
            multicast_addresses: vec![IpAddr::V4(SSDP_MULTICAST_ADDR_V4)],
        };
        let no_gateway_adapter = WindowsAdapterAddress {
            friendly_name: "HostOnly".to_string(),
            oper_status: IfOperStatus::Up,
            layout: WindowsAdapterLayout::VistaPlus,
            if_index: 2,
            ipv6_if_index: 0,
            has_gateway: false,
            ipv4_enabled: true,
            ipv6_enabled: false,
            multicast_addresses: vec![IpAddr::V4(SSDP_MULTICAST_ADDR_V4)],
        };
        let good_adapter = WindowsAdapterAddress {
            friendly_name: "Ethernet".to_string(),
            oper_status: IfOperStatus::Up,
            layout: WindowsAdapterLayout::VistaPlus,
            if_index: 3,
            ipv6_if_index: 0,
            has_gateway: true,
            ipv4_enabled: true,
            ipv6_enabled: false,
            multicast_addresses: vec![
                IpAddr::V4(Ipv4Addr::new(224, 0, 0, 1)),
                IpAddr::V4(SSDP_MULTICAST_ADDR_V4),
            ],
        };

        assert!(!is_adapter_suitable(&down_adapter, false));
        assert!(!is_adapter_suitable(&no_gateway_adapter, false));
        assert!(is_adapter_suitable(&good_adapter, false));
        assert_eq!(
            select_preferred_windows_adapter(
                &[down_adapter, no_gateway_adapter, good_adapter],
                false
            ),
            Some("Ethernet".to_string())
        );
    }

    #[test]
    fn darwin_mobile_routable_interface_selection() {
        let interfaces = vec![
            InterfaceAddress {
                name: "lo0".to_string(),
                flags: IFF_UP | IFF_RUNNING | IFF_LOOPBACK,
                address: Some(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1))),
            },
            InterfaceAddress {
                name: "en0".to_string(),
                flags: IFF_UP | IFF_RUNNING,
                address: Some(IpAddr::V4(Ipv4Addr::new(169, 254, 10, 5))),
            },
            InterfaceAddress {
                name: "en1".to_string(),
                flags: IFF_UP | IFF_RUNNING,
                address: Some(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 42))),
            },
        ];

        assert_eq!(
            select_preferred_darwin_mobile_adapter(&interfaces, false),
            Some("en1".to_string())
        );

        // Falls back to first interface with necessary flags if none is routable.
        let link_local_only = vec![interfaces[0].clone(), interfaces[1].clone()];
        assert_eq!(
            select_preferred_darwin_mobile_adapter(&link_local_only, false),
            Some("en0".to_string())
        );

        // Link-local IPv6 detection (`fe80::/10`) vs global unicast.
        let v6_ll = Ipv6Addr::new(0xfe80, 0, 0, 0, 1, 2, 3, 4);
        let v6_global = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1);
        assert!(is_ipv6_link_local(v6_ll));
        assert!(!is_ipv6_link_local(v6_global));
        assert!(upnp_event_ptr_is_const(17, 170000));
        assert!(!upnp_event_ptr_is_const(1, 11426));
    }

    #[test]
    fn raii_guard_releases_on_drop_and_early_release() {
        let registry = UpnpInstanceRegistry::new();
        {
            let g1 = registry.acquire(None).expect("acquire g1");
            let g2 = registry.acquire(Some("   ")).expect("acquire g2");
            assert_eq!(registry.refcount(), 2);
            assert_eq!(g1.instance().interface(), None);
            assert!(!g2.release_now());
            assert_eq!(registry.refcount(), 1);
        }
        assert_eq!(registry.refcount(), 0);
    }
}
