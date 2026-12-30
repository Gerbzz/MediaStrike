//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/rtpfmt.c`.
//!
//! Upstream provenance: `modules/access/rtp/rtpfmt.c` (alongside declarations in
//! `modules/access/rtp/rtp.h` and `modules/access/rtp/sdp.h`).
//!
//! Copyright (C) 2001-2005 VLC authors and VideoLAN
//! Copyright (C) 2007-2009 Rémi Denis-Courmont
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`), matching upstream VLC licensing.

use std::any::Any;

use crate::prelude::*;

/// Maximum number of 7-bit RTP payload types (`0..=127`).
pub const RTP_PAYLOAD_TYPE_COUNT: usize = 128;

/// Maximum length (in bytes) of an RTP payload format subtype name in `vlc_sdp_pt::name`
/// (upstream `char name[16]` -> up to 15 non-NUL bytes).
pub const SDP_PT_NAME_MAX_LEN: usize = 15;

/// FourCC for GSM audio (`VLC_CODEC_GSM` = `'g','s','m',' '`).
pub const VLC_CODEC_GSM: VlcFourcc = VlcFourcc::from_bytes(*b"gsm ");

/// FourCC for QCELP audio (`VLC_CODEC_QCELP` = `'Q','c','l','p'`).
pub const VLC_CODEC_QCELP: VlcFourcc = VlcFourcc::from_bytes(*b"Qclp");

/// Mono physical channel mask (`AOUT_CHANS_MONO` / `AOUT_CHAN_CENTER`).
pub const AOUT_CHANS_MONO: u32 = 0x0004;

/// Elementary stream format descriptor (`es_format_t` subset needed by RTP payload formats).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub audio_rate: u32,
    pub audio_physical_channels: u32,
}

impl VlcEsFormat {
    /// Initializes an elementary stream format (`es_format_Init`).
    pub fn init(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            audio_rate: 0,
            audio_physical_channels: 0,
        }
    }
}

/// RTP packet header metadata passed to payload format decoders (`struct vlc_rtp_pktinfo`).
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct VlcRtpPktInfo {
    /// M (marker) bit from the RTP header.
    pub m: bool,
}

/// SDP attribute (`struct vlc_sdp_attr`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcSdpAttr {
    pub name: String,
    pub value: Option<String>,
}

impl VlcSdpAttr {
    pub fn new(name: impl Into<String>, value: Option<String>) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }
}

/// SDP media description (`struct vlc_sdp_media`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcSdpMedia {
    pub media_type: String,
    pub port: u32,
    pub port_count: u32,
    pub proto: String,
    pub format: String,
    pub attrs: Vec<VlcSdpAttr>,
}

/// Payload type mapping extracted from an SDP description (`struct vlc_sdp_pt`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcSdpPt {
    /// Media type owning this slot (`Some("audio")`, `Some("video")`, etc.), or `None` if unused.
    pub media_type: Option<String>,
    /// RTP payload format name (MIME subtype).
    pub name: String,
    /// RTP clock rate in Hertz.
    pub clock_rate: u32,
    /// Number of channels (`0` if unspecified).
    pub channel_count: u8,
    /// Format parameters from the `a=fmtp` line.
    pub parameters: Option<String>,
}

/// Static default payload type table entry (`struct vlc_sdp_pt_default`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct VlcSdpPtDefault {
    pub number: u8,
    pub subtype: &'static str,
    pub channel_count: u8,
    pub clock_rate: u32,
}

/// Implicit audio payload type mappings (RFC 3551 section 6), matching `audio_defaults` in `rtpfmt.c`.
pub const AUDIO_DEFAULTS: &[VlcSdpPtDefault] = &[
    VlcSdpPtDefault { number: 0, subtype: "PCMU", channel_count: 1, clock_rate: 8000 },
    VlcSdpPtDefault { number: 3, subtype: "GSM", channel_count: 1, clock_rate: 8000 },
    VlcSdpPtDefault { number: 4, subtype: "G723", channel_count: 1, clock_rate: 8000 },
    VlcSdpPtDefault { number: 5, subtype: "DIV4", channel_count: 1, clock_rate: 8000 },
    VlcSdpPtDefault { number: 6, subtype: "DIV4", channel_count: 1, clock_rate: 16000 },
    VlcSdpPtDefault { number: 7, subtype: "LPC", channel_count: 1, clock_rate: 8000 },
    VlcSdpPtDefault { number: 8, subtype: "PCMA", channel_count: 1, clock_rate: 8000 },
    VlcSdpPtDefault { number: 9, subtype: "G722", channel_count: 1, clock_rate: 8000 },
    VlcSdpPtDefault { number: 10, subtype: "L16", channel_count: 2, clock_rate: 44100 },
    VlcSdpPtDefault { number: 11, subtype: "L16", channel_count: 1, clock_rate: 44100 },
    VlcSdpPtDefault { number: 12, subtype: "QCELP", channel_count: 1, clock_rate: 8000 },
    VlcSdpPtDefault { number: 13, subtype: "CN", channel_count: 1, clock_rate: 8000 },
    VlcSdpPtDefault { number: 14, subtype: "MPA", channel_count: 0, clock_rate: 90000 },
    VlcSdpPtDefault { number: 15, subtype: "G728", channel_count: 1, clock_rate: 8000 },
    VlcSdpPtDefault { number: 16, subtype: "DIV4", channel_count: 1, clock_rate: 11025 },
    VlcSdpPtDefault { number: 17, subtype: "DIV4", channel_count: 1, clock_rate: 22050 },
    VlcSdpPtDefault { number: 18, subtype: "G729", channel_count: 1, clock_rate: 8000 },
    VlcSdpPtDefault { number: 33, subtype: "MP2T", channel_count: 0, clock_rate: 90000 },
];

/// Implicit video payload type mappings (RFC 3551 section 6), matching `video_defaults` in `rtpfmt.c`.
pub const VIDEO_DEFAULTS: &[VlcSdpPtDefault] = &[
    VlcSdpPtDefault { number: 25, subtype: "CelB", channel_count: 0, clock_rate: 90000 },
    VlcSdpPtDefault { number: 26, subtype: "JPEG", channel_count: 0, clock_rate: 90000 },
    VlcSdpPtDefault { number: 28, subtype: "nv", channel_count: 0, clock_rate: 90000 },
    VlcSdpPtDefault { number: 31, subtype: "H261", channel_count: 0, clock_rate: 90000 },
    VlcSdpPtDefault { number: 32, subtype: "MPV", channel_count: 0, clock_rate: 90000 },
    VlcSdpPtDefault { number: 33, subtype: "MP2T", channel_count: 0, clock_rate: 90000 },
    VlcSdpPtDefault { number: 34, subtype: "H263", channel_count: 0, clock_rate: 90000 },
];

/// Abstract RTP elementary stream output sink (`struct vlc_rtp_es`).
pub trait VlcRtpEs {
    /// Destroys the elementary stream (`vlc_rtp_es_destroy`).
    fn destroy(&mut self);

    /// Sends coded data for output (`vlc_rtp_es_send`).
    fn send(&mut self, block: VlcFrame);
}

/// Dummy elementary stream output that discards all packets (`vlc_rtp_es_dummy`).
#[derive(Debug, Default, Copy, Clone)]
pub struct VlcRtpEsDummy;

impl VlcRtpEs for VlcRtpEsDummy {
    fn destroy(&mut self) {}

    fn send(&mut self, block: VlcFrame) {
        drop(block);
    }
}

/// Returns a new handle to the dummy ES output (`vlc_rtp_es_dummy`).
pub fn vlc_rtp_es_dummy() -> Box<dyn VlcRtpEs> {
    Box::new(VlcRtpEsDummy)
}

/// Metadata fields of an instantiated RTP payload type (`struct vlc_rtp_pt` non-callback fields).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VlcRtpPtMetadata {
    /// RTP clock rate (Hz).
    pub frequency: u32,
    /// RTP payload type number within the session (`0..=127`).
    pub number: u8,
    /// Channel count (`0` if unspecified).
    pub channel_count: u8,
    /// Media type (`"audio"`, `"video"`, etc.).
    pub media_type: String,
    /// Subtype name (`"GSM"`, `"QCELP"`, etc.).
    pub name: String,
    /// Optional `a=fmtp` parameters.
    pub parameters: Option<String>,
}

/// Owner callbacks for requesting ES or mux sinks (`struct vlc_rtp_pt_owner`).
pub trait VlcRtpPtOwner {
    /// Starts an elementary stream (`vlc_rtp_pt_request_es`).
    fn request_es(&mut self, pt: &VlcRtpPtMetadata, fmt: &VlcEsFormat) -> VlcResult<Box<dyn VlcRtpEs>>;

    /// Starts a complete multiplex (`vlc_rtp_pt_request_mux`).
    fn request_mux(&mut self, pt: &VlcRtpPtMetadata, name: &str) -> VlcResult<Box<dyn VlcRtpEs>>;
}

/// Payload format operations (`struct vlc_rtp_pt_operations`).
pub trait VlcRtpPtOperations {
    /// Optional release hook invoked when the payload type is destroyed.
    fn release(&mut self, _pt: &VlcRtpPtMetadata) {}

    /// Initializes per-source resources for this payload type (`init`).
    fn init(&self, pt: &VlcRtpPtMetadata, owner: &mut dyn VlcRtpPtOwner) -> VlcResult<Box<dyn Any>>;

    /// Deinitializes per-source resources (`destroy`).
    fn destroy(&self, pt: &VlcRtpPtMetadata, data: Box<dyn Any>);

    /// Processes a received RTP payload block (`decode`).
    fn decode(
        &self,
        pt: &VlcRtpPtMetadata,
        data: &mut dyn Any,
        block: VlcFrame,
        info: &VlcRtpPktInfo,
    );
}

/// Optional external module instantiator hook mirroring `vlc_rtp_pt_instantiate`.
pub trait VlcRtpPtInstantiator {
    fn instantiate(&mut self, desc: &VlcSdpPt) -> Option<Box<dyn VlcRtpPtOperations>>;
}

/// Generic packet handler `codec_destroy` shared by static audio payload types.
pub fn codec_destroy(_pt: &VlcRtpPtMetadata, data: Box<dyn Any>) {
    if let Ok(mut es) = data.downcast::<Box<dyn VlcRtpEs>>() {
        es.destroy();
    }
}

/// Generic packet handler `codec_decode` shared by static audio payload types.
pub fn codec_decode(
    _pt: &VlcRtpPtMetadata,
    data: &mut dyn Any,
    mut block: VlcFrame,
    _info: &VlcRtpPktInfo,
) {
    block.dts = VLC_TICK_INVALID;
    if let Some(es) = data.downcast_mut::<Box<dyn VlcRtpEs>>() {
        es.send(block);
    }
}

/// PT=3 GSM payload handler (`rtp_audio_gsm`).
#[derive(Debug, Default, Copy, Clone)]
pub struct RtpAudioGsm;

impl VlcRtpPtOperations for RtpAudioGsm {
    fn init(&self, pt: &VlcRtpPtMetadata, owner: &mut dyn VlcRtpPtOwner) -> VlcResult<Box<dyn Any>> {
        let mut fmt = VlcEsFormat::init(EsCategory::Audio, VLC_CODEC_GSM);
        fmt.audio_rate = 8000;
        fmt.audio_physical_channels = AOUT_CHANS_MONO;
        let es = owner.request_es(pt, &fmt)?;
        Ok(Box::new(es))
    }

    fn destroy(&self, pt: &VlcRtpPtMetadata, data: Box<dyn Any>) {
        codec_destroy(pt, data);
    }

    fn decode(
        &self,
        pt: &VlcRtpPtMetadata,
        data: &mut dyn Any,
        block: VlcFrame,
        info: &VlcRtpPktInfo,
    ) {
        codec_decode(pt, data, block, info);
    }
}

/// PT=12 QCELP payload handler (`rtp_audio_qcelp`).
#[derive(Debug, Default, Copy, Clone)]
pub struct RtpAudioQcelp;

impl VlcRtpPtOperations for RtpAudioQcelp {
    fn init(&self, pt: &VlcRtpPtMetadata, owner: &mut dyn VlcRtpPtOwner) -> VlcResult<Box<dyn Any>> {
        let mut fmt = VlcEsFormat::init(EsCategory::Audio, VLC_CODEC_QCELP);
        fmt.audio_rate = 8000;
        fmt.audio_physical_channels = AOUT_CHANS_MONO;
        let es = owner.request_es(pt, &fmt)?;
        Ok(Box::new(es))
    }

    fn destroy(&self, pt: &VlcRtpPtMetadata, data: Box<dyn Any>) {
        codec_destroy(pt, data);
    }

    fn decode(
        &self,
        pt: &VlcRtpPtMetadata,
        data: &mut dyn Any,
        block: VlcFrame,
        info: &VlcRtpPktInfo,
    ) {
        codec_decode(pt, data, block, info);
    }
}

/// Instantiated RTP payload type (`struct vlc_rtp_pt`).
pub struct VlcRtpPt {
    pub meta: VlcRtpPtMetadata,
    ops: Box<dyn VlcRtpPtOperations>,
}

impl VlcRtpPt {
    /// Creates a payload type from an SDP PT descriptor (`vlc_rtp_pt_create`).
    pub fn create(
        desc: &VlcSdpPt,
        instantiator: Option<&mut (dyn VlcRtpPtInstantiator + '_)>,
    ) -> VlcResult<Self> {
        if desc.clock_rate == 0 {
            return Err(VlcError::InvalidArg(
                "dynamic payload type has zero clock rate".to_string(),
            ));
        }

        let media_type = desc.media_type.as_deref().unwrap_or("");
        let meta = VlcRtpPtMetadata {
            frequency: desc.clock_rate,
            number: 0,
            channel_count: desc.channel_count,
            media_type: media_type.to_string(),
            name: desc.name.clone(),
            parameters: desc.parameters.clone(),
        };

        if let Some(inst) = instantiator
            && let Some(ops) = inst.instantiate(desc)
        {
            return Ok(Self { meta, ops });
        }

        let ops: Box<dyn VlcRtpPtOperations> = if media_type == "audio" {
            match desc.name.as_str() {
                "GSM" => Box::new(RtpAudioGsm),
                "QCELP" => Box::new(RtpAudioQcelp),
                _ => {
                    return Err(VlcError::Unsupported(format!(
                        "unsupported media type {media_type}/{}",
                        desc.name
                    )));
                }
            }
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported media type {media_type}/{}",
                desc.name
            )));
        };

        Ok(Self { meta, ops })
    }

    /// Binds a payload type to an RTP source (`vlc_rtp_pt_begin`).
    pub fn begin(&self, owner: &mut dyn VlcRtpPtOwner) -> VlcResult<Box<dyn Any>> {
        self.ops.init(&self.meta, owner)
    }

    /// Unbinds a payload type from an RTP source (`vlc_rtp_pt_end`).
    pub fn end(&self, data: Box<dyn Any>) {
        self.ops.destroy(&self.meta, data);
    }

    /// Processes a payload packet (`vlc_rtp_pt_decode`).
    pub fn decode(&self, data: &mut dyn Any, block: VlcFrame, info: &VlcRtpPktInfo) {
        self.ops.decode(&self.meta, data, block, info);
    }

    /// Releases this payload type (`vlc_rtp_pt_release`).
    pub fn release(mut self) {
        self.ops.release(&self.meta);
    }
}

/// Releases a payload type parameter set (`vlc_rtp_pt_release`).
pub fn vlc_rtp_pt_release(pt: VlcRtpPt) {
    pt.release();
}

/// Minimal RTP session payload-type table for `rtp_add_type` registration.
#[derive(Default)]
pub struct VlcRtpSession {
    types: Vec<VlcRtpPt>,
}

impl VlcRtpSession {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a payload type (`rtp_add_type`).
    ///
    /// Rejects out-of-range (`>= 128`) or duplicate payload type numbers.
    pub fn add_type(&mut self, pt: VlcRtpPt) -> VlcResult<()> {
        let number = pt.meta.number;
        if usize::from(number) >= RTP_PAYLOAD_TYPE_COUNT {
            pt.release();
            return Err(VlcError::InvalidArg(
                "RTP payload type number out of 7-bit range".to_string(),
            ));
        }
        if self.types.iter().any(|existing| existing.meta.number == number) {
            pt.release();
            return Err(VlcError::InvalidArg(format!(
                "duplicate RTP payload type {number}"
            )));
        }
        self.types.push(pt);
        Ok(())
    }

    pub fn find_type(&self, number: u8) -> Option<&VlcRtpPt> {
        self.types.iter().find(|pt| pt.meta.number == number)
    }

    pub fn types(&self) -> &[VlcRtpPt] {
        &self.types
    }

    pub fn len(&self) -> usize {
        self.types.len()
    }

    pub fn is_empty(&self) -> bool {
        self.types.is_empty()
    }
}

/// Sets the static payload types on a 128-slot table (`vlc_rtp_set_default_types`).
pub fn vlc_rtp_set_default_types(types: &mut [VlcSdpPt; RTP_PAYLOAD_TYPE_COUNT], media: &VlcSdpMedia) {
    let defs: &[VlcSdpPtDefault] = match media.media_type.as_str() {
        "audio" => AUDIO_DEFAULTS,
        "video" => VIDEO_DEFAULTS,
        _ => &[],
    };

    for def in defs {
        let pt = &mut types[usize::from(def.number)];
        pt.media_type = Some(media.media_type.clone());
        pt.name.clear();
        pt.name.push_str(def.subtype);
        pt.clock_rate = def.clock_rate;
        pt.channel_count = def.channel_count;
    }
}

/// Parses an `a=rtpmap` attribute value matching `sscanf("%hhu %15[^/]/%u/%hhu", ...)`.
fn parse_rtpmap(value: &str) -> Option<(u8, String, u32, u8)> {
    let trimmed = value.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let num_end = trimmed.find(|c: char| !c.is_ascii_digit())?;
    if num_end == 0 {
        return None;
    }
    let number: u8 = trimmed[..num_end].parse().ok()?;

    let rest = trimmed[num_end..].trim_start_matches(|c: char| c.is_ascii_whitespace());
    let slash1 = rest.find('/')?;
    if slash1 == 0 || slash1 > SDP_PT_NAME_MAX_LEN {
        return None;
    }
    let name = &rest[..slash1];

    let after_slash1 = rest[slash1 + 1..].trim_start_matches(|c: char| c.is_ascii_whitespace());
    let freq_end = after_slash1
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(after_slash1.len());
    if freq_end == 0 {
        return None;
    }
    let frequency: u32 = after_slash1[..freq_end].parse().ok()?;

    let mut channels: u8 = 0;
    let tail = &after_slash1[freq_end..];
    if let Some(after_slash2) = tail.strip_prefix('/') {
        let chan_str = after_slash2.trim_start_matches(|c: char| c.is_ascii_whitespace());
        let chan_end = chan_str
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(chan_str.len());
        if chan_end > 0
            && let Ok(parsed_ch) = chan_str[..chan_end].parse::<u8>()
        {
            channels = parsed_ch;
        }
    }

    Some((number, name.to_string(), frequency, channels))
}

/// Parses an `a=fmtp` attribute value matching `sscanf("%hhu %tn", ...)`.
fn parse_fmtp(value: &str) -> Option<(u8, String)> {
    let trimmed = value.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let num_end = trimmed
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(trimmed.len());
    if num_end == 0 {
        return None;
    }
    let number: u8 = trimmed[..num_end].parse().ok()?;
    let params = trimmed[num_end..].trim_start_matches(|c: char| c.is_ascii_whitespace());
    Some((number, params.to_string()))
}

/// Registers all payload types declared in an SDP media (`vlc_rtp_add_media_types`).
///
/// Returns `Ok(errors)` where `errors` is the number of declared payload types that failed to
/// instantiate, or `Err(VlcError::InvalidArg(_))` (matching `-EINVAL`) if `media.format`
/// contains malformed tokens.
pub fn vlc_rtp_add_media_types(
    session: &mut VlcRtpSession,
    media: &VlcSdpMedia,
    owner: &mut dyn VlcRtpPtOwner,
) -> VlcResult<usize> {
    vlc_rtp_add_media_types_with(session, media, owner, None)
}

/// Variant of `vlc_rtp_add_media_types` accepting an optional module instantiator hook.
pub fn vlc_rtp_add_media_types_with(
    session: &mut VlcRtpSession,
    media: &VlcSdpMedia,
    _owner: &mut dyn VlcRtpPtOwner,
    mut instantiator: Option<&mut (dyn VlcRtpPtInstantiator + '_)>,
) -> VlcResult<usize> {
    let mut types: [VlcSdpPt; RTP_PAYLOAD_TYPE_COUNT] = std::array::from_fn(|_| VlcSdpPt::default());
    vlc_rtp_set_default_types(&mut types, media);

    // Parse a=rtpmap and a=fmtp lines.
    for attr in &media.attrs {
        let Some(value) = attr.value.as_deref() else {
            continue;
        };
        if attr.name == "rtpmap" {
            if let Some((number, name, frequency, channels)) = parse_rtpmap(value)
                && usize::from(number) < RTP_PAYLOAD_TYPE_COUNT
            {
                let slot = &mut types[usize::from(number)];
                slot.media_type = Some(media.media_type.clone());
                slot.name = name;
                slot.clock_rate = frequency;
                slot.channel_count = channels;
            }
        } else if attr.name == "fmtp"
            && let Some((number, params)) = parse_fmtp(value)
            && usize::from(number) < RTP_PAYLOAD_TYPE_COUNT
        {
            types[usize::from(number)].parameters = Some(params);
        }
    }

    let mut numbers = media.format.as_str();
    let mut errors: usize = 0;

    loop {
        let trimmed = numbers.trim_start_matches(|c: char| c.is_ascii_whitespace());
        let digit_len = trimmed
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(trimmed.len());

        if digit_len == 0 {
            if !numbers.is_empty() {
                return Err(VlcError::InvalidArg(format!(
                    "invalid payload type token in SDP format list: {numbers:?}"
                )));
            }
            break;
        }

        let number: u64 = trimmed[..digit_len].parse().unwrap_or(u64::MAX);
        let after_num = &trimmed[digit_len..];
        numbers = after_num.trim_start_matches(' ');

        if number >= RTP_PAYLOAD_TYPE_COUNT as u64 {
            continue;
        }

        let idx = number as usize;
        let slot = &mut types[idx];
        if slot.media_type.is_none() {
            continue;
        }

        let inst_ref = instantiator.as_deref_mut();
        match VlcRtpPt::create(slot, inst_ref) {
            Ok(mut pt) => {
                pt.meta.number = number as u8;
                let _ = session.add_type(pt);
            }
            Err(_) => {
                errors += 1;
            }
        }

        // Prevent duplicate PT numbers.
        slot.media_type = None;
    }

    Ok(errors)
}

/// Registers static RTP payload formats when SDP is not used (`rtp_autodetect`).
pub fn rtp_autodetect(
    session: &mut VlcRtpSession,
    owner: &mut dyn VlcRtpPtOwner,
) -> VlcResult<usize> {
    rtp_autodetect_with(session, owner, None)
}

/// Variant of `rtp_autodetect` accepting an optional module instantiator hook.
pub fn rtp_autodetect_with(
    session: &mut VlcRtpSession,
    owner: &mut dyn VlcRtpPtOwner,
    mut instantiator: Option<&mut (dyn VlcRtpPtInstantiator + '_)>,
) -> VlcResult<usize> {
    let mut media = VlcSdpMedia {
        media_type: "audio".to_string(),
        port: 0,
        port_count: 1,
        proto: "RTP/AVP".to_string(),
        format: "0 3 8 10 11 12 14".to_string(),
        attrs: Vec::new(),
    };

    let mut total_errors =
        vlc_rtp_add_media_types_with(session, &media, owner, instantiator.as_deref_mut())?;
    media.media_type = "video".to_string();
    media.format = "32 33".to_string();
    total_errors += vlc_rtp_add_media_types_with(session, &media, owner, instantiator)?;
    Ok(total_errors)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    struct TestEs {
        sent: Rc<RefCell<Vec<VlcFrame>>>,
        destroyed: Rc<RefCell<bool>>,
    }

    impl VlcRtpEs for TestEs {
        fn destroy(&mut self) {
            *self.destroyed.borrow_mut() = true;
        }

        fn send(&mut self, block: VlcFrame) {
            self.sent.borrow_mut().push(block);
        }
    }

    struct RecordingOwner {
        requested: Vec<VlcEsFormat>,
        sent: Rc<RefCell<Vec<VlcFrame>>>,
        destroyed: Rc<RefCell<bool>>,
    }

    impl RecordingOwner {
        fn new() -> Self {
            Self {
                requested: Vec::new(),
                sent: Rc::new(RefCell::new(Vec::new())),
                destroyed: Rc::new(RefCell::new(false)),
            }
        }
    }

    impl VlcRtpPtOwner for RecordingOwner {
        fn request_es(
            &mut self,
            _pt: &VlcRtpPtMetadata,
            fmt: &VlcEsFormat,
        ) -> VlcResult<Box<dyn VlcRtpEs>> {
            self.requested.push(fmt.clone());
            Ok(Box::new(TestEs {
                sent: Rc::clone(&self.sent),
                destroyed: Rc::clone(&self.destroyed),
            }))
        }

        fn request_mux(
            &mut self,
            _pt: &VlcRtpPtMetadata,
            _name: &str,
        ) -> VlcResult<Box<dyn VlcRtpEs>> {
            Ok(vlc_rtp_es_dummy())
        }
    }

    #[test]
    fn test_default_payload_types_audio_and_video() {
        let mut audio_types: [VlcSdpPt; RTP_PAYLOAD_TYPE_COUNT] =
            std::array::from_fn(|_| VlcSdpPt::default());
        let audio_media = VlcSdpMedia {
            media_type: "audio".to_string(),
            ..Default::default()
        };
        vlc_rtp_set_default_types(&mut audio_types, &audio_media);

        assert_eq!(audio_types[0].name, "PCMU");
        assert_eq!(audio_types[0].clock_rate, 8000);
        assert_eq!(audio_types[0].channel_count, 1);
        assert_eq!(audio_types[3].name, "GSM");
        assert_eq!(audio_types[10].name, "L16");
        assert_eq!(audio_types[10].channel_count, 2);
        assert_eq!(audio_types[10].clock_rate, 44100);
        assert_eq!(audio_types[12].name, "QCELP");
        assert_eq!(audio_types[14].name, "MPA");
        assert_eq!(audio_types[14].clock_rate, 90000);
        assert_eq!(audio_types[33].name, "MP2T");

        let mut video_types: [VlcSdpPt; RTP_PAYLOAD_TYPE_COUNT] =
            std::array::from_fn(|_| VlcSdpPt::default());
        let video_media = VlcSdpMedia {
            media_type: "video".to_string(),
            ..Default::default()
        };
        vlc_rtp_set_default_types(&mut video_types, &video_media);

        assert_eq!(video_types[26].name, "JPEG");
        assert_eq!(video_types[32].name, "MPV");
        assert_eq!(video_types[33].name, "MP2T");
        assert_eq!(video_types[34].name, "H263");
        assert!(video_types[0].media_type.is_none());
    }

    #[test]
    fn test_add_media_types_rtpmap_fmtp_and_dedup() {
        let mut session = VlcRtpSession::new();
        let mut owner = RecordingOwner::new();
        let media = VlcSdpMedia {
            media_type: "audio".to_string(),
            port: 5004,
            port_count: 1,
            proto: "RTP/AVP".to_string(),
            format: "3 12 3 96 99".to_string(),
            attrs: vec![
                VlcSdpAttr::new("rtpmap", Some("96 GSM/8000/1".to_string())),
                VlcSdpAttr::new("fmtp", Some("96 mode=1".to_string())),
                VlcSdpAttr::new("rtpmap", Some("99 UNKNOWN/48000".to_string())),
            ],
        };

        let errors = vlc_rtp_add_media_types(&mut session, &media, &mut owner).unwrap();
        assert_eq!(errors, 1); // PT 99 unsupported
        assert_eq!(session.len(), 3); // PT 3, 12, 96 (duplicate 3 skipped)

        let pt96 = session.find_type(96).expect("PT 96 should be registered");
        assert_eq!(pt96.meta.name, "GSM");
        assert_eq!(pt96.meta.frequency, 8000);
        assert_eq!(pt96.meta.channel_count, 1);
        assert_eq!(pt96.meta.parameters.as_deref(), Some("mode=1"));
    }

    #[test]
    fn test_add_media_types_invalid_format_and_zero_clock() {
        let mut session = VlcRtpSession::new();
        let mut owner = RecordingOwner::new();

        let bad_fmt = VlcSdpMedia {
            media_type: "audio".to_string(),
            format: "3 abc".to_string(),
            ..Default::default()
        };
        assert!(matches!(
            vlc_rtp_add_media_types(&mut session, &bad_fmt, &mut owner),
            Err(VlcError::InvalidArg(_))
        ));

        let zero_clock = VlcSdpMedia {
            media_type: "audio".to_string(),
            format: "97".to_string(),
            attrs: vec![VlcSdpAttr::new("rtpmap", Some("97 GSM/0".to_string()))],
            ..Default::default()
        };
        let errors = vlc_rtp_add_media_types(&mut session, &zero_clock, &mut owner).unwrap();
        assert_eq!(errors, 1);
    }

    #[test]
    fn test_gsm_qcelp_decode_clears_dts_and_dummy_es() {
        let mut session = VlcRtpSession::new();
        let mut owner = RecordingOwner::new();
        let media = VlcSdpMedia {
            media_type: "audio".to_string(),
            format: "3 12".to_string(),
            ..Default::default()
        };
        let errors = vlc_rtp_add_media_types(&mut session, &media, &mut owner).unwrap();
        assert_eq!(errors, 0);

        let pt3 = session.find_type(3).unwrap();
        let mut state = pt3.begin(&mut owner).unwrap();
        assert_eq!(owner.requested.len(), 1);
        assert_eq!(owner.requested[0].category, EsCategory::Audio);
        assert_eq!(owner.requested[0].codec, VLC_CODEC_GSM);
        assert_eq!(owner.requested[0].audio_rate, 8000);
        assert_eq!(owner.requested[0].audio_physical_channels, AOUT_CHANS_MONO);

        let mut frame = VlcFrame::new(vec![0xAA, 0xBB]);
        frame.pts = 123_456;
        frame.dts = 99_999;
        pt3.decode(&mut *state, frame, &VlcRtpPktInfo { m: true });
        {
            let sent = owner.sent.borrow();
            assert_eq!(sent.len(), 1);
            assert_eq!(sent[0].dts, VLC_TICK_INVALID);
            assert_eq!(sent[0].pts, 123_456);
            assert_eq!(sent[0].data, vec![0xAA, 0xBB]);
        }
        pt3.end(state);
        assert!(*owner.destroyed.borrow());

        let pt12 = session.find_type(12).unwrap();
        let state12 = pt12.begin(&mut owner).unwrap();
        assert_eq!(owner.requested[1].codec, VLC_CODEC_QCELP);
        pt12.end(state12);

        let mut dummy = vlc_rtp_es_dummy();
        dummy.send(VlcFrame::new(vec![1, 2, 3]));
        dummy.destroy();
    }

    #[test]
    fn test_rtp_autodetect_registers_static_gsm_and_qcelp() {
        let mut session = VlcRtpSession::new();
        let mut owner = RecordingOwner::new();
        let errors = rtp_autodetect(&mut session, &mut owner).unwrap();

        // Audio "0 3 8 10 11 12 14" (3=GSM, 12=QCELP succeed; 5 fail) + Video "32 33" (2 fail) = 7
        assert_eq!(errors, 7);
        assert_eq!(session.len(), 2);
        assert_eq!(session.find_type(3).unwrap().meta.name, "GSM");
        assert_eq!(session.find_type(12).unwrap().meta.name, "QCELP");
    }

    #[test]
    fn test_add_type_rejects_duplicate_and_out_of_range_and_releases() {
        struct CountingOps {
            released: Rc<RefCell<usize>>,
        }

        impl VlcRtpPtOperations for CountingOps {
            fn release(&mut self, _pt: &VlcRtpPtMetadata) {
                *self.released.borrow_mut() += 1;
            }

            fn init(
                &self,
                _pt: &VlcRtpPtMetadata,
                _owner: &mut dyn VlcRtpPtOwner,
            ) -> VlcResult<Box<dyn Any>> {
                Ok(Box::new(()))
            }

            fn destroy(&self, _pt: &VlcRtpPtMetadata, _data: Box<dyn Any>) {}

            fn decode(
                &self,
                _pt: &VlcRtpPtMetadata,
                _data: &mut dyn Any,
                _block: VlcFrame,
                _info: &VlcRtpPktInfo,
            ) {
            }
        }

        struct CountingInstantiator {
            released: Rc<RefCell<usize>>,
        }

        impl VlcRtpPtInstantiator for CountingInstantiator {
            fn instantiate(&mut self, _desc: &VlcSdpPt) -> Option<Box<dyn VlcRtpPtOperations>> {
                Some(Box::new(CountingOps {
                    released: Rc::clone(&self.released),
                }))
            }
        }

        let released = Rc::new(RefCell::new(0));
        let mut inst = CountingInstantiator {
            released: Rc::clone(&released),
        };
        let desc = VlcSdpPt {
            media_type: Some("audio".to_string()),
            name: "PCMU".to_string(),
            clock_rate: 8000,
            channel_count: 1,
            parameters: None,
        };

        let mut session = VlcRtpSession::new();
        let mut pt1 = VlcRtpPt::create(&desc, Some(&mut inst)).unwrap();
        pt1.meta.number = 0;
        session.add_type(pt1).unwrap();

        let mut pt_dup = VlcRtpPt::create(&desc, Some(&mut inst)).unwrap();
        pt_dup.meta.number = 0;
        let err = session.add_type(pt_dup).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(msg) if msg.contains("duplicate RTP payload type 0")));
        assert_eq!(*released.borrow(), 1);

        let mut pt_oor = VlcRtpPt::create(&desc, Some(&mut inst)).unwrap();
        pt_oor.meta.number = 128;
        let err = session.add_type(pt_oor).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
        assert_eq!(*released.borrow(), 2);
    }

    #[test]
    fn test_autodetect_with_borrowed_instantiator() {
        struct RecordingInstantiator<'a> {
            seen: &'a mut Vec<String>,
        }

        impl VlcRtpPtInstantiator for RecordingInstantiator<'_> {
            fn instantiate(&mut self, desc: &VlcSdpPt) -> Option<Box<dyn VlcRtpPtOperations>> {
                self.seen.push(format!(
                    "{}/{}",
                    desc.media_type.as_deref().unwrap_or(""),
                    desc.name
                ));
                if desc.name == "MP2T" {
                    Some(Box::new(RtpAudioGsm))
                } else {
                    None
                }
            }
        }

        let mut seen = Vec::new();
        let mut inst = RecordingInstantiator { seen: &mut seen };
        let mut session = VlcRtpSession::new();
        let mut owner = RecordingOwner::new();

        let errors = rtp_autodetect_with(&mut session, &mut owner, Some(&mut inst)).unwrap();
        // Audio "0 3 8 10 11 12 14" (3, 12 built-in) + Video "32 33" (33 handled by inst) -> 6 errors
        assert_eq!(errors, 6);
        assert_eq!(session.len(), 3);
        assert_eq!(session.find_type(33).unwrap().meta.name, "MP2T");
        assert_eq!(seen.len(), 9);
        assert!(seen.contains(&"audio/PCMU".to_string()));
        assert!(seen.contains(&"video/MP2T".to_string()));
    }
}
