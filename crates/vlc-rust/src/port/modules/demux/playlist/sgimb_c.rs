//! Pure-Rust port of `videolan/vlc` `modules/demux/playlist/sgimb.c`.
//!
//! Original C module:
//! - File: `modules/demux/playlist/sgimb.c` (Kasenna MediaBase `.sgimb` meta-demux)
//! - Copyright (C) 2004 VLC authors and VideoLAN
//! - Author: Derk-Jan Hartman
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::io::{BufRead, BufReader, Cursor};

use crate::prelude::*;

/// Maximum number of bytes peeked from the stream header when probing for SGIMB.
pub const MAX_LINE: usize = 1024;

/// Header magic key probed in the first [`MAX_LINE`] bytes of the stream.
pub const SGIMB_PROBE_KEY: &str = "sgiNameServerHost=";

/// Default TCP port used for RTSP communication when `sgiRtspPort=` is omitted or non-positive.
pub const DEFAULT_RTSP_PORT: i32 = 554;

/// Default RTSP caching duration in milliseconds added for non-multicast streams.
pub const DEFAULT_RTSP_CACHING_MS: i32 = 5000;

/// MTU padding added to `sgiPacketSize=` for multicast streams.
pub const SGIMB_MTU_OFFSET: i32 = 1000;

/// Input item option flag matching VLC's `VLC_INPUT_OPTION_TRUSTED`.
pub const VLC_INPUT_OPTION_TRUSTED: u32 = 0x2;

/// An option attached to a parsed playlist [`InputItem`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputOption {
    pub value: String,
    pub flags: u32,
}

impl InputOption {
    pub fn trusted(value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            flags: VLC_INPUT_OPTION_TRUSTED,
        }
    }
}

/// Playlist entry produced by the SGIMB demuxer (mirrors VLC `input_item_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputItem {
    pub uri: String,
    pub name: String,
    pub duration: VlcTick,
    pub options: Vec<InputOption>,
}

impl InputItem {
    pub fn new_stream(
        uri: impl Into<String>,
        name: impl Into<String>,
        duration: VlcTick,
    ) -> Self {
        Self {
            uri: uri.into(),
            name: name.into(),
            duration,
            options: Vec::new(),
        }
    }

    pub fn add_option(&mut self, option: impl Into<String>, flags: u32) {
        self.options.push(InputOption {
            value: option.into(),
            flags,
        });
    }
}

/// Container node holding parsed playlist items (mirrors VLC `input_item_node_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InputItemNode {
    pub items: Vec<InputItem>,
}

impl InputItemNode {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn append_item(&mut self, item: InputItem) {
        self.items.push(item);
    }
}

/// Internal state for the Kasenna MediaBase SGIMB meta-demuxer (`demux_sys_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DemuxSys {
    /// `Stream=` or `sgiQTFileBegin` RTSP link, or synthesized multicast/RTSP URI.
    pub uri: Option<String>,
    /// `sgiNameServerHost=`
    pub server: Option<String>,
    /// `sgiMovieName=`
    pub location: Option<String>,
    /// `sgiShowingName=`
    pub name: Option<String>,
    /// `sgiUserAccount=`
    pub user: Option<String>,
    /// `sgiUserPassword=`
    pub password: Option<String>,
    /// `sgiMulticastAddress=`
    pub mcast_ip: Option<String>,
    /// `sgiMulticastPort=`
    pub mcast_port: i32,
    /// `sgiPacketSize=`
    pub packet_size: i32,
    /// `sgiDuration=` (converted from microseconds to [`VlcTick`]).
    pub duration: VlcTick,
    /// `sgiRtspPort=`
    pub port: i32,
    /// `sgiSid=`
    pub sid: i32,
    /// `DeliveryService=cds`
    pub concert: bool,
    /// Kasenna-style RTSP flag (set when `sgiFormatName=` does not contain `"MPEG-4"`).
    pub rtsp_kasenna: bool,
}

/// SGIMB playlist demuxer instance.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SgimbDemux {
    pub sys: DemuxSys,
}

impl SgimbDemux {
    /// Probes stream header bytes (`Import_SGIMB`) and initializes a [`SgimbDemux`] on match.
    pub fn open(peek: &[u8]) -> VlcResult<Self> {
        if probe_sgimb(peek) {
            Ok(Self::default())
        } else {
            Err(VlcError::Generic(
                "stream does not contain SGIMB sgiNameServerHost header".to_owned(),
            ))
        }
    }

    /// Parses a single SGIMB playlist line (`ParseLine`).
    ///
    /// Returns `true` if a recognized directive was processed, or `false` if the line
    /// was ignored or malformed (e.g. `Stream="` without a closing quote).
    pub fn parse_line(&mut self, line: &str) -> bool {
        let bol = line.trim_start_matches([' ', '\t', '\n', '\r']);

        if let Some(rest) = strip_prefix_ascii_ci(bol, "rtsp://") {
            let _ = rest;
            self.sys.uri = Some(bol.to_owned());
        } else if let Some(after_stream) = strip_prefix_ascii_ci(bol, "Stream=\"") {
            let Some(quote_idx) = after_stream.rfind('"') else {
                return false;
            };
            let raw_uri = &after_stream[..quote_idx];
            // Cheat around xdma:// links, which work the same as rtsp:// for our purposes.
            let normalized = if let Some(suffix) = strip_prefix_ascii_ci(raw_uri, "xdma://") {
                format!("rtsp://{suffix}")
            } else {
                raw_uri.to_owned()
            };
            self.sys.uri = Some(normalized);
        } else if let Some(val) = strip_prefix_ascii_ci(bol, "sgiNameServerHost=") {
            self.sys.server = Some(val.to_owned());
        } else if let Some(val) = strip_prefix_ascii_ci(bol, "sgiMovieName=") {
            self.sys.location = Some(val.to_owned());
        } else if let Some(val) = strip_prefix_ascii_ci(bol, "sgiUserAccount=") {
            self.sys.user = Some(val.to_owned());
        } else if let Some(val) = strip_prefix_ascii_ci(bol, "sgiUserPassword=") {
            self.sys.password = Some(val.to_owned());
        } else if let Some(val) = strip_prefix_ascii_ci(bol, "sgiShowingName=") {
            self.sys.name = Some(val.to_owned());
        } else if let Some(val) = strip_prefix_ascii_ci(bol, "sgiFormatName=") {
            if !contains_ascii_ci(val, "MPEG-4") {
                self.sys.rtsp_kasenna = true;
            }
        } else if let Some(val) = strip_prefix_ascii_ci(bol, "sgiMulticastAddress=") {
            self.sys.mcast_ip = Some(val.to_owned());
        } else if let Some(val) = strip_prefix_ascii_ci(bol, "sgiMulticastPort=") {
            self.sys.mcast_port = parse_c_strtol(val) as i32;
        } else if let Some(val) = strip_prefix_ascii_ci(bol, "sgiPacketSize=") {
            self.sys.packet_size = parse_c_strtol(val) as i32;
        } else if let Some(val) = strip_prefix_ascii_ci(bol, "sgiDuration=") {
            self.sys.duration = vlc_tick_from_us(parse_c_strtol(val));
        } else if let Some(val) = strip_prefix_ascii_ci(bol, "sgiRtspPort=") {
            self.sys.port = parse_c_strtol(val) as i32;
        } else if let Some(val) = strip_prefix_ascii_ci(bol, "sgiSid=") {
            self.sys.sid = parse_c_strtol(val) as i32;
        } else if strip_prefix_ascii_ci(bol, "DeliveryService=cds").is_some() {
            self.sys.concert = true;
        } else {
            return false;
        }

        true
    }

    /// Reads an SGIMB stream from a buffered reader and appends the resolved [`InputItem`] to `node`.
    pub fn read_dir<R: BufRead>(&mut self, mut reader: R, node: &mut InputItemNode) -> VlcResult<()> {
        let mut raw_line = Vec::new();
        loop {
            raw_line.clear();
            let n = reader
                .read_until(b'\n', &mut raw_line)
                .map_err(|e| VlcError::Io(e.to_string()))?;
            if n == 0 {
                break;
            }
            while matches!(raw_line.last(), Some(b'\n' | b'\r')) {
                raw_line.pop();
            }
            let line = String::from_utf8_lossy(&raw_line);
            self.parse_line(&line);
        }

        self.finalize_item(node)
    }

    /// Reads an SGIMB document from raw bytes and appends the resolved [`InputItem`] to `node`.
    pub fn read_dir_bytes(&mut self, data: &[u8], node: &mut InputItemNode) -> VlcResult<()> {
        self.read_dir(BufReader::new(Cursor::new(data)), node)
    }

    /// Finalizes URI resolution, options, and playlist item emission after all lines are parsed.
    pub fn finalize_item(&mut self, node: &mut InputItemNode) -> VlcResult<()> {
        if let Some(mcast_ip) = self.sys.mcast_ip.as_deref() {
            // Definitely a scheduled multicast session; ignore whether it is live or not.
            self.sys.uri = Some(format!("udp://@{mcast_ip}:{}", self.sys.mcast_port));
        }

        if self.sys.uri.is_none() {
            if let (Some(server), Some(location)) =
                (self.sys.server.as_deref(), self.sys.location.as_deref())
            {
                let port = if self.sys.port > 0 {
                    self.sys.port
                } else {
                    DEFAULT_RTSP_PORT
                };
                self.sys.uri = Some(format!("rtsp://{server}:{port}{location}"));
            }
        }

        if self.sys.concert {
            // Definitely a simulcasted scheduled stream.
            let Some(base_uri) = self.sys.uri.as_deref() else {
                return Err(VlcError::Generic("no URI was found".to_owned()));
            };
            self.sys.uri = Some(format!(
                "{base_uri}%3FMeDiAbAsEshowingId={}%26MeDiAbAsEconcert%3FMeDiAbAsE",
                self.sys.sid
            ));
        }

        let Some(uri) = self.sys.uri.clone() else {
            return Err(VlcError::Generic(
                "A valid playlistitem could not be created".to_owned(),
            ));
        };

        let title = self.sys.name.clone().unwrap_or_else(|| uri.clone());
        let mut child = InputItem::new_stream(uri, title, self.sys.duration);

        if self.sys.packet_size != 0 && self.sys.mcast_ip.is_some() {
            self.sys.packet_size = self.sys.packet_size.saturating_add(SGIMB_MTU_OFFSET);
            child.add_option(
                format!("mtu={}", self.sys.packet_size),
                VLC_INPUT_OPTION_TRUSTED,
            );
        }

        if self.sys.mcast_ip.is_none() {
            child.add_option(
                format!("rtsp-caching={DEFAULT_RTSP_CACHING_MS}"),
                VLC_INPUT_OPTION_TRUSTED,
            );
        }

        if self.sys.mcast_ip.is_none() && self.sys.rtsp_kasenna {
            child.add_option("rtsp-kasenna", VLC_INPUT_OPTION_TRUSTED);
        }

        node.append_item(child);
        Ok(())
    }
}

/// Checks whether the initial bytes (up to [`MAX_LINE`]) contain `sgiNameServerHost=`
/// (case-insensitive), matching `Import_SGIMB`.
pub fn probe_sgimb(peek: &[u8]) -> bool {
    let needle = SGIMB_PROBE_KEY.as_bytes();
    let window = &peek[..peek.len().min(MAX_LINE)];
    if window.len() <= needle.len() {
        return false;
    }
    window
        .windows(needle.len())
        .any(|slice| slice.eq_ignore_ascii_case(needle))
}

/// Convenience helper to probe and parse a complete SGIMB playlist buffer.
pub fn parse_sgimb(data: &[u8]) -> VlcResult<InputItemNode> {
    let mut demux = SgimbDemux::open(data)?;
    let mut node = InputItemNode::new();
    demux.read_dir_bytes(data, &mut node)?;
    Ok(node)
}

#[inline]
const fn vlc_tick_from_us(us: i64) -> VlcTick {
    us.saturating_mul(CLOCK_FREQ / 1_000_000)
}

fn strip_prefix_ascii_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let p_bytes = prefix.as_bytes();
    if s.as_bytes()
        .get(..p_bytes.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(p_bytes))
    {
        Some(&s[p_bytes.len()..])
    } else {
        None
    }
}

fn contains_ascii_ci(haystack: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return true;
    }
    let n_bytes = needle.as_bytes();
    haystack
        .as_bytes()
        .windows(n_bytes.len())
        .any(|w| w.eq_ignore_ascii_case(n_bytes))
}

/// Faithful safe-Rust equivalent of C `strtol(s, NULL, 0)`.
fn parse_c_strtol(s: &str) -> i64 {
    let bytes = s.as_bytes();
    let mut i = 0;

    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c) {
        i += 1;
    }

    let mut neg = false;
    if i < bytes.len() {
        if bytes[i] == b'-' {
            neg = true;
            i += 1;
        } else if bytes[i] == b'+' {
            i += 1;
        }
    }

    let radix: u64 = if i + 1 < bytes.len()
        && bytes[i] == b'0'
        && matches!(bytes[i + 1], b'x' | b'X')
        && bytes.get(i + 2).is_some_and(|b| b.is_ascii_hexdigit())
    {
        i += 2;
        16
    } else if i < bytes.len() && bytes[i] == b'0' {
        8
    } else {
        10
    };

    let mut acc: u64 = 0;
    let mut any_digit = false;
    let limit = if neg {
        (i64::MAX as u64) + 1
    } else {
        i64::MAX as u64
    };

    while i < bytes.len() {
        let Some(d) = (bytes[i] as char).to_digit(radix as u32) else {
            break;
        };
        any_digit = true;
        acc = acc
            .saturating_mul(radix)
            .saturating_add(u64::from(d))
            .min(limit);
        i += 1;
    }

    if !any_digit {
        return 0;
    }

    if neg {
        if acc >= (i64::MAX as u64) + 1 {
            i64::MIN
        } else {
            -(acc as i64)
        }
    } else {
        acc as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_matches_case_insensitive_within_max_line() {
        assert!(!probe_sgimb(b"sgiNameServerHost="));
        assert!(probe_sgimb(b"sgiNameServerHost=host.example.com"));
        assert!(probe_sgimb(b"  SGINAMESERVERHOST=host.example.com"));

        let mut beyond_max_line = vec![b' '; MAX_LINE];
        beyond_max_line.extend_from_slice(b"sgiNameServerHost=host.example.com");
        assert!(!probe_sgimb(&beyond_max_line));
    }

    #[test]
    fn parse_vod_xdma_and_kasenna_options() {
        let sgimb = b"\
sgiNameServerHost=vod.example.com\r\n\
Stream=\"xdma://vod.example.com/demo/movie.mpg\"\r\n\
sgiMovieName=/demo/movie.mpg\r\n\
sgiFormatName=MPEG-2\r\n\
sgiDuration=378345000\r\n\
sgiShowingName=Demo Movie\r\n";

        let node = parse_sgimb(sgimb).expect("valid sgimb");
        assert_eq!(node.items.len(), 1);
        let item = &node.items[0];
        assert_eq!(item.uri, "rtsp://vod.example.com/demo/movie.mpg");
        assert_eq!(item.name, "Demo Movie");
        assert_eq!(item.duration, 378_345_000);
        assert_eq!(
            item.options,
            vec![
                InputOption::trusted("rtsp-caching=5000"),
                InputOption::trusted("rtsp-kasenna"),
            ]
        );
    }

    #[test]
    fn parse_multicast_mpeg4_overrides_uri_and_adds_mtu() {
        let sgimb = b"\
sgiNameServerHost=mcast.example.com\n\
sgiFormatName=PARTNER_41_MPEG-4\n\
sgiMulticastAddress=233.81.233.15\n\
sgiMulticastPort=1234\n\
sgiPacketSize=16384\n\
rtsp://mcast.example.com/ignored.mpg\n";

        let node = parse_sgimb(sgimb).expect("valid multicast sgimb");
        let item = &node.items[0];
        assert_eq!(item.uri, "udp://@233.81.233.15:1234");
        assert_eq!(item.name, "udp://@233.81.233.15:1234");
        assert_eq!(item.options, vec![InputOption::trusted("mtu=17384")]);
    }

    #[test]
    fn parse_cds_concert_synthesizes_rtsp_and_appends_sid() {
        let sgimb = b"\
sgiNameServerHost=cds.example.com\n\
sgiMovieName=/live/concert.mpg\n\
sgiRtspPort=1554\n\
sgiSid=2311\n\
DeliveryService=cds\n";

        let node = parse_sgimb(sgimb).expect("valid cds concert sgimb");
        let item = &node.items[0];
        assert_eq!(
            item.uri,
            "rtsp://cds.example.com:1554/live/concert.mpg%3FMeDiAbAsEshowingId=2311%26MeDiAbAsEconcert%3FMeDiAbAsE"
        );
        assert_eq!(
            item.options,
            vec![InputOption::trusted("rtsp-caching=5000")]
        );
    }

    #[test]
    fn missing_uri_returns_error() {
        let sgimb = b"sgiNameServerHost=onlyhost.example.com\nDeliveryService=cds\n";
        let err = parse_sgimb(sgimb).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }
}
