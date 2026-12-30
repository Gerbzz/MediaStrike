//! Pure-Rust port of `videolan/vlc` `modules/stream_out/dlna/dlna.hpp`.
//!
//! Upstream source: `modules/stream_out/dlna/dlna.hpp` (~139 LOC)
//! Copyright © 2018 VLC authors and VideoLAN
//! Authors: Shaleen Jain <shaleen@jain.sh>, William Ung <william1.ung@epitech.eu>
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::BTreeMap;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign};

use crate::prelude::*;

/// Sentinel codec value matching `VLC_CODEC_NONE` (`0`).
pub const VLC_CODEC_NONE: VlcFourcc = VlcFourcc(0);

/// MPEG-4 AAC audio FourCC (`VLC_CODEC_MP4A`).
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");

/// H.264 / AVC video FourCC (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");

/// UPnP AVTransport:1 service URN used by DLNA media renderers.
pub const AV_TRANSPORT_SERVICE_TYPE: &str = "urn:schemas-upnp-org:service:AVTransport:1";

/// UPnP ConnectionManager:1 service URN used by DLNA media renderers.
pub const CONNECTION_MANAGER_SERVICE_TYPE: &str =
    "urn:schemas-upnp-org:service:ConnectionManager:1";

/// Opaque UPnP client handle (`UpnpClient_Handle`).
pub type UpnpClientHandle = i32;

/// DLNA transport protocol (`dlna_transport_protocol_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum DlnaTransportProtocol {
    #[default]
    Unknown = 0,
    Http = 1,
    Rtp = 2,
    Any = 3,
}

/// DLNA.ORG_CI conversion indicator parameter (`dlna_org_conversion_t`).
///
/// - `None` (`0`): not transcoded
/// - `Transcoded` (`1`): transcoded
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum DlnaOrgConversion {
    #[default]
    None = 0,
    Transcoded = 1,
}

/// DLNA.ORG_OP operations parameter bitmask (`dlna_org_operation_t`).
///
/// - `0x00`: neither time seek range nor byte range supported
/// - `0x01`: byte range supported
/// - `0x10`: time seek range supported
/// - `0x11`: both time seek range and byte range supported
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DlnaOrgOperation(pub u8);

impl DlnaOrgOperation {
    pub const NONE: Self = Self(0x00);
    pub const RANGE: Self = Self(0x01);
    pub const TIMESEEK: Self = Self(0x10);

    pub const fn bits(self) -> u8 {
        self.0
    }
}

impl BitOr for DlnaOrgOperation {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for DlnaOrgOperation {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for DlnaOrgOperation {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for DlnaOrgOperation {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

/// DLNA.ORG_FLAGS bitmask (`dlna_org_flags_t`), formatted as 8 hex digits
/// followed by 24 trailing `'0'` padding digits.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct DlnaOrgFlags(pub u32);

impl DlnaOrgFlags {
    pub const NONE: Self = Self(0);
    pub const SENDER_PACED: Self = Self(1 << 31);
    pub const TIME_BASED_SEEK: Self = Self(1 << 30);
    pub const BYTE_BASED_SEEK: Self = Self(1 << 29);
    pub const PLAY_CONTAINER: Self = Self(1 << 28);
    pub const S0_INCREASE: Self = Self(1 << 27);
    pub const SN_INCREASE: Self = Self(1 << 26);
    pub const RTSP_PAUSE: Self = Self(1 << 25);
    pub const STREAMING_TRANSFER_MODE: Self = Self(1 << 24);
    pub const INTERACTIVE_TRANSFER_MODE: Self = Self(1 << 23);
    pub const BACKGROUND_TRANSFER_MODE: Self = Self(1 << 22);
    pub const CONNECTION_STALL: Self = Self(1 << 21);
    pub const DLNA_V15: Self = Self(1 << 20);

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

impl BitOr for DlnaOrgFlags {
    type Output = Self;

    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for DlnaOrgFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for DlnaOrgFlags {
    type Output = Self;

    fn bitand(self, rhs: Self) -> Self::Output {
        Self(self.0 & rhs.0)
    }
}

impl BitAndAssign for DlnaOrgFlags {
    fn bitand_assign(&mut self, rhs: Self) {
        self.0 &= rhs.0;
    }
}

/// DLNA media class (`dlna_media_class_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DlnaMediaClass {
    #[default]
    Unknown,
    Image,
    Audio,
    Av,
    Collection,
}

/// DLNA media profile (`dlna_profile_t`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct DlnaProfile {
    pub name: String,
    pub mux: String,
    pub mime: String,
    pub media: DlnaMediaClass,
    pub video_codec: VlcFourcc,
    pub audio_codec: VlcFourcc,
}

impl Default for DlnaProfile {
    fn default() -> Self {
        Self {
            name: String::new(),
            mux: String::new(),
            mime: String::new(),
            media: DlnaMediaClass::Unknown,
            video_codec: VLC_CODEC_NONE,
            audio_codec: VLC_CODEC_NONE,
        }
    }
}

impl DlnaProfile {
    /// Creates an audio/video (`DlnaMediaClass::Av`) DLNA profile.
    pub fn av(
        name: impl Into<String>,
        mux: impl Into<String>,
        mime: impl Into<String>,
        video_codec: VlcFourcc,
        audio_codec: VlcFourcc,
    ) -> Self {
        Self::new(
            name,
            mux,
            mime,
            DlnaMediaClass::Av,
            video_codec,
            audio_codec,
        )
    }

    /// Creates a DLNA profile with an explicit `DlnaMediaClass`.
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

/// Default audio DLNA profile (`default_audio_profile`).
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

/// Default video DLNA profile (`default_video_profile`: AVC Main Profile SD + AAC in MP4).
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

/// DLNA protocol information descriptor (`protocol_info_t`).
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct ProtocolInfo {
    pub transport: DlnaTransportProtocol,
    pub ci: DlnaOrgConversion,
    pub profile: DlnaProfile,
}

impl Default for ProtocolInfo {
    fn default() -> Self {
        Self {
            transport: DlnaTransportProtocol::Http,
            ci: DlnaOrgConversion::None,
            profile: DlnaProfile::default(),
        }
    }
}

impl ProtocolInfo {
    /// Creates a `ProtocolInfo` from explicit transport, conversion indicator, and profile.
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

/// Heap-allocated protocol handle (`ProtocolPtr`).
pub type ProtocolPtr = Box<ProtocolInfo>;

/// Allocates a `ProtocolInfo` on the heap (`make_protocol`).
pub fn make_protocol(info: ProtocolInfo) -> ProtocolPtr {
    Box::new(info)
}

/// Default transcoded audio `ProtocolInfo` (`default_audio_protocol`).
pub fn default_audio_protocol() -> ProtocolInfo {
    ProtocolInfo::new(
        DlnaTransportProtocol::Http,
        DlnaOrgConversion::Transcoded,
        default_audio_profile(),
    )
}

/// Default transcoded video `ProtocolInfo` (`default_video_protocol`).
pub fn default_video_protocol() -> ProtocolInfo {
    ProtocolInfo::new(
        DlnaTransportProtocol::Http,
        DlnaOrgConversion::Transcoded,
        default_video_profile(),
    )
}

/// Formats a DLNA `protocolInfo` string (`dlna_write_protocol_info`).
///
/// Mirrors `dlna_write_protocol_info(info, flags, op)` in `dlna.hpp`:
/// `[http-get:*:]<mime>:[DLNA.ORG_PN=<name>;]DLNA.ORG_OP=<op:02x>;DLNA.ORG_CI=<ci>;DLNA.ORG_FLAGS=<flags:08x><24 zeros>`.
pub fn dlna_write_protocol_info(
    info: &ProtocolInfo,
    flags: DlnaOrgFlags,
    op: DlnaOrgOperation,
) -> String {
    let mut protocol = String::new();

    if info.transport == DlnaTransportProtocol::Http {
        protocol.push_str("http-get:*:");
    }

    protocol.push_str(&info.profile.mime);
    protocol.push(':');

    if info.profile.name != "*" {
        protocol.push_str("DLNA.ORG_PN=");
        protocol.push_str(&info.profile.name);
        protocol.push(';');
    }

    protocol.push_str(&format!(
        "DLNA.ORG_OP={:02x};DLNA.ORG_CI={};DLNA.ORG_FLAGS={:08x}{:024}",
        op.bits(),
        info.ci as u8,
        flags.bits(),
        0u8,
    ));

    protocol
}

/// Formats a `ProtocolInfo` using VLC's standard streaming DLNA flags and byte-range operation.
pub fn dlna_write_default_protocol_info(info: &ProtocolInfo) -> String {
    let flags = DlnaOrgFlags::STREAMING_TRANSFER_MODE
        | DlnaOrgFlags::BACKGROUND_TRANSFER_MODE
        | DlnaOrgFlags::CONNECTION_STALL
        | DlnaOrgFlags::DLNA_V15;
    dlna_write_protocol_info(info, flags, DlnaOrgOperation::RANGE)
}

/// Pure-Rust representation of a UPnP/IXML SOAP response document (`IXML_Document`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct UpnpXmlDoc {
    pub elements: BTreeMap<String, String>,
}

impl UpnpXmlDoc {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, tag: impl Into<String>, value: impl Into<String>) {
        self.elements.insert(tag.into(), value.into());
    }

    pub fn get_element_value(&self, tag: &str) -> Option<&str> {
        self.elements.get(tag).map(String::as_str)
    }
}

/// Safe abstraction for UPnP control point operations needed by `MediaRenderer`.
pub trait UpnpControlBackend {
    /// Resolves a service control URL from the device description (`getServiceURL`).
    fn get_service_url(
        &self,
        handle: UpnpClientHandle,
        base_url: &str,
        device_url: &str,
        service_type: &str,
        service_id: &str,
    ) -> VlcResult<String>;

    /// Sends a UPnP SOAP action (`SendAction`).
    fn send_action(
        &mut self,
        handle: UpnpClientHandle,
        base_url: &str,
        device_url: &str,
        action_name: &str,
        service_type: &str,
        arguments: &[(&str, &str)],
    ) -> VlcResult<UpnpXmlDoc>;
}

/// DLNA/UPnP media renderer controller (`DLNA::MediaRenderer`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MediaRenderer {
    pub parent_id: usize,
    pub base_url: String,
    pub device_url: String,
    pub handle: UpnpClientHandle,
    pub connection_id: String,
    pub av_transport_id: String,
    pub rcs_id: String,
}

impl MediaRenderer {
    /// Constructs a `MediaRenderer` with `"0"` defaults for `connection_id`,
    /// `av_transport_id`, and `rcs_id`, matching `MediaRenderer::MediaRenderer` in `dlna.hpp`.
    pub fn new(
        parent_id: usize,
        handle: UpnpClientHandle,
        base_url: impl Into<String>,
        device_url: impl Into<String>,
    ) -> Self {
        Self {
            parent_id,
            base_url: base_url.into(),
            device_url: device_url.into(),
            handle,
            connection_id: "0".to_owned(),
            av_transport_id: "0".to_owned(),
            rcs_id: "0".to_owned(),
        }
    }

    /// Resolves a UPnP service control URL (`MediaRenderer::getServiceURL`).
    pub fn get_service_url(
        &self,
        backend: &dyn UpnpControlBackend,
        service_type: &str,
        service_id: &str,
    ) -> VlcResult<String> {
        backend.get_service_url(
            self.handle,
            &self.base_url,
            &self.device_url,
            service_type,
            service_id,
        )
    }

    /// Sends a UPnP SOAP action (`MediaRenderer::SendAction`).
    pub fn send_action(
        &self,
        backend: &mut dyn UpnpControlBackend,
        action_name: &str,
        service_type: &str,
        arguments: &[(&str, &str)],
    ) -> VlcResult<UpnpXmlDoc> {
        backend.send_action(
            self.handle,
            &self.base_url,
            &self.device_url,
            action_name,
            service_type,
            arguments,
        )
    }

    /// Starts playback on `AVTransport` at the given speed (e.g. `"1"`).
    pub fn play(&self, backend: &mut dyn UpnpControlBackend, speed: &str) -> VlcResult<()> {
        let args = [
            ("InstanceID", self.av_transport_id.as_str()),
            ("Speed", speed),
        ];
        self.send_action(backend, "Play", AV_TRANSPORT_SERVICE_TYPE, &args)?;
        Ok(())
    }

    /// Stops playback on `AVTransport`.
    pub fn stop(&self, backend: &mut dyn UpnpControlBackend) -> VlcResult<()> {
        let args = [("InstanceID", self.av_transport_id.as_str())];
        self.send_action(backend, "Stop", AV_TRANSPORT_SERVICE_TYPE, &args)?;
        Ok(())
    }

    /// Queries `ConnectionManager::GetProtocolInfo` and filters `Sink` entries
    /// against `known_profiles`.
    pub fn get_protocol_info(
        &self,
        backend: &mut dyn UpnpControlBackend,
        known_profiles: &[DlnaProfile],
    ) -> VlcResult<Vec<ProtocolInfo>> {
        let response = self.send_action(
            backend,
            "GetProtocolInfo",
            CONNECTION_MANAGER_SERVICE_TYPE,
            &[],
        )?;
        let Some(protocol_csv) = response.get_element_value("Sink") else {
            return Ok(Vec::new());
        };
        Ok(parse_sink_protocol_csv(protocol_csv, known_profiles))
    }

    /// Invokes `ConnectionManager::PrepareForConnection` and updates
    /// `connection_id`, `av_transport_id`, and `rcs_id` from the response.
    pub fn prepare_for_connection(
        &mut self,
        backend: &mut dyn UpnpControlBackend,
        protocol_str: &str,
    ) -> VlcResult<()> {
        let args = [
            ("PeerConnectionID", "-1"),
            ("PeerConnectionManager", ""),
            ("Direction", "Input"),
            ("RemoteProtocolInfo", protocol_str),
        ];
        let response = self.send_action(
            backend,
            "PrepareForConnection",
            CONNECTION_MANAGER_SERVICE_TYPE,
            &args,
        )?;
        if let Some(id) = response.get_element_value("ConnectionID") {
            self.connection_id = id.to_owned();
        }
        if let Some(id) = response.get_element_value("AVTransportID") {
            self.av_transport_id = id.to_owned();
        }
        if let Some(id) = response.get_element_value("RcsID") {
            self.rcs_id = id.to_owned();
        }
        Ok(())
    }

    /// Closes the current connection via `ConnectionManager::ConnectionComplete`.
    pub fn connection_complete(&self, backend: &mut dyn UpnpControlBackend) -> VlcResult<()> {
        let args = [("ConnectionID", self.connection_id.as_str())];
        self.send_action(
            backend,
            "ConnectionComplete",
            CONNECTION_MANAGER_SERVICE_TYPE,
            &args,
        )?;
        Ok(())
    }

    /// Sets the active stream URI and DIDL-Lite metadata via `AVTransport::SetAVTransportURI`.
    pub fn set_av_transport_uri(
        &self,
        backend: &mut dyn UpnpControlBackend,
        uri: &str,
        proto: &ProtocolInfo,
    ) -> VlcResult<()> {
        let audio = proto.profile.media == DlnaMediaClass::Audio;
        let dlna_protocol = dlna_write_default_protocol_info(proto);
        let didl = format!(
            "<DIDL-Lite \
             xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
             xmlns=\"urn:schemas-upnp-org:metadata-1-0/DIDL-Lite/\" \
             xmlns:upnp=\"urn:schemas-upnp-org:metadata-1-0/upnp/\" \
             xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">\
             <item id=\"f-0\" parentID=\"0\" restricted=\"0\">\
             <dc:title>{}</dc:title>\
             <upnp:class>{}</upnp:class>\
             <res protocolInfo=\"{}\">{}</res>\
             </item>\
             </DIDL-Lite>",
            if audio { "Audio" } else { "Video" },
            if audio {
                "object.item.audioItem"
            } else {
                "object.item.videoItem"
            },
            dlna_protocol,
            uri,
        );
        let args = [
            ("InstanceID", self.av_transport_id.as_str()),
            ("CurrentURI", uri),
            ("CurrentURIMetaData", didl.as_str()),
        ];
        self.send_action(
            backend,
            "SetAVTransportURI",
            AV_TRANSPORT_SERVICE_TYPE,
            &args,
        )?;
        Ok(())
    }
}

/// Parses a `ConnectionManager::GetProtocolInfo` `Sink` CSV list into matched
/// HTTP `ProtocolInfo` entries.
pub fn parse_sink_protocol_csv(
    protocol_csv: &str,
    known_profiles: &[DlnaProfile],
) -> Vec<ProtocolInfo> {
    let mut supported = Vec::new();

    for entry in protocol_csv.split(',') {
        let fields: Vec<&str> = entry.split(':').collect();
        if fields.len() != 4 || fields[0] != "http-get" {
            continue;
        }

        let mime = fields[2];
        let additional_info = fields[3];
        let profile_name = if additional_info == "*" {
            "*"
        } else if let Some(idx) = additional_info.find("DLNA.ORG_PN=") {
            let after_tag = &additional_info[idx + "DLNA.ORG_PN=".len()..];
            match after_tag.find(';') {
                Some(end) => &after_tag[..end],
                None => after_tag,
            }
        } else {
            ""
        };

        for profile in known_profiles {
            if mime == profile.mime && (profile_name == profile.name || profile_name == "*") {
                supported.push(ProtocolInfo::new(
                    DlnaTransportProtocol::Http,
                    DlnaOrgConversion::None,
                    profile.clone(),
                ));
            }
        }
    }

    supported
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockUpnpBackend {
        recorded_actions: Vec<(String, String, Vec<(String, String)>)>,
        next_response: UpnpXmlDoc,
    }

    impl MockUpnpBackend {
        fn new(next_response: UpnpXmlDoc) -> Self {
            Self {
                recorded_actions: Vec::new(),
                next_response,
            }
        }
    }

    impl UpnpControlBackend for MockUpnpBackend {
        fn get_service_url(
            &self,
            _handle: UpnpClientHandle,
            base_url: &str,
            _device_url: &str,
            _service_type: &str,
            service_id: &str,
        ) -> VlcResult<String> {
            Ok(format!("{base_url}/control/{service_id}"))
        }

        fn send_action(
            &mut self,
            _handle: UpnpClientHandle,
            _base_url: &str,
            _device_url: &str,
            action_name: &str,
            service_type: &str,
            arguments: &[(&str, &str)],
        ) -> VlcResult<UpnpXmlDoc> {
            self.recorded_actions.push((
                action_name.to_owned(),
                service_type.to_owned(),
                arguments
                    .iter()
                    .map(|&(k, v)| (k.to_owned(), v.to_owned()))
                    .collect(),
            ));
            Ok(self.next_response.clone())
        }
    }

    #[test]
    fn write_protocol_info_matches_dlna_hpp_format() {
        let proto = default_video_protocol();
        let flags = DlnaOrgFlags::STREAMING_TRANSFER_MODE
            | DlnaOrgFlags::BACKGROUND_TRANSFER_MODE
            | DlnaOrgFlags::CONNECTION_STALL
            | DlnaOrgFlags::DLNA_V15;
        let formatted = dlna_write_protocol_info(&proto, flags, DlnaOrgOperation::RANGE);
        assert_eq!(
            formatted,
            "http-get:*:video/mp4:DLNA.ORG_PN=AVC_MP4_MP_SD;DLNA.ORG_OP=01;DLNA.ORG_CI=1;DLNA.ORG_FLAGS=01700000000000000000000000000000"
        );
    }

    #[test]
    fn write_protocol_info_omits_pn_for_wildcard_and_non_http_prefix() {
        let wildcard = ProtocolInfo::new(
            DlnaTransportProtocol::Rtp,
            DlnaOrgConversion::None,
            DlnaProfile::new(
                "*",
                "ogg",
                "application/ogg",
                DlnaMediaClass::Audio,
                VLC_CODEC_NONE,
                VlcFourcc::from_bytes(*b"vorb"),
            ),
        );
        let formatted = dlna_write_protocol_info(
            &wildcard,
            DlnaOrgFlags::SENDER_PACED,
            DlnaOrgOperation::RANGE | DlnaOrgOperation::TIMESEEK,
        );
        assert_eq!(
            formatted,
            "application/ogg:DLNA.ORG_OP=11;DLNA.ORG_CI=0;DLNA.ORG_FLAGS=80000000000000000000000000000000"
        );
    }

    #[test]
    fn renderer_prepare_for_connection_updates_ids_and_sets_uri() {
        let mut response = UpnpXmlDoc::new();
        response.insert("ConnectionID", "42");
        response.insert("AVTransportID", "7");
        response.insert("RcsID", "9");

        let mut backend = MockUpnpBackend::new(response);
        let mut renderer = MediaRenderer::new(1, 100, "http://192.168.1.50:8080", "http://192.168.1.50:8080/desc.xml");
        assert_eq!(renderer.connection_id, "0");
        assert_eq!(renderer.av_transport_id, "0");
        assert_eq!(renderer.rcs_id, "0");

        renderer
            .prepare_for_connection(&mut backend, "http-get:*:audio/mp4:*")
            .expect("prepare_for_connection should succeed");
        assert_eq!(renderer.connection_id, "42");
        assert_eq!(renderer.av_transport_id, "7");
        assert_eq!(renderer.rcs_id, "9");

        let audio = default_audio_protocol();
        renderer
            .set_av_transport_uri(&mut backend, "http://192.168.1.10:8080/stream", &audio)
            .expect("set_av_transport_uri should succeed");
        renderer.play(&mut backend, "1").expect("play should succeed");
        renderer.stop(&mut backend).expect("stop should succeed");
        renderer
            .connection_complete(&mut backend)
            .expect("connection_complete should succeed");

        assert_eq!(backend.recorded_actions.len(), 5);
        assert_eq!(backend.recorded_actions[1].0, "SetAVTransportURI");
        assert_eq!(backend.recorded_actions[1].2[0], ("InstanceID".into(), "7".into()));
        assert!(backend.recorded_actions[1].2[2]
            .1
            .contains("object.item.audioItem"));
        assert_eq!(backend.recorded_actions[4].0, "ConnectionComplete");
        assert_eq!(backend.recorded_actions[4].2[0], ("ConnectionID".into(), "42".into()));
    }

    #[test]
    fn parse_sink_protocol_csv_matches_known_profiles() {
        let profiles = [default_audio_profile(), default_video_profile()];
        let csv = "http-get:*:audio/mp4:DLNA.ORG_PN=AAC_ISO_320;DLNA.ORG_OP=01,rtsp-rtp-udp:*:video/mp4:*,http-get:*:video/mp4:*";
        let matched = parse_sink_protocol_csv(csv, &profiles);
        assert_eq!(matched.len(), 2);
        assert_eq!(matched[0].profile.name, "AAC_ISO_320");
        assert_eq!(matched[1].profile.name, "AVC_MP4_MP_SD");
    }
}
