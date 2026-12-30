//! Pure-Rust port of `videolan/vlc` `modules/access/rtp/raw.c`
//! (Real-Time Protocol raw video payload format parser, RFC 4175).
//!
//! Preserves upstream LGPL-2.1-or-later / GPL-2.0-or-later provenance
//! (original copyright © 2022 Rémi Denis-Courmont).

use crate::prelude::*;

/// FourCC for RTP raw video (`VLC_CODEC_RTP_VIDEO_RAW` = `'R','T','P','V'`).
pub const VLC_CODEC_RTP_VIDEO_RAW: VlcFourcc = VlcFourcc::from_bytes(*b"RTPV");

/// Minimum valid RTP raw video payload length in bytes (extended seq + line header).
pub const RTP_RAW_MIN_PACKET_SIZE: usize = 8;

/// Length in bytes of the RFC 4175 extended sequence number header stripped per packet.
pub const RTP_RAW_EXT_SEQ_HEADER_LEN: usize = 2;

/// VLC module metadata matching `vlc_module_begin()` in `modules/access/rtp/raw.c`.
pub const MODULE_SHORTNAME: &str = "RTP raw";
pub const MODULE_DESCRIPTION: &str = "RTP raw video payload parser";
pub const MODULE_CAPABILITY: &str = "rtp parser";
pub const MODULE_SHORTCUT: &str = "video/raw";

/// Colorimetry parsed from RFC 4175 SDP `fmtp` `colorimetry` parameter (`enum vlc_rtp_colorimetry`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcRtpColorimetry {
    #[default]
    Unknown,
    Bt601_5,
    Bt709_2,
    Smpte240m,
}

/// Video color primaries (`video_color_primaries_t` from `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
    Fcc1953,
}

impl VideoColorPrimaries {
    /// Upstream alias `#define COLOR_PRIMARIES_SMTPE_240 COLOR_PRIMARIES_BT601_525`.
    pub const SMTPE_240: Self = Self::Bt601_525;
}

/// Video transfer function (`video_transfer_func_t` from `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

/// Video YCbCr color space (`video_color_space_t` from `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

impl VideoColorSpace {
    /// Upstream alias `#define COLOR_SPACE_SMPTE_240 COLOR_SPACE_SMPTE_170` (`COLOR_SPACE_BT601`).
    pub const SMPTE_240: Self = Self::Bt601;
}

/// Combined colorimetry tuple mapped onto `es_format_t.video`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VideoColorimetry {
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
}

impl VlcRtpColorimetry {
    /// Maps an RFC 4175 colorimetry tag to VLC `video_format_t` primaries, transfer, and space.
    pub const fn to_video_colorimetry(self) -> VideoColorimetry {
        match self {
            Self::Unknown => VideoColorimetry {
                primaries: VideoColorPrimaries::Undef,
                transfer: VideoTransferFunc::Undef,
                space: VideoColorSpace::Undef,
            },
            Self::Bt601_5 => VideoColorimetry {
                primaries: VideoColorPrimaries::Bt601_525,
                transfer: VideoTransferFunc::Bt709,
                space: VideoColorSpace::Bt601,
            },
            Self::Bt709_2 => VideoColorimetry {
                primaries: VideoColorPrimaries::Bt709,
                transfer: VideoTransferFunc::Bt709,
                space: VideoColorSpace::Bt709,
            },
            Self::Smpte240m => VideoColorimetry {
                primaries: VideoColorPrimaries::SMTPE_240,
                transfer: VideoTransferFunc::Smpte240,
                space: VideoColorSpace::SMPTE_240,
            },
        }
    }
}

/// SDP payload type description (`struct vlc_sdp_pt` from `rtp.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct SdpPayloadType {
    pub name: String,
    pub clock_rate: u32,
    pub channel_count: u8,
    pub parameters: Option<String>,
}

impl SdpPayloadType {
    /// Looks up a semicolon-delimited `a=fmtp` parameter (`vlc_sdp_fmtp_get_str`).
    pub fn fmtp_get_str(&self, name: &str) -> Option<&str> {
        let mut p = self.parameters.as_deref()?;
        loop {
            p = p.trim_start_matches(' ');
            if p.len() > name.len()
                && p.as_bytes()[..name.len()].eq_ignore_ascii_case(name.as_bytes())
                && p.as_bytes()[name.len()] == b'='
            {
                let val = &p[name.len() + 1..];
                return Some(val.split(';').next().unwrap_or(val));
            }
            match p.find(';') {
                Some(idx) => p = &p[idx + 1..],
                None => return None,
            }
        }
    }

    fn fmtp_get_u64(&self, name: &str) -> VlcResult<u64> {
        let raw = self
            .fmtp_get_str(name)
            .ok_or_else(|| VlcError::NotFound(format!("missing fmtp parameter {name}")))?;
        if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
            return Err(VlcError::InvalidArg(format!("invalid fmtp integer for {name}: {raw:?}")));
        }
        raw.parse::<u64>()
            .map_err(|_| VlcError::InvalidArg(format!("out-of-range fmtp integer for {name}: {raw:?}")))
    }

    /// Parses an unsigned 16-bit `fmtp` parameter (`vlc_sdp_fmtp_get_u16`).
    pub fn fmtp_get_u16(&self, name: &str) -> VlcResult<u16> {
        let v = self.fmtp_get_u64(name)?;
        u16::try_from(v)
            .map_err(|_| VlcError::InvalidArg(format!("fmtp parameter {name} exceeds u16: {v}")))
    }

    /// Parses an unsigned 8-bit `fmtp` parameter (`vlc_sdp_fmtp_get_u8`).
    pub fn fmtp_get_u8(&self, name: &str) -> VlcResult<u8> {
        let v = self.fmtp_get_u64(name)?;
        u8::try_from(v)
            .map_err(|_| VlcError::InvalidArg(format!("fmtp parameter {name} exceeds u8: {v}")))
    }
}

/// RTP packet header metadata passed to payload unwrap (`struct vlc_rtp_pktinfo`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct RtpPktInfo {
    /// M (marker) bit from the RTP header.
    pub m: bool,
}

/// Elementary stream format emitted by `rtp_raw_begin` (`es_format_t` subset).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RawVideoEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub width: u16,
    pub height: u16,
    pub depth: u8,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub sampling: String,
}

impl RawVideoEsFormat {
    /// Returns `strlen(sampling) + 1` matching upstream `fmt.i_extra`.
    pub fn extra_len_with_nul(&self) -> usize {
        self.sampling.len() + 1
    }

    /// Returns the NUL-terminated `sampling` bytes matching upstream `fmt.p_extra`.
    pub fn extra_bytes_with_nul(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(self.sampling.len() + 1);
        bytes.extend_from_slice(self.sampling.as_bytes());
        bytes.push(0);
        bytes
    }
}

/// Elementary stream sink equivalent to `struct vlc_rtp_es`.
pub trait RtpEsSink {
    fn send(&mut self, frame: VlcFrame);
}

/// RTP payload type owner equivalent to `struct vlc_rtp_pt_owner`.
pub trait RtpPtOwner {
    type Es: RtpEsSink;

    fn request_es(&mut self, fmt: &RawVideoEsFormat) -> Self::Es;
}

/// State for the `video/raw` RTP payload parser (`struct rtp_raw`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RtpRawParser {
    pub sampling: String,
    pub width: u16,
    pub height: u16,
    pub depth: u8,
    pub colorimetry: VlcRtpColorimetry,
    warnings: Vec<String>,
}

impl RtpRawParser {
    /// Opens and configures an RFC 4175 raw video RTP parser (`rtp_raw_open`).
    pub fn open(desc: &SdpPayloadType) -> VlcResult<Self> {
        if !desc.name.eq_ignore_ascii_case("raw") {
            return Err(VlcError::Unsupported(format!(
                "unsupported RTP payload format {:?}",
                desc.name
            )));
        }

        let sampling = desc
            .fmtp_get_str("sampling")
            .ok_or_else(|| VlcError::InvalidArg("missing parameters for raw video".to_owned()))?;
        let colorimetry_str = desc
            .fmtp_get_str("colorimetry")
            .ok_or_else(|| VlcError::InvalidArg("missing parameters for raw video".to_owned()))?;
        let width = desc
            .fmtp_get_u16("width")
            .map_err(|_| VlcError::InvalidArg("missing parameters for raw video".to_owned()))?;
        let height = desc
            .fmtp_get_u16("height")
            .map_err(|_| VlcError::InvalidArg("missing parameters for raw video".to_owned()))?;
        let depth = desc
            .fmtp_get_u8("depth")
            .map_err(|_| VlcError::InvalidArg("missing parameters for raw video".to_owned()))?;

        let mut warnings = Vec::new();
        let colorimetry = match colorimetry_str {
            "BT601-5" => VlcRtpColorimetry::Bt601_5,
            "BT709-2" => VlcRtpColorimetry::Bt709_2,
            "SMPTE240M" => VlcRtpColorimetry::Smpte240m,
            other => {
                warnings.push(format!("unknown colorimetry {other}"));
                VlcRtpColorimetry::Unknown
            }
        };

        Ok(Self {
            sampling: sampling.to_owned(),
            width,
            height,
            depth,
            colorimetry,
            warnings,
        })
    }

    /// Builds the elementary stream format descriptor (`rtp_raw_begin` setup).
    pub fn es_format(&self) -> RawVideoEsFormat {
        let color = self.colorimetry.to_video_colorimetry();
        RawVideoEsFormat {
            category: EsCategory::Video,
            codec: VLC_CODEC_RTP_VIDEO_RAW,
            width: self.width,
            height: self.height,
            depth: self.depth,
            primaries: color.primaries,
            transfer: color.transfer,
            space: color.space,
            sampling: self.sampling.clone(),
        }
    }

    /// Initializes per-source ES output (`rtp_raw_begin`).
    pub fn begin<O: RtpPtOwner>(&self, owner: &mut O) -> O::Es {
        let fmt = self.es_format();
        owner.request_es(&fmt)
    }

    /// Releases per-source ES output (`rtp_raw_end`).
    pub fn end<E: RtpEsSink>(&self, es: E) {
        drop(es);
    }

    /// Validates and strips the 2-byte extended sequence header from an RTP raw payload.
    pub fn unwrap_frame(&mut self, mut block: VlcFrame, info: &RtpPktInfo) -> VlcResult<VlcFrame> {
        if block.data.len() < RTP_RAW_MIN_PACKET_SIZE {
            let msg = format!("malformatted packet ({} bytes)", block.data.len());
            self.warnings.push(msg.clone());
            return Err(VlcError::InvalidArg(msg));
        }

        // NOTE: The M bit flags the last packet of a frame or field.
        // It is not currently needed for anything.
        let _ = info.m;

        // NOTE: The extended sequence header is ignored here. This would need to
        // be processed in the generic RTP code along the baseline sequence header.
        // We assume that reordering will not be too severe to need that.
        block.data.drain(..RTP_RAW_EXT_SEQ_HEADER_LEN);
        Ok(block)
    }

    /// Unwraps an RTP raw video packet and forwards it to `es`, dropping malformatted packets
    /// (`rtp_raw_unwrap`). Returns `true` if the packet was forwarded, `false` if dropped.
    pub fn unwrap_packet<E: RtpEsSink>(
        &mut self,
        es: &mut E,
        block: VlcFrame,
        info: &RtpPktInfo,
    ) -> bool {
        match self.unwrap_frame(block, info) {
            Ok(unwrapped) => {
                es.send(unwrapped);
                true
            }
            Err(_) => false,
        }
    }

    /// Returns accumulated diagnostic warnings emitted by `open` and `unwrap_*`.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestSink {
        frames: Vec<VlcFrame>,
    }

    impl RtpEsSink for TestSink {
        fn send(&mut self, frame: VlcFrame) {
            self.frames.push(frame);
        }
    }

    struct TestOwner {
        requested: Vec<RawVideoEsFormat>,
    }

    impl RtpPtOwner for TestOwner {
        type Es = TestSink;

        fn request_es(&mut self, fmt: &RawVideoEsFormat) -> Self::Es {
            self.requested.push(fmt.clone());
            TestSink { frames: Vec::new() }
        }
    }

    fn sample_sdp(params: &str) -> SdpPayloadType {
        SdpPayloadType {
            name: "RAW".to_owned(),
            clock_rate: 90_000,
            channel_count: 0,
            parameters: Some(params.to_owned()),
        }
    }

    #[test]
    fn open_parses_rfc4175_parameters_and_colorimetry() {
        let sdp = sample_sdp("sampling=YCbCr-4:2:2; width=1920; height=1080; depth=10; colorimetry=BT709-2");
        let parser = RtpRawParser::open(&sdp).expect("valid raw video fmtp");
        assert_eq!(parser.sampling, "YCbCr-4:2:2");
        assert_eq!(parser.width, 1920);
        assert_eq!(parser.height, 1080);
        assert_eq!(parser.depth, 10);
        assert_eq!(parser.colorimetry, VlcRtpColorimetry::Bt709_2);
        assert!(parser.warnings().is_empty());

        let mut owner = TestOwner { requested: Vec::new() };
        let es = parser.begin(&mut owner);
        assert_eq!(owner.requested.len(), 1);
        let fmt = &owner.requested[0];
        assert_eq!(fmt.category, EsCategory::Video);
        assert_eq!(fmt.codec, VLC_CODEC_RTP_VIDEO_RAW);
        assert_eq!(fmt.primaries, VideoColorPrimaries::Bt709);
        assert_eq!(fmt.transfer, VideoTransferFunc::Bt709);
        assert_eq!(fmt.space, VideoColorSpace::Bt709);
        assert_eq!(fmt.extra_len_with_nul(), "YCbCr-4:2:2".len() + 1);
        assert_eq!(fmt.extra_bytes_with_nul().last(), Some(&0));
        parser.end(es);
    }

    #[test]
    fn open_rejects_non_raw_and_missing_fields_and_warns_unknown_colorimetry() {
        let wrong_name = SdpPayloadType {
            name: "H264".to_owned(),
            ..sample_sdp("sampling=RGB; width=640; height=480; depth=8; colorimetry=BT601-5")
        };
        assert!(matches!(RtpRawParser::open(&wrong_name), Err(VlcError::Unsupported(_))));

        let missing_depth = sample_sdp("sampling=RGB; width=640; height=480; colorimetry=BT601-5");
        assert!(matches!(RtpRawParser::open(&missing_depth), Err(VlcError::InvalidArg(_))));

        let unknown_color = sample_sdp("sampling=RGB; width=640; height=480; depth=8; colorimetry=CUSTOM");
        let parser = RtpRawParser::open(&unknown_color).expect("unknown colorimetry should warn, not fail");
        assert_eq!(parser.colorimetry, VlcRtpColorimetry::Unknown);
        assert_eq!(parser.warnings(), &["unknown colorimetry CUSTOM"]);
        let fmt = parser.es_format();
        assert_eq!(fmt.primaries, VideoColorPrimaries::Undef);
        assert_eq!(fmt.transfer, VideoTransferFunc::Undef);
        assert_eq!(fmt.space, VideoColorSpace::Undef);
    }

    #[test]
    fn unwrap_drops_short_packets_and_strips_extended_sequence_header() {
        let sdp = sample_sdp("sampling=YCbCr-4:2:2; width=1280; height=720; depth=8; colorimetry=BT601-5");
        let mut parser = RtpRawParser::open(&sdp).unwrap();
        let mut owner = TestOwner { requested: Vec::new() };
        let mut es = parser.begin(&mut owner);

        // Packets shorter than 8 bytes are dropped with a warning.
        let short_pkt = VlcFrame::new(vec![0u8; 7]);
        assert!(!parser.unwrap_packet(&mut es, short_pkt, &RtpPktInfo { m: false }));
        assert!(es.frames.is_empty());
        assert_eq!(parser.warnings().len(), 1);

        // Valid packet (>= 8 bytes) has its 2-byte extended sequence header stripped.
        let mut valid_pkt = VlcFrame::new(vec![0xAA, 0xBB, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06]);
        valid_pkt.pts = VLC_TICK_0 + 1000;
        assert!(parser.unwrap_packet(&mut es, valid_pkt, &RtpPktInfo { m: true }));
        assert_eq!(es.frames.len(), 1);
        assert_eq!(es.frames[0].data, vec![0x01, 0x02, 0x03, 0x04, 0x05, 0x06]);
        assert_eq!(es.frames[0].pts, VLC_TICK_0 + 1000);
        parser.end(es);
    }

    #[test]
    fn colorimetry_bt601_and_smpte240m_mapping() {
        let c601 = VlcRtpColorimetry::Bt601_5.to_video_colorimetry();
        assert_eq!(c601.primaries, VideoColorPrimaries::Bt601_525);
        assert_eq!(c601.transfer, VideoTransferFunc::Bt709);
        assert_eq!(c601.space, VideoColorSpace::Bt601);

        let c240 = VlcRtpColorimetry::Smpte240m.to_video_colorimetry();
        assert_eq!(c240.primaries, VideoColorPrimaries::SMTPE_240);
        assert_eq!(c240.transfer, VideoTransferFunc::Smpte240);
        assert_eq!(c240.space, VideoColorSpace::SMPTE_240);
    }
}
