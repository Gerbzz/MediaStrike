//! Pure-Rust port of `videolan/vlc` `modules/control/upnp_server/upnp_server.cpp`.
//!
//! Copyright (C) 2024 VLC authors and VideoLAN
//! Upstream authors: Hamza Parnica <hparnica@gmail.com>, Alaric Senat <alaric@videolabs.io>
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use crate::prelude::*;
use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};

/// ContentDirectory UPnP service ID (`CDS_ID`).
pub const CDS_ID: &str = "urn:upnp-org:serviceId:ContentDirectory";
/// ConnectionManager UPnP service ID (`CMS_ID`).
pub const CMS_ID: &str = "urn:upnp-org:serviceId:ConnectionManager";
/// Microsoft MediaReceiverRegistrar service ID.
pub const MS_REGISTRAR_ID: &str = "urn:microsoft.com:serviceId:X_MS_MediaReceiverRegistrar";
/// Microsoft MediaReceiverRegistrar service type.
pub const MS_REGISTRAR_TYPE: &str = "urn:microsoft.com:service:X_MS_MediaReceiverRegistrar:1";

/// ContentDirectory UPnP service type (`UPNP_SERVICE_TYPE("ContentDirectory")`).
pub const CDS_SERVICE_TYPE: &str = "urn:schemas-upnp-org:service:ContentDirectory:1";
/// ConnectionManager UPnP service type (`UPNP_SERVICE_TYPE("ConnectionManager")`).
pub const CMS_SERVICE_TYPE: &str = "urn:schemas-upnp-org:service:ConnectionManager:1";

/// VLC module configuration prefix (`SERVER_PREFIX`).
pub const SERVER_PREFIX: &str = "upnp-server-";
/// Default UPnP server friendly name (`SERVER_DEFAULT_NAME`).
pub const SERVER_DEFAULT_NAME: &str = "VLC Media Server";

/// Default SSDP advertisement expiration in seconds (`UpnpSendAdvertisement(..., 1800)`).
pub const UPNP_ADVERTISEMENT_TTL_SECS: i32 = 1800;

/// Virtual HTTP directories registered on the libupnp webserver.
pub const VIRTUAL_DIRS: [&str; 3] = ["/media", "/thumbnail", "/subtitle"];

/// DIDL-Lite XML namespace constants.
pub const DIDL_LITE_XMLNS: &str = "urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/";
pub const DIDL_DC_XMLNS: &str = "http://purl.org/dc/elements/1.1/";
pub const DIDL_UPNP_XMLNS: &str = "urn:schemas-upnp-org:metadata-1-0/upnp/";

/// Libupnp status / error codes used by `upnp_server.cpp`.
pub const UPNP_E_SUCCESS: i32 = 0;
pub const UPNP_E_INVALID_ACTION: i32 = -115;
pub const UPNP_E_BAD_REQUEST: i32 = -113;
pub const UPNP_E_FILE_NOT_FOUND: i32 = -106;

/// UPnP SOAP action error codes set via `UpnpActionRequest_set_ErrCode`.
pub const UPNP_ACTION_ERR_NOT_FOUND: i32 = 404;
pub const UPNP_ACTION_ERR_INTERNAL: i32 = 500;

/// Build a UPnP service type URN (`UPNP_SERVICE_TYPE(service)`).
pub fn upnp_service_type(service: &str) -> String {
    format!("urn:schemas-upnp-org:service:{service}:1")
}

/// Build a UPnP service ID URN (`urn:upnp-org:serviceId:<service>`).
pub fn upnp_service_id(service: &str) -> String {
    format!("urn:upnp-org:serviceId:{service}")
}

/// Minimal XML node mirroring `xml::Node` / `xml::Element` / `xml::Document`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum XmlNode {
    Element(XmlElement),
    Text(String),
}

/// Minimal XML element with ordered attributes and children.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct XmlElement {
    pub name: String,
    pub attributes: Vec<(String, String)>,
    pub children: Vec<XmlNode>,
}

impl XmlElement {
    /// Create a new XML element with the given tag name.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            attributes: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Set or update an attribute on this element (`ixmlElement_setAttribute`).
    pub fn set_attribute(&mut self, name: impl Into<String>, value: impl Into<String>) {
        let name = name.into();
        let value = value.into();
        if let Some((_, existing)) = self.attributes.iter_mut().find(|(k, _)| *k == name) {
            *existing = value;
        } else {
            self.attributes.push((name, value));
        }
    }

    /// Append a child node (`ixmlNode_appendChild`).
    pub fn add_child(&mut self, child: XmlNode) {
        self.children.push(child);
    }

    /// Append a child element.
    pub fn add_child_element(&mut self, child: XmlElement) {
        self.children.push(XmlNode::Element(child));
    }

    /// Append a text node child.
    pub fn add_text(&mut self, text: impl Into<String>) {
        self.children.push(XmlNode::Text(text.into()));
    }

    /// Append multiple child nodes.
    pub fn add_children<I>(&mut self, children: I)
    where
        I: IntoIterator<Item = XmlNode>,
    {
        self.children.extend(children);
    }

    /// Serialize this element to an XML string.
    pub fn write_xml(&self, out: &mut String) {
        out.push('<');
        out.push_str(&self.name);
        for (k, v) in &self.attributes {
            out.push(' ');
            out.push_str(k);
            out.push_str("=\"");
            push_xml_escaped(out, v, true);
            out.push('"');
        }
        if self.children.is_empty() {
            out.push_str("/>");
            return;
        }
        out.push('>');
        for child in &self.children {
            match child {
                XmlNode::Element(el) => el.write_xml(out),
                XmlNode::Text(txt) => push_xml_escaped(out, txt, false),
            }
        }
        out.push_str("</");
        out.push_str(&self.name);
        out.push('>');
    }
}

/// Minimal XML document mirroring `xml::Document`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XmlDocument {
    pub entry: Option<XmlElement>,
}

impl XmlDocument {
    pub fn new() -> Self {
        Self { entry: None }
    }

    pub fn create_element(&self, name: impl Into<String>) -> XmlElement {
        XmlElement::new(name)
    }

    pub fn create_text_node(&self, text: impl Into<String>) -> XmlNode {
        XmlNode::Text(text.into())
    }

    pub fn create_element_with<I>(&self, name: impl Into<String>, children: I) -> XmlElement
    where
        I: IntoIterator<Item = XmlNode>,
    {
        let mut el = XmlElement::new(name);
        el.add_children(children);
        el
    }

    pub fn set_entry(&mut self, entry: XmlElement) {
        self.entry = Some(entry);
    }

    /// Serialize the document (`ixmlDocumenttoString`).
    pub fn to_xml_string(&self) -> String {
        let mut out = String::new();
        if let Some(root) = &self.entry {
            root.write_xml(&mut out);
        }
        out
    }
}

fn push_xml_escaped(out: &mut String, s: &str, in_attr: bool) {
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if in_attr => out.push_str("&quot;"),
            '\'' if in_attr => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
}

/// Media library event types handled in `medialibrary_event_callback`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum MlEventType {
    MediaAdded,
    MediaUpdated,
    MediaDeleted,
    ArtistAdded,
    ArtistUpdated,
    ArtistDeleted,
    AlbumAdded,
    AlbumUpdated,
    AlbumDeleted,
    PlaylistAdded,
    PlaylistUpdated,
    PlaylistDeleted,
    GenreAdded,
    GenreUpdated,
    GenreDeleted,
    Other(i32),
}

impl MlEventType {
    /// Returns `true` if this event mutates exposed hierarchy state and bumps `upnp_update_id`.
    pub const fn bumps_update_id(self) -> bool {
        !matches!(self, Self::Other(_))
    }
}

/// Media library context (`ml::MediaLibraryContext`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaLibraryContext {
    pub initialized: bool,
    pub share_private_media: bool,
}

/// CDS Object type (`cds::Object::Type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CdsObjectType {
    Item,
    Container,
}

/// Dynamic CDS object extra identifier (`cds::Object::ExtraIdData`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CdsExtraId {
    pub ml_id: i64,
    pub parent: String,
}

/// Pagination parameters for `BrowseDirectChildren` (`cds::Container::BrowseParams`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct BrowseParams {
    pub offset: u32,
    pub requested: u32,
}

/// Result counts returned by `browse_direct_children` (`cds::Container::BrowseStats`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct BrowseStats {
    pub result_count: usize,
    pub total_matches: usize,
}

/// Errors raised during CDS object ID parsing or browsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CdsError {
    InvalidArgument(String),
    ForbiddenAccess,
    UnknownObject,
}

impl fmt::Display for CdsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(msg) => write!(f, "invalid CDS object ID: {msg}"),
            Self::ForbiddenAccess => write!(f, "client tried to browse a private medialibrary element"),
            Self::UnknownObject => write!(f, "unknown CDS object"),
        }
    }
}

impl std::error::Error for CdsError {}

/// Parse a UPnP `BrowseFlag` string.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BrowseFlag {
    BrowseDirectChildren,
    BrowseMetadata,
}

impl BrowseFlag {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "BrowseDirectChildren" => Some(Self::BrowseDirectChildren),
            "BrowseMetadata" => Some(Self::BrowseMetadata),
            _ => None,
        }
    }
}

/// Trait representing a ContentDirectory Service object (`cds::Object` + `cds::Container`).
pub trait CdsObject: Send + Sync {
    fn object_type(&self) -> CdsObjectType;

    fn browse_metadata(
        &self,
        doc: &XmlDocument,
        extra_id: Option<&CdsExtraId>,
    ) -> Result<XmlElement, CdsError>;

    fn browse_direct_children(
        &self,
        didl_lite: &mut XmlElement,
        params: BrowseParams,
        extra_id: Option<&CdsExtraId>,
    ) -> Result<BrowseStats, CdsError>;
}

/// Parse a CDS object identifier of the form `"OBJ_ID"` or `"OBJ_ID:ML_ID"` or `"OBJ_ID:ML_ID(PARENT_ID)"`.
///
/// Mirrors `cds::parse_id` from `modules/control/upnp_server/cds/cds.hpp`.
pub fn parse_cds_id(id: &str) -> Result<(usize, Option<CdsExtraId>), CdsError> {
    if id.is_empty() {
        return Err(CdsError::InvalidArgument("empty object id".to_string()));
    }

    let Some((obj_str, rest)) = id.split_once(':') else {
        let obj_idx = id
            .parse::<usize>()
            .map_err(|_| CdsError::InvalidArgument(id.to_string()))?;
        return Ok((obj_idx, None));
    };

    let obj_idx = obj_str
        .parse::<usize>()
        .map_err(|_| CdsError::InvalidArgument(id.to_string()))?;

    if rest.is_empty() {
        return Err(CdsError::InvalidArgument(id.to_string()));
    }

    let (ml_str, parent) = if let Some(open_paren) = rest.find('(') {
        if !rest.ends_with(')') || open_paren == 0 {
            return Err(CdsError::InvalidArgument(id.to_string()));
        }
        let ml_part = &rest[..open_paren];
        let parent_part = &rest[open_paren + 1..rest.len() - 1];
        (ml_part, parent_part.to_string())
    } else {
        (rest, String::new())
    };

    let ml_id = ml_str
        .parse::<i64>()
        .map_err(|_| CdsError::InvalidArgument(id.to_string()))?;

    Ok((obj_idx, Some(CdsExtraId { ml_id, parent })))
}

/// Parse a decimal string matching `static_cast<uint32_t>(strtoul(s, nullptr, 10))`.
fn parse_u32_strtoul(raw: &str) -> u32 {
    let trimmed = raw.trim_start();
    let mut digits = String::new();
    for (idx, ch) in trimmed.char_indices() {
        if idx == 0 && ch == '+' {
            continue;
        }
        if ch.is_ascii_digit() {
            digits.push(ch);
        } else {
            break;
        }
    }
    if digits.is_empty() {
        0
    } else {
        digits.parse::<u64>().map_or(u32::MAX, |v| v as u32)
    }
}

/// Seek origin enum matching `FileHandler::SeekType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SeekType {
    Set = 0,
    Current = 1,
    End = 2,
}

impl SeekType {
    pub fn from_origin(origin: i32) -> Option<Self> {
        match origin {
            0 => Some(Self::Set),
            1 => Some(Self::Current),
            2 => Some(Self::End),
            _ => None,
        }
    }
}

/// Virtual file metadata (`UpnpFileInfo`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpnpFileInfo {
    pub os_cstr: Option<String>,
    pub is_readable: bool,
    pub is_directory: bool,
    pub file_length: i64,
    pub last_modified: i64,
    pub content_type: Option<String>,
}

/// Virtual HTTP file handler (`FileHandler`).
pub trait FileHandler: Send {
    fn get_info(&self, info: &mut UpnpFileInfo) -> bool;
    fn open(&mut self) -> bool;
    fn read(&mut self, buf: &mut [u8]) -> usize;
    fn seek(&mut self, seek_type: SeekType, offset: i64) -> bool;
}

/// URL-to-FileHandler resolver (`parse_url`).
pub type UrlParser = Box<dyn Fn(&str, &MediaLibraryContext) -> VlcResult<Box<dyn FileHandler>> + Send + Sync>;

/// Representation of a UPnP SOAP action request (`UpnpActionRequest`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpnpActionRequest {
    pub service_id: String,
    pub action_name: String,
    pub ctrl_pt_ip_addr: String,
    pub request_params: HashMap<String, String>,
    pub action_result: Vec<(String, String)>,
    pub err_code: i32,
}

impl UpnpActionRequest {
    pub fn new(
        service_id: impl Into<String>,
        action_name: impl Into<String>,
        ctrl_pt_ip_addr: impl Into<String>,
    ) -> Self {
        Self {
            service_id: service_id.into(),
            action_name: action_name.into(),
            ctrl_pt_ip_addr: ctrl_pt_ip_addr.into(),
            request_params: HashMap::new(),
            action_result: Vec::new(),
            err_code: UPNP_E_SUCCESS,
        }
    }

    pub fn set_param(&mut self, key: impl Into<String>, val: impl Into<String>) {
        self.request_params.insert(key.into(), val.into());
    }

    pub fn get_param(&self, key: &str) -> Option<&str> {
        self.request_params.get(key).map(|s| s.as_str())
    }

    /// Add a key-value pair to the action response (`UpnpAddToActionResponse`).
    pub fn add_to_response(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.action_result.push((key.into(), value.into()));
    }

    /// Retrieve an action response value by key.
    pub fn get_response(&self, key: &str) -> Option<&str> {
        self.action_result
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// UPnP callback event (`Upnp_EventType` + `UpnpEventPtr`).
#[derive(Debug)]
pub enum UpnpEvent<'a> {
    ControlActionRequest(&'a mut UpnpActionRequest),
    ControlGetVarRequest,
    EventSubscriptionRequest,
    Unhandled(i32),
}

/// Runtime host abstraction for libupnp webserver & root device lifecycle.
pub trait UpnpHost {
    fn generate_uuid(&mut self) -> String;
    fn enable_webserver(&mut self, enable: bool) -> Result<(), String>;
    fn server_ip_and_port(&self) -> (String, u16);
    fn root_dir(&self) -> String;
    fn server_url(&self) -> String;
    fn set_webserver_root_dir(&mut self, dir: &str) -> Result<(), String>;
    fn server_name(&self) -> String;
    fn package_version(&self) -> &str;
    fn register_root_device(&mut self, description_xml: &str) -> Result<i32, String>;
    fn unregister_root_device(&mut self, handle: i32);
    fn add_virtual_dir(&mut self, dir: &str);
    fn send_advertisement(&mut self, handle: i32, expire_secs: i32) -> Result<(), String>;
}

/// Diagnostic log entry emitted by the server module.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Internal module state corresponding to `intf_sys_t` in `upnp_server.cpp`.
pub struct IntfSys {
    pub p_ml: MediaLibraryContext,
    pub uuid: String,
    pub device_handle: Option<i32>,
    pub upnp_update_id: AtomicU32,
    pub obj_hierarchy: Vec<Box<dyn CdsObject>>,
    pub extra_verbose: bool,
    pub logs: std::sync::Mutex<Vec<LogEntry>>,
    pub url_parser: Option<UrlParser>,
}

impl IntfSys {
    pub fn new(
        ml: MediaLibraryContext,
        obj_hierarchy: Vec<Box<dyn CdsObject>>,
        extra_verbose: bool,
    ) -> Self {
        Self {
            p_ml: ml,
            uuid: String::new(),
            device_handle: None,
            upnp_update_id: AtomicU32::new(0),
            obj_hierarchy,
            extra_verbose,
            logs: std::sync::Mutex::new(Vec::new()),
            url_parser: None,
        }
    }

    fn log(&self, level: LogLevel, message: String) {
        if let Ok(mut logs) = self.logs.lock() {
            logs.push(LogEntry { level, message });
        }
    }
}

/// Handle `medialibrary_event_callback`.
///
/// Atomically increments `upnp_update_id` whenever media, artist, album,
/// playlist, or genre entries are added, updated, or deleted.
pub fn medialibrary_event_callback(sys: &IntfSys, event_type: MlEventType) {
    if event_type.bumps_update_id() {
        sys.upnp_update_id.fetch_add(1, Ordering::SeqCst);
    }
}

/// Handle a ContentDirectory `Browse` action (`cds_browse`).
pub fn cds_browse(request: &mut UpnpActionRequest, sys: &IntfSys) -> bool {
    let Some(object_id) = request.get_param("ObjectID").map(str::to_string) else {
        return false;
    };
    let Some(browse_flag_str) = request.get_param("BrowseFlag").map(str::to_string) else {
        return false;
    };
    let Some(starting_index_str) = request.get_param("StartingIndex").map(str::to_string) else {
        return false;
    };
    let Some(requested_count_str) = request.get_param("RequestedCount").map(str::to_string) else {
        return false;
    };

    let browse_params = BrowseParams {
        offset: parse_u32_strtoul(&starting_index_str),
        requested: parse_u32_strtoul(&requested_count_str),
    };

    let mut result = XmlDocument::new();
    let mut didl_lite = result.create_element("DIDL-Lite");
    didl_lite.set_attribute("xmlns", DIDL_LITE_XMLNS);
    didl_lite.set_attribute("xmlns:dc", DIDL_DC_XMLNS);
    didl_lite.set_attribute("xmlns:upnp", DIDL_UPNP_XMLNS);

    let (obj_idx, extra_id) = match parse_cds_id(&object_id) {
        Ok(parsed) => parsed,
        Err(_) => {
            request.err_code = UPNP_ACTION_ERR_INTERNAL;
            return false;
        }
    };

    let Some(obj) = sys.obj_hierarchy.get(obj_idx) else {
        request.err_code = UPNP_ACTION_ERR_NOT_FOUND;
        return false;
    };

    let mut str_nb_returned = String::new();
    let mut str_total_matches = String::new();

    match BrowseFlag::parse(&browse_flag_str) {
        Some(BrowseFlag::BrowseDirectChildren)
            if obj.object_type() == CdsObjectType::Container =>
        {
            match obj.browse_direct_children(&mut didl_lite, browse_params, extra_id.as_ref()) {
                Ok(stats) => {
                    str_nb_returned = stats.result_count.to_string();
                    str_total_matches = stats.total_matches.to_string();
                }
                Err(CdsError::ForbiddenAccess) => {
                    sys.log(
                        LogLevel::Warn,
                        "Client tried to browse a private medialibrary element.".to_string(),
                    );
                    request.err_code = UPNP_ACTION_ERR_NOT_FOUND;
                    return false;
                }
                Err(CdsError::UnknownObject) | Err(CdsError::InvalidArgument(_)) => {
                    request.err_code = UPNP_ACTION_ERR_NOT_FOUND;
                    return false;
                }
            }
        }
        Some(BrowseFlag::BrowseMetadata) => match obj.browse_metadata(&result, extra_id.as_ref()) {
            Ok(el) => {
                didl_lite.add_child_element(el);
                str_nb_returned = "1".to_string();
                str_total_matches = "1".to_string();
            }
            Err(CdsError::ForbiddenAccess) => {
                sys.log(
                    LogLevel::Warn,
                    "Client tried to browse a private medialibrary element.".to_string(),
                );
                request.err_code = UPNP_ACTION_ERR_NOT_FOUND;
                return false;
            }
            Err(CdsError::UnknownObject) | Err(CdsError::InvalidArgument(_)) => {
                request.err_code = UPNP_ACTION_ERR_NOT_FOUND;
                return false;
            }
        },
        _ => {}
    }

    result.set_entry(didl_lite);

    let response_str = result.to_xml_string();
    let str_update_id = sys.upnp_update_id.load(Ordering::SeqCst).to_string();

    request.add_to_response("Result", response_str.clone());
    request.add_to_response("NumberReturned", str_nb_returned);
    request.add_to_response("TotalMatches", str_total_matches);
    request.add_to_response("UpdateID", str_update_id);

    if sys.extra_verbose {
        sys.log(
            LogLevel::Debug,
            format!("Sending response to client: \n{response_str}"),
        );
    }

    true
}

/// Dispatch a UPnP control action request (`handle_action_request`).
pub fn handle_action_request(request: &mut UpnpActionRequest, sys: &IntfSys) {
    sys.log(
        LogLevel::Debug,
        format!(
            "Received action request \"{}\" for service \"{}\" from {}",
            request.action_name, request.service_id, request.ctrl_pt_ip_addr
        ),
    );

    let service_id = request.service_id.clone();
    let action_name = request.action_name.clone();

    if service_id == CMS_ID {
        match action_name.as_str() {
            "GetProtocolInfo" => {
                request.add_to_response("Source", "http-get:*:*:*");
                request.add_to_response("Sink", "");
            }
            "GetCurrentConnectionIDs" => {
                request.add_to_response("ConnectionIDs", "");
            }
            _ => {}
        }
    } else if service_id == CDS_ID {
        match action_name.as_str() {
            "Browse" => {
                if !cds_browse(request, sys) {
                    sys.log(
                        LogLevel::Error,
                        "Failed to respond to browse action request".to_string(),
                    );
                }
            }
            "GetSearchCapabilities" => {
                request.add_to_response("SearchCaps", "");
            }
            "GetSortCapabilities" => {
                request.add_to_response("SortCaps", "");
            }
            "GetSystemUpdateID" => {
                let update_id = sys.upnp_update_id.load(Ordering::SeqCst).to_string();
                request.add_to_response("Id", update_id);
            }
            _ => {}
        }
    } else if service_id == MS_REGISTRAR_ID {
        // Mockup of X_MS_MediaReceiverRegistrar to support Microsoft devices and clients.
        match action_name.as_str() {
            "IsAuthorized" | "IsValidated" => {
                request.add_to_response("Result", "1");
            }
            _ => {}
        }
    }
}

/// Main UPnP event callback (`Callback`).
pub fn upnp_callback(event: &mut UpnpEvent<'_>, sys: &IntfSys) -> i32 {
    match event {
        UpnpEvent::ControlActionRequest(rq) => {
            sys.log(LogLevel::Debug, "Action request".to_string());
            handle_action_request(rq, sys);
        }
        UpnpEvent::ControlGetVarRequest => {
            sys.log(LogLevel::Debug, "Var request".to_string());
        }
        UpnpEvent::EventSubscriptionRequest => {
            sys.log(LogLevel::Debug, "Sub request".to_string());
        }
        UpnpEvent::Unhandled(event_type) => {
            sys.log(LogLevel::Error, format!("Unhandled event: {event_type}"));
            return UPNP_E_INVALID_ACTION;
        }
    }
    UPNP_E_SUCCESS
}

/// HTTP virtual directory `GetInfo` callback (`getinfo_cb`).
pub fn getinfo_cb(
    url: &str,
    info: &mut UpnpFileInfo,
    sys: &IntfSys,
) -> Result<Box<dyn FileHandler>, i32> {
    let Some(user_agent) = info.os_cstr.clone() else {
        return Err(UPNP_E_BAD_REQUEST);
    };

    sys.log(
        LogLevel::Debug,
        format!("GetInfo callback on: \"{url}\" from: \"{user_agent}\""),
    );

    info.is_readable = true;
    info.is_directory = false;

    let Some(parser) = &sys.url_parser else {
        return Err(UPNP_E_FILE_NOT_FOUND);
    };

    let handler = match parser(url, &sys.p_ml) {
        Ok(h) => h,
        Err(_) => return Err(UPNP_E_FILE_NOT_FOUND),
    };

    handler.get_info(info);
    Ok(handler)
}

/// HTTP virtual directory `Open` callback (`open_cb`).
pub fn open_cb(
    url: &str,
    sys: &IntfSys,
    existing_handler: Option<Box<dyn FileHandler>>,
) -> Option<Box<dyn FileHandler>> {
    sys.log(LogLevel::Debug, format!("Opening: {url}"));

    let mut handler = match existing_handler {
        Some(h) => h,
        None => {
            let parser = sys.url_parser.as_ref()?;
            parser(url, &sys.p_ml).ok()?
        }
    };

    if !handler.open() {
        sys.log(LogLevel::Error, format!("Failed to open {url}"));
        return None;
    }

    Some(handler)
}

/// HTTP virtual directory `Read` callback (`read_cb`).
pub fn read_cb(handler: &mut dyn FileHandler, buf: &mut [u8], sys: &IntfSys) -> usize {
    let bytes_read = handler.read(buf);
    sys.log(
        LogLevel::Debug,
        format!(
            "http read callback, {}b requested {}b returned",
            buf.len(),
            bytes_read
        ),
    );
    bytes_read
}

/// HTTP virtual directory `Seek` callback (`seek_cb`).
pub fn seek_cb(handler: &mut dyn FileHandler, offset: i64, origin: i32, sys: &IntfSys) -> i32 {
    sys.log(
        LogLevel::Debug,
        format!("http seek callback offset: {offset} origin: {origin}"),
    );

    let Some(seek_type) = SeekType::from_origin(origin) else {
        return -1;
    };

    if handler.seek(seek_type, offset) {
        0
    } else {
        -1
    }
}

/// HTTP virtual directory `Close` callback (`close_cb`).
pub fn close_cb(handler: Box<dyn FileHandler>, sys: &IntfSys) -> i32 {
    sys.log(LogLevel::Debug, "http close callback".to_string());
    drop(handler);
    0
}

/// Build the UPnP MediaServer device description XML document (`make_server_identity`).
pub fn make_server_identity(
    uuid: &str,
    server_name: &str,
    server_url: &str,
    package_version: &str,
) -> XmlDocument {
    let mut doc = XmlDocument::new();

    let icon_elem = |doc: &XmlDocument, url: &str, width: &str, height: &str| -> XmlNode {
        XmlNode::Element(doc.create_element_with(
            "icon",
            [
                XmlNode::Element(
                    doc.create_element_with("mimetype", [doc.create_text_node("image/png")]),
                ),
                XmlNode::Element(doc.create_element_with("width", [doc.create_text_node(width)])),
                XmlNode::Element(doc.create_element_with("height", [doc.create_text_node(height)])),
                XmlNode::Element(doc.create_element_with("depth", [doc.create_text_node("8")])),
                XmlNode::Element(doc.create_element_with("url", [doc.create_text_node(url)])),
            ],
        ))
    };

    let service_elem = |doc: &XmlDocument, service: &str| -> XmlNode {
        let s_type = upnp_service_type(service);
        let s_id = upnp_service_id(service);
        let scpd_url = format!("/{service}.xml");
        let control_url = format!("/{service}/Control");
        let event_url = format!("/{service}/Event");
        XmlNode::Element(doc.create_element_with(
            "service",
            [
                XmlNode::Element(
                    doc.create_element_with("serviceType", [doc.create_text_node(s_type)]),
                ),
                XmlNode::Element(
                    doc.create_element_with("serviceId", [doc.create_text_node(s_id)]),
                ),
                XmlNode::Element(
                    doc.create_element_with("SCPDURL", [doc.create_text_node(scpd_url)]),
                ),
                XmlNode::Element(
                    doc.create_element_with("controlURL", [doc.create_text_node(control_url)]),
                ),
                XmlNode::Element(
                    doc.create_element_with("eventSubURL", [doc.create_text_node(event_url)]),
                ),
            ],
        ))
    };

    let uuid_attr = format!("uuid:{uuid}");

    let mut dlna_doc = doc.create_element_with("dlna:X_DLNADOC", [doc.create_text_node("DMS-1.50")]);
    dlna_doc.set_attribute("xmlns:dlna", "urn:schemas-dlna-org:device-1-0");

    let ms_registrar_service = XmlNode::Element(doc.create_element_with(
        "service",
        [
            XmlNode::Element(
                doc.create_element_with("serviceType", [doc.create_text_node(MS_REGISTRAR_TYPE)]),
            ),
            XmlNode::Element(
                doc.create_element_with("serviceId", [doc.create_text_node(MS_REGISTRAR_ID)]),
            ),
            XmlNode::Element(doc.create_element_with(
                "SCPDURL",
                [doc.create_text_node("/X_MS_MediaReceiverRegistrar.xml")],
            )),
            XmlNode::Element(doc.create_element_with(
                "controlURL",
                [doc.create_text_node("/X_MS_MediaReceiverRegistrar/Control")],
            )),
            XmlNode::Element(doc.create_element_with(
                "eventSubURL",
                [doc.create_text_node("/X_MS_MediaReceiverRegistrar/Event")],
            )),
        ],
    ));

    let device = doc.create_element_with(
        "device",
        [
            XmlNode::Element(dlna_doc),
            XmlNode::Element(doc.create_element_with(
                "deviceType",
                [doc.create_text_node("urn:schemas-upnp-org:device:MediaServer:1")],
            )),
            XmlNode::Element(
                doc.create_element_with("presentationUrl", [doc.create_text_node(server_url)]),
            ),
            XmlNode::Element(
                doc.create_element_with("friendlyName", [doc.create_text_node(server_name)]),
            ),
            XmlNode::Element(
                doc.create_element_with("manufacturer", [doc.create_text_node("VideoLAN")]),
            ),
            XmlNode::Element(doc.create_element_with(
                "manufacturerURL",
                [doc.create_text_node("https://videolan.org")],
            )),
            XmlNode::Element(doc.create_element_with(
                "modelDescription",
                [doc.create_text_node("VLC UPNP Media Server")],
            )),
            XmlNode::Element(doc.create_element_with("modelName", [doc.create_text_node("VLC")])),
            XmlNode::Element(
                doc.create_element_with("modelNumber", [doc.create_text_node(package_version)]),
            ),
            XmlNode::Element(doc.create_element_with(
                "modelURL",
                [doc.create_text_node("https://videolan.org/vlc/")],
            )),
            XmlNode::Element(doc.create_element_with("serialNumber", [doc.create_text_node("1")])),
            XmlNode::Element(doc.create_element_with("UDN", [doc.create_text_node(uuid_attr)])),
            XmlNode::Element(doc.create_element_with(
                "iconList",
                [
                    icon_elem(&doc, "/vlc.png", "32", "32"),
                    icon_elem(&doc, "/vlc512x512.png", "512", "512"),
                ],
            )),
            XmlNode::Element(doc.create_element_with(
                "serviceList",
                [
                    service_elem(&doc, "ConnectionManager"),
                    service_elem(&doc, "ContentDirectory"),
                    ms_registrar_service,
                ],
            )),
        ],
    );

    let mut root = doc.create_element_with(
        "root",
        [
            XmlNode::Element(doc.create_element_with(
                "specVersion",
                [
                    XmlNode::Element(doc.create_element_with("major", [doc.create_text_node("1")])),
                    XmlNode::Element(doc.create_element_with("minor", [doc.create_text_node("0")])),
                ],
            )),
            XmlNode::Element(device),
        ],
    );
    root.set_attribute("xmlns", "urn:schemas-upnp-org:device-1-0");

    doc.set_entry(root);
    doc
}

/// Initialize the UPnP webserver, virtual directories, root device registration,
/// and SSDP advertisement (`init_upnp`).
pub fn init_upnp(sys: &mut IntfSys, host: &mut dyn UpnpHost) -> bool {
    sys.uuid = host.generate_uuid();

    if let Err(err) = host.enable_webserver(true) {
        sys.log(
            LogLevel::Error,
            format!("Enabling libupnp webserver failed: {err}"),
        );
        return false;
    }

    let (ip, port) = host.server_ip_and_port();
    sys.log(
        LogLevel::Info,
        format!("Upnp server enabled on {ip}:{port}"),
    );

    let str_rootdir = host.root_dir();
    sys.log(
        LogLevel::Debug,
        format!("Webserver root dir set to: \"{str_rootdir}\""),
    );
    if let Err(err) = host.set_webserver_root_dir(&str_rootdir) {
        sys.log(
            LogLevel::Error,
            format!("Setting webserver root dir failed: {err}"),
        );
        let _ = host.enable_webserver(false);
        return false;
    }

    let server_name = host.server_name();
    let server_url = host.server_url();
    let package_version = host.package_version().to_string();
    let presentation_doc =
        make_server_identity(&sys.uuid, &server_name, &server_url, &package_version);
    let presentation_xml = presentation_doc.to_xml_string();

    if sys.extra_verbose {
        sys.log(LogLevel::Debug, presentation_xml.clone());
    }

    let device_handle = match host.register_root_device(&presentation_xml) {
        Ok(handle) => handle,
        Err(err) => {
            sys.log(LogLevel::Error, format!("Registration failed: {err}"));
            let _ = host.enable_webserver(false);
            return false;
        }
    };
    sys.device_handle = Some(device_handle);

    for dir in VIRTUAL_DIRS {
        host.add_virtual_dir(dir);
    }

    if let Err(err) = host.send_advertisement(device_handle, UPNP_ADVERTISEMENT_TTL_SECS) {
        sys.log(LogLevel::Debug, format!("Advertisement failed: {err}"));
        host.unregister_root_device(device_handle);
        sys.device_handle = None;
        let _ = host.enable_webserver(false);
        return false;
    }

    sys.upnp_update_id.store(0, Ordering::SeqCst);
    true
}

/// Namespace mirroring `namespace Server` in `upnp_server.cpp`.
pub mod server {
    use super::*;

    /// Open and initialize the UPnP server module (`Server::open`).
    pub fn open(
        ml: MediaLibraryContext,
        obj_hierarchy: Vec<Box<dyn CdsObject>>,
        extra_verbose: bool,
        host: &mut dyn UpnpHost,
    ) -> VlcResult<IntfSys> {
        if !ml.initialized {
            return Err(VlcError::Generic("Medialibrary not initialized".to_string()));
        }

        let mut sys = IntfSys::new(ml, obj_hierarchy, extra_verbose);
        if !init_upnp(&mut sys, host) {
            return Err(VlcError::Generic("Failed to initialize UPnP server".to_string()));
        }

        Ok(sys)
    }

    /// Shut down the UPnP server module (`Server::close`).
    pub fn close(mut sys: IntfSys, host: &mut dyn UpnpHost) {
        if let Some(handle) = sys.device_handle.take() {
            host.unregister_root_device(handle);
        }
        let _ = host.enable_webserver(false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockContainer {
        title: String,
        items: Vec<String>,
        private_only: bool,
    }

    impl CdsObject for MockContainer {
        fn object_type(&self) -> CdsObjectType {
            CdsObjectType::Container
        }

        fn browse_metadata(
            &self,
            doc: &XmlDocument,
            _extra_id: Option<&CdsExtraId>,
        ) -> Result<XmlElement, CdsError> {
            if self.private_only {
                return Err(CdsError::ForbiddenAccess);
            }
            let mut el = doc.create_element("container");
            el.set_attribute("id", "0");
            el.set_attribute("parentID", "-1");
            el.add_child_element(
                doc.create_element_with("dc:title", [doc.create_text_node(&self.title)]),
            );
            Ok(el)
        }

        fn browse_direct_children(
            &self,
            didl_lite: &mut XmlElement,
            params: BrowseParams,
            _extra_id: Option<&CdsExtraId>,
        ) -> Result<BrowseStats, CdsError> {
            if self.private_only {
                return Err(CdsError::ForbiddenAccess);
            }
            let start = params.offset as usize;
            let limit = if params.requested == 0 {
                self.items.len()
            } else {
                params.requested as usize
            };
            let mut count = 0usize;
            for (idx, name) in self.items.iter().enumerate().skip(start).take(limit) {
                let mut item = XmlElement::new("item");
                item.set_attribute("id", format!("0:{idx}"));
                item.set_attribute("parentID", "0");
                let mut title = XmlElement::new("dc:title");
                title.add_text(name);
                item.add_child_element(title);
                didl_lite.add_child_element(item);
                count += 1;
            }
            Ok(BrowseStats {
                result_count: count,
                total_matches: self.items.len(),
            })
        }
    }

    struct MockHost {
        webserver_enabled: bool,
        registered_xml: Option<String>,
        virtual_dirs: Vec<String>,
        advertised_ttl: Option<i32>,
        fail_advertisement: bool,
        unregistered_handles: Vec<i32>,
    }

    impl Default for MockHost {
        fn default() -> Self {
            Self {
                webserver_enabled: false,
                registered_xml: None,
                virtual_dirs: Vec::new(),
                advertised_ttl: None,
                fail_advertisement: false,
                unregistered_handles: Vec::new(),
            }
        }
    }

    impl UpnpHost for MockHost {
        fn generate_uuid(&mut self) -> String {
            "12345678-1234-5678-1234-567812345678".to_string()
        }

        fn enable_webserver(&mut self, enable: bool) -> Result<(), String> {
            self.webserver_enabled = enable;
            Ok(())
        }

        fn server_ip_and_port(&self) -> (String, u16) {
            ("192.168.1.10".to_string(), 8080)
        }

        fn root_dir(&self) -> String {
            "/usr/share/vlc/http".to_string()
        }

        fn server_url(&self) -> String {
            "http://192.168.1.10:8080".to_string()
        }

        fn set_webserver_root_dir(&mut self, _dir: &str) -> Result<(), String> {
            Ok(())
        }

        fn server_name(&self) -> String {
            SERVER_DEFAULT_NAME.to_string()
        }

        fn package_version(&self) -> &str {
            "4.0.0-dev"
        }

        fn register_root_device(&mut self, description_xml: &str) -> Result<i32, String> {
            self.registered_xml = Some(description_xml.to_string());
            Ok(42)
        }

        fn unregister_root_device(&mut self, handle: i32) {
            self.unregistered_handles.push(handle);
        }

        fn add_virtual_dir(&mut self, dir: &str) {
            self.virtual_dirs.push(dir.to_string());
        }

        fn send_advertisement(&mut self, _handle: i32, expire_secs: i32) -> Result<(), String> {
            if self.fail_advertisement {
                return Err("network down".to_string());
            }
            self.advertised_ttl = Some(expire_secs);
            Ok(())
        }
    }

    #[test]
    fn parse_cds_id_handles_plain_and_dynamic_ids() {
        assert_eq!(parse_cds_id("0"), Ok((0, None)));
        assert_eq!(
            parse_cds_id("3:42"),
            Ok((
                3,
                Some(CdsExtraId {
                    ml_id: 42,
                    parent: String::new()
                })
            ))
        );
        assert_eq!(
            parse_cds_id("5:99(2:10)"),
            Ok((
                5,
                Some(CdsExtraId {
                    ml_id: 99,
                    parent: "2:10".to_string()
                })
            ))
        );
        assert!(matches!(parse_cds_id(""), Err(CdsError::InvalidArgument(_))));
        assert!(matches!(
            parse_cds_id("bad"),
            Err(CdsError::InvalidArgument(_))
        ));
    }

    #[test]
    fn cds_browse_and_service_actions_produce_expected_responses() {
        let mut host = MockHost::default();
        let ml = MediaLibraryContext {
            initialized: true,
            share_private_media: false,
        };
        let hierarchy: Vec<Box<dyn CdsObject>> = vec![
            Box::new(MockContainer {
                title: "Root".to_string(),
                items: vec!["Track A".to_string(), "Track B".to_string()],
                private_only: false,
            }),
            Box::new(MockContainer {
                title: "Private".to_string(),
                items: Vec::new(),
                private_only: true,
            }),
        ];

        let sys = server::open(ml, hierarchy, false, &mut host).expect("server should open");
        assert!(host.webserver_enabled);
        assert_eq!(host.advertised_ttl, Some(UPNP_ADVERTISEMENT_TTL_SECS));
        assert_eq!(host.virtual_dirs, vec!["/media", "/thumbnail", "/subtitle"]);

        medialibrary_event_callback(&sys, MlEventType::MediaAdded);
        medialibrary_event_callback(&sys, MlEventType::Other(999));

        let mut browse_rq = UpnpActionRequest::new(CDS_ID, "Browse", "192.168.1.50");
        browse_rq.set_param("ObjectID", "0");
        browse_rq.set_param("BrowseFlag", "BrowseDirectChildren");
        browse_rq.set_param("StartingIndex", "0");
        browse_rq.set_param("RequestedCount", "1");

        let mut event = UpnpEvent::ControlActionRequest(&mut browse_rq);
        assert_eq!(upnp_callback(&mut event, &sys), UPNP_E_SUCCESS);
        assert_eq!(browse_rq.get_response("NumberReturned"), Some("1"));
        assert_eq!(browse_rq.get_response("TotalMatches"), Some("2"));
        assert_eq!(browse_rq.get_response("UpdateID"), Some("1"));
        let result_xml = browse_rq.get_response("Result").expect("Result present");
        assert!(result_xml.contains("Track A"));
        assert!(!result_xml.contains("Track B"));

        // Private object access yields 404.
        let mut private_rq = UpnpActionRequest::new(CDS_ID, "Browse", "192.168.1.50");
        private_rq.set_param("ObjectID", "1");
        private_rq.set_param("BrowseFlag", "BrowseMetadata");
        private_rq.set_param("StartingIndex", "0");
        private_rq.set_param("RequestedCount", "1");
        assert!(!cds_browse(&mut private_rq, &sys));
        assert_eq!(private_rq.err_code, UPNP_ACTION_ERR_NOT_FOUND);

        // ConnectionManager & Microsoft registrar mockups.
        let mut cms_rq = UpnpActionRequest::new(CMS_ID, "GetProtocolInfo", "192.168.1.50");
        handle_action_request(&mut cms_rq, &sys);
        assert_eq!(cms_rq.get_response("Source"), Some("http-get:*:*:*"));
        assert_eq!(cms_rq.get_response("Sink"), Some(""));

        let mut ms_rq = UpnpActionRequest::new(MS_REGISTRAR_ID, "IsAuthorized", "192.168.1.50");
        handle_action_request(&mut ms_rq, &sys);
        assert_eq!(ms_rq.get_response("Result"), Some("1"));

        server::close(sys, &mut host);
        assert!(!host.webserver_enabled);
        assert_eq!(host.unregistered_handles, vec![42]);
    }

    #[test]
    fn make_server_identity_contains_required_upnp_and_dlna_fields() {
        let doc = make_server_identity(
            "abc-uuid",
            "VLC Media Server",
            "http://127.0.0.1:8080",
            "4.0.0",
        );
        let xml = doc.to_xml_string();
        assert!(xml.contains("xmlns=\"urn:schemas-upnp-org:device-1-0\""));
        assert!(xml.contains("DMS-1.50"));
        assert!(xml.contains("<UDN>uuid:abc-uuid</UDN>"));
        assert!(xml.contains("<friendlyName>VLC Media Server</friendlyName>"));
        assert!(xml.contains(CDS_ID));
        assert!(xml.contains(CMS_ID));
        assert!(xml.contains(MS_REGISTRAR_ID));
    }

    #[test]
    fn open_rolls_back_when_advertisement_fails() {
        let mut host = MockHost {
            fail_advertisement: true,
            ..Default::default()
        };
        let ml = MediaLibraryContext {
            initialized: true,
            share_private_media: false,
        };
        let res = server::open(ml, Vec::new(), false, &mut host);
        assert!(res.is_err());
        assert!(!host.webserver_enabled);
        assert_eq!(host.unregistered_handles, vec![42]);
    }

    struct MockFileHandler {
        data: Vec<u8>,
        pos: usize,
        opened: bool,
    }

    impl FileHandler for MockFileHandler {
        fn get_info(&self, info: &mut UpnpFileInfo) -> bool {
            info.file_length = self.data.len() as i64;
            info.content_type = Some("audio/mpeg".to_string());
            true
        }

        fn open(&mut self) -> bool {
            self.opened = true;
            true
        }

        fn read(&mut self, buf: &mut [u8]) -> usize {
            if !self.opened || self.pos >= self.data.len() {
                return 0;
            }
            let n = buf.len().min(self.data.len() - self.pos);
            buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            n
        }

        fn seek(&mut self, seek_type: SeekType, offset: i64) -> bool {
            let target = match seek_type {
                SeekType::Set => offset,
                SeekType::Current => self.pos as i64 + offset,
                SeekType::End => self.data.len() as i64 + offset,
            };
            if target < 0 || target as usize > self.data.len() {
                return false;
            }
            self.pos = target as usize;
            true
        }
    }

    #[test]
    fn virtual_dir_callbacks_handle_getinfo_open_read_seek_close() {
        let ml = MediaLibraryContext {
            initialized: true,
            share_private_media: false,
        };
        let mut sys = IntfSys::new(ml, Vec::new(), false);
        sys.url_parser = Some(Box::new(|url, _ml| {
            if url == "/media/1" {
                Ok(Box::new(MockFileHandler {
                    data: b"HELLO_UPNP".to_vec(),
                    pos: 0,
                    opened: false,
                }))
            } else {
                Err(VlcError::NotFound(url.to_string()))
            }
        }));

        let mut missing_os = UpnpFileInfo::default();
        assert_eq!(
            getinfo_cb("/media/1", &mut missing_os, &sys).err(),
            Some(UPNP_E_BAD_REQUEST)
        );

        let mut info = UpnpFileInfo {
            os_cstr: Some("VLC-Client/1.0".to_string()),
            ..Default::default()
        };
        assert_eq!(
            getinfo_cb("/media/999", &mut info, &sys).err(),
            Some(UPNP_E_FILE_NOT_FOUND)
        );

        let handler = getinfo_cb("/media/1", &mut info, &sys).expect("getinfo succeeds");
        assert!(info.is_readable);
        assert!(!info.is_directory);
        assert_eq!(info.file_length, 10);

        let mut opened = open_cb("/media/1", &sys, Some(handler)).expect("open succeeds");
        assert_eq!(seek_cb(opened.as_mut(), 6, 0, &sys), 0);
        assert_eq!(seek_cb(opened.as_mut(), 0, 99, &sys), -1);

        let mut buf = [0u8; 4];
        let n = read_cb(opened.as_mut(), &mut buf, &sys);
        assert_eq!(n, 4);
        assert_eq!(&buf, b"UPNP");
        assert_eq!(close_cb(opened, &sys), 0);
    }
}
