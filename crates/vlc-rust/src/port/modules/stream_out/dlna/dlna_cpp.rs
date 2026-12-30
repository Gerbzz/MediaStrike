//! Pure-Rust port of `videolan/vlc` `modules/stream_out/dlna/dlna.cpp`.
//!
//! Upstream source: `modules/stream_out/dlna/dlna.cpp` (~908 LOC)
//! Copyright © 2018 VLC authors and VideoLAN
//! Authors: Shaleen Jain <shaleen@jain.sh>, William Ung <william1.ung@epitech.eu>
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Implements the DLNA/UPnP media renderer `sout` stream module:
//! - UPnP service discovery (`getServiceURL`) and SOAP action dispatch (`SendAction`)
//! - `ConnectionManager` (`GetProtocolInfo`, `PrepareForConnection`, `ConnectionComplete`)
//! - `AVTransport` (`SetAVTransportURI` with DIDL-Lite XML metadata, `Play`, `Stop`)
//! - DLNA protocolInfo formatting (`dlna_write_protocol_info`) and Sink CSV parsing
//! - Elementary stream capability matching, transcode/HTTP sout chain construction,
//!   and `add`/`send`/`flush`/`del`/`close`/`open` stream lifecycle.

use std::collections::HashMap;
use std::fmt::Write as _;

use crate::prelude::{
    CLOCK_FREQ, EsCategory, VLC_TICK_0, VlcError, VlcFourcc, VlcFrame, VlcRational, VlcResult,
    VlcTick, VlcValue,
};

pub const AV_TRANSPORT_SERVICE_TYPE: &str = "urn:schemas-upnp-org:service:AVTransport:1";
pub const CONNECTION_MANAGER_SERVICE_TYPE: &str =
    "urn:schemas-upnp-org:service:ConnectionManager:1";

pub const SOUT_CFG_PREFIX: &str = "sout-dlna-";
pub const RENDERER_CFG_PREFIX: &str = "sout-renderer-";

pub const SOUT_OPTIONS: &[&str] = &["ip", "port", "http-port", "video", "base_url", "url"];

pub const VLC_CODEC_NONE: VlcFourcc = VlcFourcc(0);
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_JPEG: VlcFourcc = VlcFourcc::from_bytes(*b"jpeg");

pub const CONVERSION_QUALITY_HIGH: i32 = 0;
pub const CONVERSION_QUALITY_MEDIUM: i32 = 1;
pub const CONVERSION_QUALITY_LOW: i32 = 2;
pub const CONVERSION_QUALITY_LOWCPU: i32 = 3;

/// DLNA.ORG_FLAGS bit constants (padded with 24 trailing hex zeros on wire).
pub const DLNA_ORG_FLAG_SENDER_PACED: u32 = 1 << 31;
pub const DLNA_ORG_FLAG_TIME_BASED_SEEK: u32 = 1 << 30;
pub const DLNA_ORG_FLAG_BYTE_BASED_SEEK: u32 = 1 << 29;
pub const DLNA_ORG_FLAG_PLAY_CONTAINER: u32 = 1 << 28;
pub const DLNA_ORG_FLAG_S0_INCREASE: u32 = 1 << 27;
pub const DLNA_ORG_FLAG_SN_INCREASE: u32 = 1 << 26;
pub const DLNA_ORG_FLAG_RTSP_PAUSE: u32 = 1 << 25;
pub const DLNA_ORG_FLAG_STREAMING_TRANSFER_MODE: u32 = 1 << 24;
pub const DLNA_ORG_FLAG_INTERACTIVE_TRANSFERT_MODE: u32 = 1 << 23;
pub const DLNA_ORG_FLAG_BACKGROUND_TRANSFERT_MODE: u32 = 1 << 22;
pub const DLNA_ORG_FLAG_CONNECTION_STALL: u32 = 1 << 21;
pub const DLNA_ORG_FLAG_DLNA_V15: u32 = 1 << 20;

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DlnaTransportProtocol {
    Unknown,
    #[default]
    Http,
    Rtp,
    Any,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum DlnaOrgConversion {
    #[default]
    None = 0,
    Transcoded = 1,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum DlnaOrgOperation {
    #[default]
    None = 0x00,
    Range = 0x01,
    TimeSeek = 0x10,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DlnaMediaClass {
    #[default]
    Unknown,
    Image,
    Audio,
    Av,
    Collection,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DlnaProfile {
    pub name: String,
    pub mux: String,
    pub mime: String,
    pub media: DlnaMediaClass,
    pub video_codec: VlcFourcc,
    pub audio_codec: VlcFourcc,
}

impl DlnaProfile {
    pub fn new(
        name: impl Into<String>,
        mux: impl Into<String>,
        mime: impl Into<String>,
        media: DlnaMediaClass,
        video_codec: VlcFourcc,
        audio_codec: VlcFourcc,
    ) -> Self {
        Self {
            name: name.into(),
            mux: mux.into(),
            mime: mime.into(),
            media,
            video_codec,
            audio_codec,
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ProtocolInfo {
    pub transport: DlnaTransportProtocol,
    pub ci: DlnaOrgConversion,
    pub profile: DlnaProfile,
}

impl ProtocolInfo {
    pub fn new(
        transport: DlnaTransportProtocol,
        ci: DlnaOrgConversion,
        profile: DlnaProfile,
    ) -> Self {
        Self {
            transport,
            ci,
            profile,
        }
    }
}

pub fn default_audio_profile() -> DlnaProfile {
    DlnaProfile::new(
        "AAC_ISO_320",
        "mp4stream",
        "audio/mp4",
        DlnaMediaClass::Audio,
        VLC_CODEC_NONE,
        VLC_CODEC_MP4A,
    )
}

pub fn default_video_profile() -> DlnaProfile {
    DlnaProfile::new(
        "AVC_MP4_MP_SD",
        "mp4stream",
        "video/mp4",
        DlnaMediaClass::Av,
        VLC_CODEC_H264,
        VLC_CODEC_MP4A,
    )
}

pub fn default_audio_protocol() -> ProtocolInfo {
    ProtocolInfo::new(
        DlnaTransportProtocol::Http,
        DlnaOrgConversion::Transcoded,
        default_audio_profile(),
    )
}

pub fn default_video_protocol() -> ProtocolInfo {
    ProtocolInfo::new(
        DlnaTransportProtocol::Http,
        DlnaOrgConversion::Transcoded,
        default_video_profile(),
    )
}

pub fn default_dlna_profile_list() -> Vec<DlnaProfile> {
    vec![
        default_audio_profile(),
        default_video_profile(),
        DlnaProfile::new(
            "*",
            "ogg",
            "application/ogg",
            DlnaMediaClass::Audio,
            VLC_CODEC_NONE,
            VLC_CODEC_VORBIS,
        ),
        DlnaProfile::new(
            "*",
            "ogg",
            "application/ogg",
            DlnaMediaClass::Audio,
            VLC_CODEC_NONE,
            VLC_CODEC_OPUS,
        ),
        DlnaProfile::new(
            "*",
            "ogg",
            "audio/x-vorbis",
            DlnaMediaClass::Audio,
            VLC_CODEC_NONE,
            VLC_CODEC_VORBIS,
        ),
        DlnaProfile::new(
            "*",
            "ogg",
            "audio/x-vorbis+ogg",
            DlnaMediaClass::Audio,
            VLC_CODEC_NONE,
            VLC_CODEC_VORBIS,
        ),
        DlnaProfile::new(
            "*",
            "ogg",
            "audio/ogg",
            DlnaMediaClass::Audio,
            VLC_CODEC_NONE,
            VLC_CODEC_OPUS,
        ),
        DlnaProfile::new(
            "*",
            "ogg",
            "audio/ogg",
            DlnaMediaClass::Audio,
            VLC_CODEC_NONE,
            VLC_CODEC_VORBIS,
        ),
        DlnaProfile::new(
            "AAC_ISO",
            "mp4stream",
            "audio/mp4",
            DlnaMediaClass::Audio,
            VLC_CODEC_NONE,
            VLC_CODEC_MP4A,
        ),
        DlnaProfile::new(
            "MP3",
            "ts",
            "audio/mpeg",
            DlnaMediaClass::Audio,
            VLC_CODEC_NONE,
            VLC_CODEC_MP3,
        ),
        DlnaProfile::new(
            "MP3",
            "ts",
            "audio/mpeg",
            DlnaMediaClass::Audio,
            VLC_CODEC_NONE,
            VLC_CODEC_MPGA,
        ),
        DlnaProfile::new(
            "MP3X",
            "ts",
            "audio/mpeg",
            DlnaMediaClass::Audio,
            VLC_CODEC_NONE,
            VLC_CODEC_MPGA,
        ),
        DlnaProfile::new(
            "MP3X",
            "ts",
            "audio/mpeg",
            DlnaMediaClass::Audio,
            VLC_CODEC_NONE,
            VLC_CODEC_MP3,
        ),
        DlnaProfile::new(
            "MPEG_TS_NA_ISO",
            "ts",
            "video/mpeg",
            DlnaMediaClass::Av,
            VLC_CODEC_MP2V,
            VLC_CODEC_A52,
        ),
        DlnaProfile::new(
            "MPEG_TS_NA_3DFC_ISO",
            "ts",
            "video/mpeg",
            DlnaMediaClass::Av,
            VLC_CODEC_MP2V,
            VLC_CODEC_A52,
        ),
    ]
}

/// Formats `protocolInfo` string with explicit DLNA flags and operations byte.
pub fn dlna_write_protocol_info_with_flags(
    info: &ProtocolInfo,
    flags: u32,
    op: DlnaOrgOperation,
) -> String {
    let mut protocol = String::new();
    if info.transport == DlnaTransportProtocol::Http {
        protocol.push_str("http-get:*:");
    }
    protocol.push_str(&info.profile.mime);
    protocol.push(':');

    if info.profile.name != "*" {
        let _ = write!(protocol, "DLNA.ORG_PN={};", info.profile.name);
    }

    let _ = write!(
        protocol,
        "DLNA.ORG_OP={:02x};DLNA.ORG_CI={};DLNA.ORG_FLAGS={:08x}{:024x}",
        op as u8, info.ci as u8, flags, 0u64
    );
    protocol
}

/// Formats `protocolInfo` string using standard DLNA v1.5 streaming flags and byte-range support.
pub fn dlna_write_protocol_info(info: &ProtocolInfo) -> String {
    let flags = DLNA_ORG_FLAG_STREAMING_TRANSFER_MODE
        | DLNA_ORG_FLAG_BACKGROUND_TRANSFERT_MODE
        | DLNA_ORG_FLAG_CONNECTION_STALL
        | DLNA_ORG_FLAG_DLNA_V15;
    dlna_write_protocol_info_with_flags(info, flags, DlnaOrgOperation::Range)
}

/// Splits `s` by `delim`, matching C++ `std::getline` semantics (omits a trailing empty element).
pub fn split(s: &str, delim: char) -> Vec<String> {
    if s.is_empty() {
        return Vec::new();
    }
    let mut elems: Vec<String> = s.split(delim).map(str::to_owned).collect();
    if s.ends_with(delim) {
        elems.pop();
    }
    elems
}

fn fourcc_to_string(fourcc: VlcFourcc) -> String {
    fourcc
        .to_bytes()
        .iter()
        .map(|&b| if b == 0 { ' ' } else { b as char })
        .collect()
}

/// Audio format metadata mirroring `audio_format_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub rate: u32,
    pub channels: u16,
    pub bitspersample: u16,
}

/// Video format metadata mirroring `video_format_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub frame_rate: VlcRational,
}

/// Elementary stream descriptor mirroring `es_format_t`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub audio: AudioFormat,
    pub video: VideoFormat,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SoutStreamIdSys {
    pub id: usize,
    pub fmt: EsFormat,
    pub es_id: String,
    pub sub_id: Option<usize>,
}

/// Configuration options parsed by `OpenSout`.
#[derive(Debug, Clone, PartialEq)]
pub struct SoutConfig {
    pub options: HashMap<String, VlcValue>,
}

impl Default for SoutConfig {
    fn default() -> Self {
        let mut options = HashMap::new();
        options.insert(format!("{SOUT_CFG_PREFIX}http-port"), VlcValue::Int(8010));
        options.insert(format!("{SOUT_CFG_PREFIX}video"), VlcValue::Bool(true));
        options.insert(
            format!("{RENDERER_CFG_PREFIX}show-perf-warning"),
            VlcValue::Int(1),
        );
        options.insert(
            format!("{SOUT_CFG_PREFIX}conversion-quality"),
            VlcValue::Int(CONVERSION_QUALITY_MEDIUM as i64),
        );
        Self { options }
    }
}

impl SoutConfig {
    pub fn get_int(&self, key: &str) -> Option<i64> {
        match self.options.get(key) {
            Some(VlcValue::Int(v)) => Some(*v),
            _ => None,
        }
    }

    pub fn get_bool(&self, key: &str) -> bool {
        matches!(self.options.get(key), Some(VlcValue::Bool(true)))
    }

    pub fn get_non_empty_string(&self, key: &str) -> Option<String> {
        match self.options.get(key) {
            Some(VlcValue::String(s)) if !s.is_empty() => Some(s.clone()),
            _ => None,
        }
    }
}

/// Abstraction over libupnp / IXML operations used by `MediaRenderer`.
pub trait UpnpTransport {
    fn server_ip_address(&self) -> Option<String>;
    fn download_xml_doc(&mut self, url: &str) -> VlcResult<String>;
    fn resolve_url(&self, base_url: &str, rel_url: &str) -> VlcResult<String>;
    fn send_action(
        &mut self,
        control_url: &str,
        service_type: &str,
        action_name: &str,
        arguments: &[(&str, &str)],
    ) -> VlcResult<String>;
}

/// Abstraction over VLC's downstream `sout` chain and runtime utilities.
pub trait SoutChainBackend {
    fn new_chain(&mut self, sout: &str) -> VlcResult<()>;
    fn delete_chain(&mut self);
    fn add_stream(&mut self, fmt: &EsFormat, es_id: &str) -> Option<usize>;
    fn del_stream(&mut self, sub_id: usize);
    fn send_packet(&mut self, sub_id: usize, frame: VlcFrame) -> VlcResult<()>;
    fn flush_stream(&mut self, sub_id: usize);
    fn get_vcodec_option(
        &self,
        codecs: &[VlcFourcc],
        out_codec: &mut VlcFourcc,
        video: &VideoFormat,
        quality: i32,
    ) -> VlcResult<String>;
    /// Returns `0` for Cancel, `1` for OK, `2` for OK & don't warn again.
    fn show_perf_warning(&mut self) -> i32;
    fn config_put_int(&mut self, key: &str, val: i64);
    fn now_tick(&self) -> VlcTick;
    fn mrand48(&mut self) -> u64;
}

/// Extracts all inner XML fragments for elements matching `<tag ...>...</tag>`.
pub fn xml_get_elements_by_tag_name(xml: &str, tag: &str) -> Vec<String> {
    let mut results = Vec::new();
    let open_prefix = format!("<{tag}");
    let close_tag = format!("</{tag}>");
    let mut search_from = 0;

    while let Some(rel_start) = xml[search_from..].find(&open_prefix) {
        let tag_start = search_from + rel_start;
        let after_name_idx = tag_start + open_prefix.len();
        let next_byte = xml.as_bytes().get(after_name_idx).copied();
        if !matches!(next_byte, Some(b'>') | Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r') | Some(b'/')) {
            search_from = after_name_idx;
            continue;
        }
        let Some(rel_gt) = xml[after_name_idx..].find('>') else {
            break;
        };
        let gt_idx = after_name_idx + rel_gt;
        if xml.as_bytes()[gt_idx - 1] == b'/' {
            results.push(String::new());
            search_from = gt_idx + 1;
            continue;
        }
        let content_start = gt_idx + 1;
        let Some(rel_end) = xml[content_start..].find(&close_tag) else {
            break;
        };
        let content_end = content_start + rel_end;
        results.push(xml[content_start..content_end].to_string());
        search_from = content_end + close_tag.len();
    }

    results
}

/// Extracts the trimmed text value of the first `<tag>...</tag>` child element.
pub fn xml_get_child_element_value(xml: &str, tag: &str) -> Option<String> {
    xml_get_elements_by_tag_name(xml, tag)
        .into_iter()
        .next()
        .map(|s| s.trim().to_string())
}

/// Resolves a UPnP relative control URL against a base URL.
pub fn default_resolve_url(base_url: &str, rel_url: &str) -> String {
    if rel_url.starts_with("http://") || rel_url.starts_with("https://") {
        return rel_url.to_string();
    }
    let base = base_url.trim_end_matches('/');
    if rel_url.starts_with('/') {
        if let Some(scheme_end) = base.find("://") {
            let after_scheme = &base[scheme_end + 3..];
            if let Some(path_pos) = after_scheme.find('/') {
                let origin = &base[..scheme_end + 3 + path_pos];
                return format!("{origin}{rel_url}");
            }
        }
        format!("{base}{rel_url}")
    } else {
        format!("{base}/{rel_url}")
    }
}

/// UPnP MediaRenderer client corresponding to `DLNA::MediaRenderer`.
#[derive(Debug, Clone)]
pub struct MediaRenderer {
    pub base_url: String,
    pub device_url: String,
    pub connection_id: String,
    pub av_transport_id: String,
    pub rcs_id: String,
    pub supported_profiles: Vec<DlnaProfile>,
}

impl MediaRenderer {
    pub fn new(base_url: impl Into<String>, device_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            device_url: device_url.into(),
            connection_id: "0".to_string(),
            av_transport_id: "0".to_string(),
            rcs_id: "0".to_string(),
            supported_profiles: default_dlna_profile_list(),
        }
    }

    pub fn get_service_url<U: UpnpTransport>(
        &self,
        upnp: &mut U,
        service_type_filter: &str,
        service_field: &str,
    ) -> Option<String> {
        let description_doc = upnp.download_xml_doc(&self.device_url).ok()?;
        let devices = xml_get_elements_by_tag_name(&description_doc, "device");
        for device_xml in devices {
            let services = xml_get_elements_by_tag_name(&device_xml, "service");
            for service_xml in services {
                let Some(service_type) = xml_get_child_element_value(&service_xml, "serviceType")
                else {
                    continue;
                };
                if !service_type.contains(service_type_filter) {
                    continue;
                }
                let Some(control_url) = xml_get_child_element_value(&service_xml, service_field)
                else {
                    continue;
                };
                if let Ok(resolved) = upnp.resolve_url(&self.base_url, &control_url) {
                    return Some(resolved);
                }
                return None;
            }
        }
        None
    }

    pub fn send_action<U: UpnpTransport>(
        &self,
        upnp: &mut U,
        action_name: &str,
        service_type: &str,
        arguments: &[(&str, &str)],
    ) -> VlcResult<String> {
        let control_url = self
            .get_service_url(upnp, service_type, "controlURL")
            .ok_or_else(|| {
                VlcError::NotFound(format!("controlURL not found for service {service_type}"))
            })?;
        upnp.send_action(&control_url, service_type, action_name, arguments)
    }

    pub fn play<U: UpnpTransport>(&self, upnp: &mut U, speed: &str) -> VlcResult<()> {
        let args = [
            ("InstanceID", self.av_transport_id.as_str()),
            ("Speed", speed),
        ];
        self.send_action(upnp, "Play", AV_TRANSPORT_SERVICE_TYPE, &args)?;
        Ok(())
    }

    pub fn stop<U: UpnpTransport>(&self, upnp: &mut U) -> VlcResult<()> {
        let args = [("InstanceID", self.av_transport_id.as_str())];
        self.send_action(upnp, "Stop", AV_TRANSPORT_SERVICE_TYPE, &args)?;
        Ok(())
    }

    pub fn get_protocol_info<U: UpnpTransport>(&self, upnp: &mut U) -> Vec<ProtocolInfo> {
        let mut supported_protocols = Vec::new();
        let Ok(response) = self.send_action(
            upnp,
            "GetProtocolInfo",
            CONNECTION_MANAGER_SERVICE_TYPE,
            &[],
        ) else {
            return supported_protocols;
        };

        let protocol_csv = xml_get_child_element_value(&response, "Sink").unwrap_or_default();
        let protocols = split(&protocol_csv, ',');

        for protocol in protocols {
            let protocol_info = split(&protocol, ':');
            if protocol_info.len() == 4 && protocol_info[0] == "http-get" {
                let additional = &protocol_info[3];
                let tag = "DLNA.ORG_PN=";
                let profile_name = if additional == "*" {
                    "*".to_string()
                } else if let Some(index) = additional.find(tag) {
                    let after_eq = &additional[index + tag.len()..];
                    match after_eq.find(';') {
                        Some(end) => after_eq[..end].to_string(),
                        None => after_eq.to_string(),
                    }
                } else {
                    String::new()
                };

                for profile in &self.supported_profiles {
                    if protocol_info[2] == profile.mime
                        && (profile_name == profile.name || profile_name == "*")
                    {
                        supported_protocols.push(ProtocolInfo {
                            transport: DlnaTransportProtocol::Http,
                            ci: DlnaOrgConversion::None,
                            profile: profile.clone(),
                        });
                    }
                }
            }
        }

        supported_protocols
    }

    pub fn prepare_for_connection<U: UpnpTransport>(
        &mut self,
        upnp: &mut U,
        protocol_str: &str,
    ) -> VlcResult<()> {
        let args = [
            ("PeerConnectionID", "-1"),
            ("PeerConnectionManager", ""),
            ("Direction", "Input"),
            ("RemoteProtocolInfo", protocol_str),
        ];
        let response =
            self.send_action(upnp, "PrepareForConnection", CONNECTION_MANAGER_SERVICE_TYPE, &args)?;

        if let Some(conn_id) = xml_get_child_element_value(&response, "ConnectionID") {
            self.connection_id = conn_id;
        }
        if let Some(av_id) = xml_get_child_element_value(&response, "AVTransportID") {
            self.av_transport_id = av_id;
        }
        if let Some(rcs_id) = xml_get_child_element_value(&response, "RcsID") {
            self.rcs_id = rcs_id;
        }
        Ok(())
    }

    pub fn connection_complete<U: UpnpTransport>(&self, upnp: &mut U) -> VlcResult<()> {
        let args = [("ConnectionID", self.connection_id.as_str())];
        self.send_action(
            upnp,
            "ConnectionComplete",
            CONNECTION_MANAGER_SERVICE_TYPE,
            &args,
        )?;
        Ok(())
    }

    pub fn build_didl_metadata(uri: &str, proto: &ProtocolInfo) -> String {
        let is_audio = proto.profile.media == DlnaMediaClass::Audio;
        let title = if is_audio { "Audio" } else { "Video" };
        let upnp_class = if is_audio {
            "object.item.audioItem"
        } else {
            "object.item.videoItem"
        };
        let dlna_protocol = dlna_write_protocol_info(proto);

        format!(
            "<DIDL-Lite \
             xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
             xmlns=\"urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/\" \
             xmlns:upnp=\"urn:schemas-upnp-org:metadata-1-0/upnp/\" \
             xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">\
             <item id=\"f-0\" parentID=\"0\" restricted=\"0\">\
             <dc:title>{title}</dc:title>\
             <upnp:class>{upnp_class}</upnp:class>\
             <res protocolInfo=\"{dlna_protocol}\">{uri}</res>\
             </item>\
             </DIDL-Lite>"
        )
    }

    pub fn set_av_transport_uri<U: UpnpTransport>(
        &self,
        upnp: &mut U,
        uri: &str,
        proto: &ProtocolInfo,
    ) -> VlcResult<()> {
        let meta_data = Self::build_didl_metadata(uri, proto);
        let args = [
            ("InstanceID", self.av_transport_id.as_str()),
            ("CurrentURI", uri),
            ("CurrentURIMetaData", meta_data.as_str()),
        ];
        self.send_action(upnp, "SetAVTransportURI", AV_TRANSPORT_SERVICE_TYPE, &args)?;
        Ok(())
    }
}

/// Stream output state corresponding to `DLNA::sout_stream_sys_t`.
#[derive(Debug, Clone)]
pub struct SoutStreamSys {
    pub renderer: MediaRenderer,
    pub config: SoutConfig,
    pub chain_active: bool,
    pub es_changed: bool,
    pub supports_video: bool,
    pub perf_warning_shown: bool,
    pub venc_opt_idx: i32,
    pub http_port: i32,
    pub next_stream_id: usize,
    pub streams: Vec<SoutStreamIdSys>,
    pub out_stream_ids: Vec<usize>,
    pub device_protocols: Vec<ProtocolInfo>,
}

impl SoutStreamSys {
    pub fn new(renderer: MediaRenderer, http_port: i32, supports_video: bool) -> Self {
        Self {
            renderer,
            config: SoutConfig::default(),
            chain_active: false,
            es_changed: true,
            supports_video,
            perf_warning_shown: false,
            venc_opt_idx: -1,
            http_port,
            next_stream_id: 1,
            streams: Vec::new(),
            out_stream_ids: Vec::new(),
            device_protocols: Vec::new(),
        }
    }

    pub fn can_decode_audio(&self, audio_codec: VlcFourcc) -> Option<ProtocolInfo> {
        self.device_protocols
            .iter()
            .find(|p| p.profile.media == DlnaMediaClass::Audio && p.profile.audio_codec == audio_codec)
            .cloned()
    }

    pub fn can_decode_video(
        &self,
        audio_codec: VlcFourcc,
        video_codec: VlcFourcc,
    ) -> Option<ProtocolInfo> {
        self.device_protocols
            .iter()
            .find(|p| {
                p.profile.media == DlnaMediaClass::Av
                    && p.profile.audio_codec == audio_codec
                    && p.profile.video_codec == video_codec
            })
            .cloned()
    }

    pub fn get_acodec_option(
        &self,
        codec_audio: VlcFourcc,
        _aud: &AudioFormat,
        _quality: i32,
    ) -> String {
        let fourcc = fourcc_to_string(codec_audio);
        format!("acodec={fourcc},aenc=avcodec{{codec=aac}},")
    }

    pub fn start_sout_chain<B: SoutChainBackend>(
        &mut self,
        backend: &mut B,
        new_stream_ids: Vec<usize>,
        sout: &str,
    ) -> bool {
        self.stop_sout_chain(backend);
        self.out_stream_ids = new_stream_ids;

        if backend.new_chain(sout).is_err() {
            self.out_stream_ids.clear();
            return false;
        }
        self.chain_active = true;

        let mut retained = Vec::with_capacity(self.out_stream_ids.len());
        for stream_id in self.out_stream_ids.drain(..) {
            if let Some(stream) = self.streams.iter_mut().find(|s| s.id == stream_id) {
                if let Some(sub_id) = backend.add_stream(&stream.fmt, &stream.es_id) {
                    stream.sub_id = Some(sub_id);
                    retained.push(stream_id);
                } else {
                    stream.sub_id = None;
                }
            }
        }
        self.out_stream_ids = retained;

        if self.out_stream_ids.is_empty() {
            self.stop_sout_chain(backend);
            return false;
        }

        true
    }

    pub fn stop_sout_chain<B: SoutChainBackend>(&mut self, backend: &mut B) {
        for &stream_id in &self.out_stream_ids {
            if let Some(stream) = self.streams.iter_mut().find(|s| s.id == stream_id) {
                if let Some(sub_id) = stream.sub_id.take() {
                    backend.del_stream(sub_id);
                }
            }
        }
        self.out_stream_ids.clear();
        if self.chain_active {
            backend.delete_chain();
            self.chain_active = false;
        }
    }

    pub fn get_sub_id<U: UpnpTransport, B: SoutChainBackend>(
        &mut self,
        upnp: &mut U,
        backend: &mut B,
        id: usize,
        update: bool,
    ) -> Option<usize> {
        if update && self.update_output(upnp, backend).is_err() {
            return None;
        }
        if !self.out_stream_ids.contains(&id) {
            return None;
        }
        self.streams
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| s.sub_id)
    }

    pub fn update_output<U: UpnpTransport, B: SoutChainBackend>(
        &mut self,
        upnp: &mut U,
        backend: &mut B,
    ) -> VlcResult<()> {
        if !self.es_changed {
            return Ok(());
        }
        self.es_changed = false;

        let mut can_remux = true;
        let mut codec_video = VLC_CODEC_NONE;
        let mut codec_audio = VLC_CODEC_NONE;
        let mut original_audio: Option<EsFormat> = None;
        let mut original_video: Option<EsFormat> = None;
        let mut new_stream_ids = Vec::new();

        for stream in &self.streams {
            if stream.fmt.cat == EsCategory::Audio {
                original_audio = Some(stream.fmt.clone());
                new_stream_ids.push(stream.id);
            } else if self.supports_video && stream.fmt.cat == EsCategory::Video {
                original_video = Some(stream.fmt.clone());
                new_stream_ids.push(stream.id);
            }
        }

        if new_stream_ids.is_empty() {
            return Ok(());
        }

        let stream_protocol = match (&original_video, &original_audio) {
            (None, Some(aud)) => {
                if let Some(proto) = self.can_decode_audio(aud.codec) {
                    codec_audio = aud.codec;
                    proto
                } else {
                    can_remux = false;
                    default_audio_protocol()
                }
            }
            (Some(vid), None) => {
                if let Some(proto) = self.can_decode_video(VLC_CODEC_NONE, vid.codec) {
                    codec_video = vid.codec;
                    proto
                } else {
                    can_remux = false;
                    default_video_protocol()
                }
            }
            (Some(vid), Some(aud)) => {
                if let Some(proto) = self.can_decode_video(aud.codec, vid.codec) {
                    codec_audio = aud.codec;
                    codec_video = vid.codec;
                    proto
                } else {
                    can_remux = false;
                    let proto = default_video_protocol();
                    if proto.profile.audio_codec == aud.codec {
                        codec_audio = aud.codec;
                    }
                    if proto.profile.video_codec == vid.codec {
                        codec_video = vid.codec;
                    }
                    proto
                }
            }
            (None, None) => return Ok(()),
        };

        let mut ssout = String::new();
        if !can_remux {
            let show_warn = self
                .config
                .get_int(&format!("{RENDERER_CFG_PREFIX}show-perf-warning"))
                .unwrap_or(1);
            if !self.perf_warning_shown
                && codec_video == VLC_CODEC_NONE
                && original_video.is_some()
                && show_warn != 0
            {
                let res = backend.show_perf_warning();
                self.perf_warning_shown = true;
                if res <= 0 {
                    return Err(VlcError::Generic("transcoding cancelled by user".into()));
                }
                if res == 2 {
                    let key = format!("{RENDERER_CFG_PREFIX}show-perf-warning");
                    self.config.options.insert(key.clone(), VlcValue::Int(0));
                    backend.config_put_int(&key, 0);
                }
            }

            let quality = self
                .config
                .get_int(&format!("{SOUT_CFG_PREFIX}conversion-quality"))
                .unwrap_or(CONVERSION_QUALITY_MEDIUM as i64) as i32;

            ssout.push_str("transcode{");
            if codec_audio == VLC_CODEC_NONE {
                if let Some(aud) = &original_audio {
                    codec_audio = stream_protocol.profile.audio_codec;
                    ssout.push_str(&self.get_acodec_option(codec_audio, &aud.audio, quality));
                }
            }
            if codec_video == VLC_CODEC_NONE {
                if let Some(vid) = &original_video {
                    codec_video = stream_protocol.profile.video_codec;
                    let vopt = backend.get_vcodec_option(
                        &[codec_video],
                        &mut codec_video,
                        &vid.video,
                        quality,
                    )?;
                    ssout.push_str(&vopt);
                }
            }
            ssout.push_str("}:");
        }

        let tick = backend.now_tick().max(VLC_TICK_0);
        let rand_id = backend.mrand48();
        let root_url = format!("/dlna/{tick}/{rand_id}/stream");

        let _ = write!(
            ssout,
            "http{{dst=:{}{},mux={},access=http{{mime={}}}}}",
            self.http_port, root_url, stream_protocol.profile.mux, stream_protocol.profile.mime
        );

        let ip = upnp
            .server_ip_address()
            .ok_or_else(|| VlcError::Generic("could not get the local ip address".into()))?;
        let uri = format!("http://{ip}:{}{root_url}", self.http_port);

        if !self.start_sout_chain(backend, new_stream_ids, &ssout) {
            return Err(VlcError::Generic("could not start sout chain".into()));
        }

        let proto_str = dlna_write_protocol_info(&stream_protocol);
        self.renderer.prepare_for_connection(upnp, &proto_str)?;
        let _ = self.renderer.stop(upnp);
        self.renderer
            .set_av_transport_uri(upnp, &uri, &stream_protocol)?;
        self.renderer.play(upnp, "1")?;

        Ok(())
    }

    /// Mirrors `Add(sout_stream_t *, const es_format_t *, const char *)`.
    pub fn add(&mut self, fmt: EsFormat, es_id: impl Into<String>) -> Option<usize> {
        if !self.supports_video && fmt.cat != EsCategory::Audio {
            return None;
        }
        let id = self.next_stream_id;
        self.next_stream_id += 1;
        self.streams.push(SoutStreamIdSys {
            id,
            fmt,
            es_id: es_id.into(),
            sub_id: None,
        });
        self.es_changed = true;
        Some(id)
    }

    /// Mirrors `Send(sout_stream_t *, void *, block_t *)`.
    pub fn send<U: UpnpTransport, B: SoutChainBackend>(
        &mut self,
        upnp: &mut U,
        backend: &mut B,
        id: usize,
        frame: VlcFrame,
    ) -> VlcResult<()> {
        let Some(sub_id) = self.get_sub_id(upnp, backend, id, true) else {
            return Err(VlcError::Generic("unknown stream ID".into()));
        };
        backend.send_packet(sub_id, frame)
    }

    /// Mirrors `Flush(sout_stream_t *, void *)`.
    pub fn flush<U: UpnpTransport, B: SoutChainBackend>(
        &mut self,
        upnp: &mut U,
        backend: &mut B,
        id: usize,
    ) {
        let Some(sub_id) = self.get_sub_id(upnp, backend, id, false) else {
            return;
        };
        backend.flush_stream(sub_id);
        self.stop_sout_chain(backend);
        self.es_changed = true;
    }

    /// Mirrors `Del(sout_stream_t *, void *)`.
    pub fn del<U: UpnpTransport, B: SoutChainBackend>(
        &mut self,
        upnp: &mut U,
        backend: &mut B,
        id: usize,
    ) {
        if let Some(pos) = self.streams.iter().position(|s| s.id == id) {
            let sub_id = self.streams[pos].sub_id;
            if let Some(sid) = sub_id {
                backend.del_stream(sid);
                if let Some(out_pos) = self.out_stream_ids.iter().position(|&oid| oid == id) {
                    self.out_stream_ids.remove(out_pos);
                }
            }
            self.streams.remove(pos);
        }

        if self.out_stream_ids.is_empty() {
            self.stop_sout_chain(backend);
            let _ = self.renderer.stop(upnp);
        }
    }

    /// Mirrors `CloseSout(sout_stream_t *)`.
    pub fn close<U: UpnpTransport, B: SoutChainBackend>(
        &mut self,
        upnp: &mut U,
        backend: &mut B,
    ) {
        self.stop_sout_chain(backend);
        let _ = self.renderer.connection_complete(upnp);
    }
}

/// Mirrors `OpenSout(vlc_object_t *)`.
pub fn open_sout<U: UpnpTransport>(
    config: SoutConfig,
    upnp: &mut U,
) -> VlcResult<SoutStreamSys> {
    let http_port = config
        .get_int(&format!("{SOUT_CFG_PREFIX}http-port"))
        .unwrap_or(8010) as i32;
    let supports_video = config.get_bool(&format!("{SOUT_CFG_PREFIX}video"));
    let base_url = config
        .get_non_empty_string(&format!("{SOUT_CFG_PREFIX}base_url"))
        .unwrap_or_default();
    let device_url = config
        .get_non_empty_string(&format!("{SOUT_CFG_PREFIX}url"))
        .ok_or_else(|| VlcError::InvalidArg("missing Url".into()))?;

    let renderer = MediaRenderer::new(base_url, device_url);
    let device_protocols = renderer.get_protocol_info(upnp);

    let mut sys = SoutStreamSys::new(renderer, http_port, supports_video);
    sys.config = config;
    sys.device_protocols = device_protocols;
    Ok(sys)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockUpnp {
        device_xml: String,
        sink_csv: String,
        actions: Vec<(String, String, Vec<(String, String)>)>,
    }

    impl MockUpnp {
        fn new(sink_csv: &str) -> Self {
            let device_xml = r#"<root><device>
                <serviceList>
                    <service>
                        <serviceType>urn:schemas-upnp-org:service:ConnectionManager:1</serviceType>
                        <controlURL>/upnp/control/ConnectionManager1</controlURL>
                    </service>
                    <service>
                        <serviceType>urn:schemas-upnp-org:service:AVTransport:1</serviceType>
                        <controlURL>/upnp/control/AVTransport1</controlURL>
                    </service>
                </serviceList>
            </device></root>"#
                .to_string();
            Self {
                device_xml,
                sink_csv: sink_csv.to_string(),
                actions: Vec::new(),
            }
        }
    }

    impl UpnpTransport for MockUpnp {
        fn server_ip_address(&self) -> Option<String> {
            Some("192.168.1.42".to_string())
        }

        fn download_xml_doc(&mut self, _url: &str) -> VlcResult<String> {
            Ok(self.device_xml.clone())
        }

        fn resolve_url(&self, base_url: &str, rel_url: &str) -> VlcResult<String> {
            Ok(default_resolve_url(base_url, rel_url))
        }

        fn send_action(
            &mut self,
            control_url: &str,
            _service_type: &str,
            action_name: &str,
            arguments: &[(&str, &str)],
        ) -> VlcResult<String> {
            let owned_args = arguments
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect();
            self.actions
                .push((control_url.to_string(), action_name.to_string(), owned_args));

            match action_name {
                "GetProtocolInfo" => Ok(format!(
                    "<GetProtocolInfoResponse><Sink>{}</Sink></GetProtocolInfoResponse>",
                    self.sink_csv
                )),
                "PrepareForConnection" => Ok(
                    "<PrepareForConnectionResponse><ConnectionID>7</ConnectionID><AVTransportID>3</AVTransportID><RcsID>2</RcsID></PrepareForConnectionResponse>"
                        .to_string(),
                ),
                _ => Ok(format!("<{action_name}Response/>")),
            }
        }
    }

    struct MockBackend {
        chains: Vec<String>,
        deleted_chains: usize,
        next_sub_id: usize,
        sent_packets: Vec<(usize, Vec<u8>)>,
        flushed: Vec<usize>,
        deleted_streams: Vec<usize>,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                chains: Vec::new(),
                deleted_chains: 0,
                next_sub_id: 100,
                sent_packets: Vec::new(),
                flushed: Vec::new(),
                deleted_streams: Vec::new(),
            }
        }
    }

    impl SoutChainBackend for MockBackend {
        fn new_chain(&mut self, sout: &str) -> VlcResult<()> {
            self.chains.push(sout.to_string());
            Ok(())
        }

        fn delete_chain(&mut self) {
            self.deleted_chains += 1;
        }

        fn add_stream(&mut self, _fmt: &EsFormat, _es_id: &str) -> Option<usize> {
            let sid = self.next_sub_id;
            self.next_sub_id += 1;
            Some(sid)
        }

        fn del_stream(&mut self, sub_id: usize) {
            self.deleted_streams.push(sub_id);
        }

        fn send_packet(&mut self, sub_id: usize, frame: VlcFrame) -> VlcResult<()> {
            self.sent_packets.push((sub_id, frame.data));
            Ok(())
        }

        fn flush_stream(&mut self, sub_id: usize) {
            self.flushed.push(sub_id);
        }

        fn get_vcodec_option(
            &self,
            codecs: &[VlcFourcc],
            out_codec: &mut VlcFourcc,
            _video: &VideoFormat,
            _quality: i32,
        ) -> VlcResult<String> {
            *out_codec = codecs.first().copied().unwrap_or(VLC_CODEC_H264);
            Ok(format!("vcodec={},", fourcc_to_string(*out_codec)))
        }

        fn show_perf_warning(&mut self) -> i32 {
            1
        }

        fn config_put_int(&mut self, _key: &str, _val: i64) {}

        fn now_tick(&self) -> VlcTick {
            VLC_TICK_0 + CLOCK_FREQ
        }

        fn mrand48(&mut self) -> u64 {
            123456
        }
    }

    #[test]
    fn protocol_info_formatting_matches_dlna_spec() {
        let info = default_video_protocol();
        let formatted = dlna_write_protocol_info(&info);
        assert_eq!(
            formatted,
            "http-get:*:video/mp4:DLNA.ORG_PN=AVC_MP4_MP_SD;DLNA.ORG_OP=01;DLNA.ORG_CI=1;DLNA.ORG_FLAGS=01700000000000000000000000000000"
        );
    }

    #[test]
    fn get_protocol_info_parses_sink_csv_and_wildcards() {
        let mut upnp = MockUpnp::new(
            "http-get:*:audio/mpeg:DLNA.ORG_PN=MP3;DLNA.ORG_OP=01,http-get:*:audio/ogg:*",
        );
        let renderer = MediaRenderer::new("http://192.168.1.10:8200", "http://192.168.1.10:8200/rootDesc.xml");
        let protos = renderer.get_protocol_info(&mut upnp);

        assert!(protos.iter().any(|p| p.profile.name == "MP3" && p.profile.audio_codec == VLC_CODEC_MP3));
        assert!(protos.iter().any(|p| p.profile.mime == "audio/ogg" && p.profile.audio_codec == VLC_CODEC_OPUS));
        assert!(protos.iter().any(|p| p.profile.mime == "audio/ogg" && p.profile.audio_codec == VLC_CODEC_VORBIS));
    }

    #[test]
    fn open_sout_requires_url_and_streams_audio_remux() {
        let mut upnp = MockUpnp::new("http-get:*:audio/mpeg:DLNA.ORG_PN=MP3");
        let bad_cfg = SoutConfig::default();
        assert!(matches!(open_sout(bad_cfg, &mut upnp), Err(VlcError::InvalidArg(_))));

        let mut cfg = SoutConfig::default();
        cfg.options.insert(
            format!("{SOUT_CFG_PREFIX}base_url"),
            VlcValue::String("http://192.168.1.10:8200".into()),
        );
        cfg.options.insert(
            format!("{SOUT_CFG_PREFIX}url"),
            VlcValue::String("http://192.168.1.10:8200/rootDesc.xml".into()),
        );
        cfg.options
            .insert(format!("{SOUT_CFG_PREFIX}video"), VlcValue::Bool(false));

        let mut sys = open_sout(cfg, &mut upnp).expect("open_sout succeeds");
        assert!(sys.add(
            EsFormat {
                cat: EsCategory::Video,
                codec: VLC_CODEC_H264,
                ..EsFormat::default()
            },
            "v0"
        ).is_none());

        let audio_id = sys
            .add(
                EsFormat {
                    cat: EsCategory::Audio,
                    codec: VLC_CODEC_MP3,
                    ..EsFormat::default()
                },
                "a0",
            )
            .expect("audio stream added");

        let mut backend = MockBackend::new();
        sys.send(&mut upnp, &mut backend, audio_id, VlcFrame::new(vec![1, 2, 3]))
            .expect("send succeeds");

        assert_eq!(backend.chains.len(), 1);
        assert!(backend.chains[0].starts_with("http{dst=:8010/dlna/1000001/123456/stream,mux=ts"));
        assert_eq!(backend.sent_packets.len(), 1);
        assert_eq!(sys.renderer.av_transport_id, "3");

        let action_names: Vec<&str> = upnp.actions.iter().map(|a| a.1.as_str()).collect();
        assert_eq!(
            action_names,
            vec![
                "GetProtocolInfo",
                "PrepareForConnection",
                "Stop",
                "SetAVTransportURI",
                "Play"
            ]
        );

        sys.flush(&mut upnp, &mut backend, audio_id);
        assert!(sys.es_changed);
        assert_eq!(backend.flushed, vec![100]);

        sys.del(&mut upnp, &mut backend, audio_id);
        assert_eq!(backend.deleted_streams, vec![100]);
        assert!(backend.deleted_chains >= 1);
        sys.close(&mut upnp, &mut backend);
        assert_eq!(upnp.actions.last().unwrap().1, "ConnectionComplete");
    }

    #[test]
    fn transcode_pipeline_builds_options_when_remux_unavailable() {
        let mut upnp = MockUpnp::new("");
        let mut cfg = SoutConfig::default();
        cfg.options.insert(
            format!("{SOUT_CFG_PREFIX}base_url"),
            VlcValue::String("http://192.168.1.10:8200".into()),
        );
        cfg.options.insert(
            format!("{SOUT_CFG_PREFIX}url"),
            VlcValue::String("http://192.168.1.10:8200/rootDesc.xml".into()),
        );

        let mut sys = open_sout(cfg, &mut upnp).expect("open_sout");
        let vid_id = sys
            .add(
                EsFormat {
                    cat: EsCategory::Video,
                    codec: VLC_CODEC_MP2V,
                    video: VideoFormat {
                        width: 1920,
                        height: 1080,
                        frame_rate: VlcRational::new(30, 1),
                    },
                    ..EsFormat::default()
                },
                "v0",
            )
            .unwrap();

        let mut backend = MockBackend::new();
        sys.send(&mut upnp, &mut backend, vid_id, VlcFrame::new(vec![0xaa]))
            .expect("transcode send succeeds");

        assert!(backend.chains[0].starts_with("transcode{vcodec=h264,}:http{"));
        assert!(backend.chains[0].contains("mux=mp4stream"));
    }
}
