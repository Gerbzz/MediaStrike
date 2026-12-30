//! Pure-Rust port of `videolan/vlc` `modules/video_output/flaschen.c`.
//!
//! Upstream provenance:
//! - Source: `modules/video_output/flaschen.c` (Flaschen-Taschen video output display)
//! - Protocol reference: <https://github.com/hzeller/flaschen-taschen>
//! - Copyright (C) 2000-2009 VLC authors and VideoLAN
//! - Copyright (C) 2016 François Revol <revol@free.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements the Flaschen-Taschen UDP PPM (`P6`) video output
//! display: negotiating `RGB24` (`RV24`) video dimensions, formatting optional
//! `#FT: x y z` tile-offset headers, packing pitched pixel rows into a single
//! datagram, and transmitting frames over UDP.

use std::collections::HashMap;
use std::io;
use std::net::{SocketAddr, ToSocketAddrs, UdpSocket};

use crate::prelude::*;

/// Module metadata mirroring `vlc_module_begin()` in `flaschen.c`.
pub const MODULE_SHORTNAME: &str = "Flaschen";
pub const MODULE_DESCRIPTION: &str = "Flaschen-Taschen video output";
pub const MODULE_SHORTCUT: &str = "flaschen";

/// Default UDP port for Flaschen-Taschen displays (`const unsigned port = 1337`).
pub const FLASCHEN_DEFAULT_PORT: u16 = 1337;

/// Default display dimensions and tile offsets declared by the VLC module options.
pub const FLASCHEN_DEFAULT_WIDTH: u32 = 25;
pub const FLASCHEN_DEFAULT_HEIGHT: u32 = 20;
pub const FLASCHEN_DEFAULT_OFFSET_X: i32 = 0;
pub const FLASCHEN_DEFAULT_OFFSET_Y: i32 = 0;
pub const FLASCHEN_DEFAULT_OFFSET_Z: i32 = 0;

/// VLC option names for `var_Inherit*` configuration lookup.
pub const CFG_DISPLAY: &str = "flaschen-display";
pub const CFG_WIDTH: &str = "flaschen-width";
pub const CFG_HEIGHT: &str = "flaschen-height";
pub const CFG_OFFSET_X: &str = "flaschen-offset-x";
pub const CFG_OFFSET_Y: &str = "flaschen-offset-y";
pub const CFG_OFFSET_Z: &str = "flaschen-offset-z";

/// `VLC_CODEC_RGB24` (`'R','V','2','4'`).
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");

/// Video orientation mirroring `video_orientation_t` (`ORIENT_NORMAL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Rotated90,
    Rotated180,
    Rotated270,
    HFlipped,
    VFlipped,
    Transposed,
    AntiTransposed,
}

/// Video format descriptor mirroring the `video_format_t` fields used by `flaschen.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FlaschenVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub orientation: VideoOrientation,
}

impl Default for FlaschenVideoFormat {
    fn default() -> Self {
        Self {
            chroma: VLC_CODEC_RGB24,
            width: FLASCHEN_DEFAULT_WIDTH,
            height: FLASCHEN_DEFAULT_HEIGHT,
            visible_width: FLASCHEN_DEFAULT_WIDTH,
            visible_height: FLASCHEN_DEFAULT_HEIGHT,
            orientation: VideoOrientation::Normal,
        }
    }
}

/// Pitched RGB24 picture plane mirroring `picture_t` / `plane_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FlaschenPicture {
    pub format: FlaschenVideoFormat,
    pub pixels: Vec<u8>,
    pub pitch: usize,
}

impl FlaschenPicture {
    /// Creates a new pitched `RGB24` picture buffer, validating plane sizing.
    pub fn new(format: FlaschenVideoFormat, pixels: Vec<u8>, pitch: usize) -> VlcResult<Self> {
        validate_picture_layout(&format, pixels.len(), pitch)?;
        Ok(Self {
            format,
            pixels,
            pitch,
        })
    }

    /// Creates a tightly packed `RGB24` picture filled with zero bytes.
    pub fn new_packed(width: u32, height: u32) -> VlcResult<Self> {
        let pitch = (width as usize)
            .checked_mul(3)
            .ok_or_else(|| VlcError::InvalidArg("picture row size overflow".into()))?;
        let total = pitch
            .checked_mul(height as usize)
            .ok_or_else(|| VlcError::InvalidArg("picture buffer size overflow".into()))?;
        let format = FlaschenVideoFormat {
            chroma: VLC_CODEC_RGB24,
            width,
            height,
            visible_width: width,
            visible_height: height,
            orientation: VideoOrientation::Normal,
        };
        Ok(Self {
            format,
            pixels: vec![0u8; total],
            pitch,
        })
    }
}

/// Configuration parameters mirroring VLC's `flaschen-*` module variables.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FlaschenConfig {
    pub display: Option<String>,
    pub width: u32,
    pub height: u32,
    pub offset_x: i32,
    pub offset_y: i32,
    pub offset_z: i32,
    pub port: u16,
}

impl Default for FlaschenConfig {
    fn default() -> Self {
        Self {
            display: None,
            width: FLASCHEN_DEFAULT_WIDTH,
            height: FLASCHEN_DEFAULT_HEIGHT,
            offset_x: FLASCHEN_DEFAULT_OFFSET_X,
            offset_y: FLASCHEN_DEFAULT_OFFSET_Y,
            offset_z: FLASCHEN_DEFAULT_OFFSET_Z,
            port: FLASCHEN_DEFAULT_PORT,
        }
    }
}

impl FlaschenConfig {
    /// Populates configuration from a VLC variable map (`var_Inherit*` equivalent).
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        let mut cfg = Self::default();

        if let Some(val) = vars.get(CFG_DISPLAY) {
            match val {
                VlcValue::String(s) => {
                    if !s.is_empty() {
                        cfg.display = Some(s.clone());
                    }
                }
                VlcValue::Void => cfg.display = None,
                _ => return Err(VlcError::BadVar),
            }
        }

        cfg.width = inherit_u32(vars, CFG_WIDTH, FLASCHEN_DEFAULT_WIDTH)?;
        cfg.height = inherit_u32(vars, CFG_HEIGHT, FLASCHEN_DEFAULT_HEIGHT)?;
        cfg.offset_x = inherit_i32(vars, CFG_OFFSET_X, FLASCHEN_DEFAULT_OFFSET_X)?;
        cfg.offset_y = inherit_i32(vars, CFG_OFFSET_Y, FLASCHEN_DEFAULT_OFFSET_Y)?;
        cfg.offset_z = inherit_i32(vars, CFG_OFFSET_Z, FLASCHEN_DEFAULT_OFFSET_Z)?;
        Ok(cfg)
    }
}

fn inherit_i32(vars: &HashMap<String, VlcValue>, key: &str, default: i32) -> VlcResult<i32> {
    match vars.get(key) {
        None => Ok(default),
        Some(VlcValue::Int(v)) => i32::try_from(*v)
            .map_err(|_| VlcError::InvalidArg(format!("{key} value {v} out of i32 range"))),
        Some(_) => Err(VlcError::BadVar),
    }
}

fn inherit_u32(vars: &HashMap<String, VlcValue>, key: &str, default: u32) -> VlcResult<u32> {
    match vars.get(key) {
        None => Ok(default),
        Some(VlcValue::Int(v)) => u32::try_from(*v)
            .map_err(|_| VlcError::InvalidArg(format!("{key} value {v} must be non-negative"))),
        Some(_) => Err(VlcError::BadVar),
    }
}

/// Transport abstraction for sending assembled Flaschen-Taschen UDP datagrams.
pub trait FlaschenTransport {
    fn send_datagram(&mut self, data: &[u8]) -> VlcResult<usize>;
}

/// Connected `std::net::UdpSocket` transport used by `FlaschenDisplay::open`.
#[derive(Debug)]
pub struct UdpTransport {
    socket: UdpSocket,
}

impl UdpTransport {
    /// Connects a UDP socket to `host:port` (mirroring `net_ConnectDgram` in `flaschen.c`).
    pub fn connect(host: &str, port: u16) -> VlcResult<Self> {
        let mut addrs = (host, port)
            .to_socket_addrs()
            .map_err(|e| VlcError::Io(format!("cannot resolve UDP target {host}:{port}: {e}")))?;

        let target = addrs
            .next()
            .ok_or_else(|| VlcError::NotFound(format!("no addresses resolved for {host}:{port}")))?;

        let bind_addr: SocketAddr = match target {
            SocketAddr::V4(_) => ([0, 0, 0, 0], 0).into(),
            SocketAddr::V6(_) => ([0u16; 8], 0).into(),
        };

        let socket = UdpSocket::bind(bind_addr).map_err(|e| {
            VlcError::Io(format!(
                "cannot create UDP socket for {host} port {port}: {e}"
            ))
        })?;

        socket.connect(target).map_err(|e| {
            VlcError::Io(format!(
                "cannot connect UDP socket to {host} port {port}: {e}"
            ))
        })?;

        Ok(Self { socket })
    }

    /// Returns the connected peer address.
    pub fn peer_addr(&self) -> io::Result<SocketAddr> {
        self.socket.peer_addr()
    }
}

impl FlaschenTransport for UdpTransport {
    fn send_datagram(&mut self, data: &[u8]) -> VlcResult<usize> {
        self.socket
            .send(data)
            .map_err(|e| VlcError::Io(format!("sendmsg: error {e} in vout display flaschen")))
    }
}

/// Active Flaschen-Taschen video output display (`vout_display_sys_t`).
#[derive(Debug)]
pub struct FlaschenDisplay<T: FlaschenTransport = UdpTransport> {
    transport: T,
    config: FlaschenConfig,
    tx_buf: Vec<u8>,
}

impl FlaschenDisplay<UdpTransport> {
    /// Opens a Flaschen-Taschen display over UDP and negotiates `fmtp` (`Open` in `flaschen.c`).
    pub fn open(config: FlaschenConfig, fmtp: &mut FlaschenVideoFormat) -> VlcResult<Self> {
        let host = config
            .display
            .as_deref()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| VlcError::Generic("missing flaschen-display".into()))?;

        let transport = UdpTransport::connect(host, config.port)?;
        Self::open_with_transport(config, fmtp, transport)
    }
}

impl<T: FlaschenTransport> FlaschenDisplay<T> {
    /// Opens a display using a caller-supplied transport and updates `fmtp` to `RGB24`.
    pub fn open_with_transport(
        config: FlaschenConfig,
        fmtp: &mut FlaschenVideoFormat,
        transport: T,
    ) -> VlcResult<Self> {
        if config.display.as_deref().is_none_or(str::is_empty) {
            return Err(VlcError::Generic("missing flaschen-display".into()));
        }

        negotiate_format(&config, fmtp);

        Ok(Self {
            transport,
            config,
            tx_buf: Vec::new(),
        })
    }

    /// Updates tile offsets (`flaschen-offset-{x,y,z}`).
    pub fn set_offsets(&mut self, offset_x: i32, offset_y: i32, offset_z: i32) {
        self.config.offset_x = offset_x;
        self.config.offset_y = offset_y;
        self.config.offset_z = offset_z;
    }

    /// Returns the active display configuration.
    pub fn config(&self) -> &FlaschenConfig {
        &self.config
    }

    /// Returns a reference to the underlying transport.
    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// Formats and transmits a single frame (`Display` in `flaschen.c`).
    pub fn display(&mut self, picture: &FlaschenPicture) -> VlcResult<usize> {
        encode_flaschen_packet_into(
            &picture.format,
            &picture.pixels,
            picture.pitch,
            self.config.offset_x,
            self.config.offset_y,
            self.config.offset_z,
            &mut self.tx_buf,
        )?;

        let sent = self.transport.send_datagram(&self.tx_buf)?;
        if sent < self.tx_buf.len() {
            return Err(VlcError::Io(format!(
                "sendmsg only sent {sent} bytes in vout display flaschen"
            )));
        }
        Ok(sent)
    }

    /// Releases the display and returns the underlying transport (`Close` in `flaschen.c`).
    pub fn close(self) -> T {
        self.transport
    }
}

/// Applies the `flaschen.c` video format negotiation (`RGB24`, configured width/height, normal orientation).
pub fn negotiate_format(config: &FlaschenConfig, fmtp: &mut FlaschenVideoFormat) {
    fmtp.chroma = VLC_CODEC_RGB24;
    fmtp.width = config.width;
    fmtp.height = config.height;
    fmtp.visible_width = config.width;
    fmtp.visible_height = config.height;
    fmtp.orientation = VideoOrientation::Normal;
}

/// Formats the Flaschen-Taschen PPM (`P6`) header, including `#FT: x y z` when any offset is non-zero.
pub fn format_ppm_header(
    width: u32,
    height: u32,
    offset_x: i32,
    offset_y: i32,
    offset_z: i32,
) -> String {
    if offset_x != 0 || offset_y != 0 || offset_z != 0 {
        format!("P6\n{width} {height}\n#FT: {offset_x} {offset_y} {offset_z}\n255\n")
    } else {
        format!("P6\n{width} {height}\n255\n")
    }
}

/// Validates that `pixels_len` and `pitch` accommodate `format.height` rows of `RGB24` pixels.
pub fn validate_picture_layout(
    format: &FlaschenVideoFormat,
    pixels_len: usize,
    pitch: usize,
) -> VlcResult<()> {
    if format.chroma != VLC_CODEC_RGB24 {
        return Err(VlcError::Unsupported(format!(
            "unsupported chroma {} (expected RV24)",
            format.chroma
        )));
    }
    let row_bytes = (format.width as usize)
        .checked_mul(3)
        .ok_or_else(|| VlcError::InvalidArg("row byte count overflow".into()))?;
    if format.height == 0 || row_bytes == 0 {
        return Ok(());
    }
    if pitch < row_bytes {
        return Err(VlcError::InvalidArg(format!(
            "pitch {pitch} smaller than RGB24 row width {row_bytes}"
        )));
    }
    let required = (format.height as usize - 1)
        .checked_mul(pitch)
        .and_then(|offset| offset.checked_add(row_bytes))
        .ok_or_else(|| VlcError::InvalidArg("picture layout size overflow".into()))?;
    if pixels_len < required {
        return Err(VlcError::InvalidArg(format!(
            "pixel buffer too small: {pixels_len} < {required}"
        )));
    }
    Ok(())
}

/// Encodes a complete Flaschen-Taschen `P6` datagram into `out`, reusing its capacity.
pub fn encode_flaschen_packet_into(
    format: &FlaschenVideoFormat,
    pixels: &[u8],
    pitch: usize,
    offset_x: i32,
    offset_y: i32,
    offset_z: i32,
    out: &mut Vec<u8>,
) -> VlcResult<()> {
    validate_picture_layout(format, pixels.len(), pitch)?;

    let header = format_ppm_header(format.width, format.height, offset_x, offset_y, offset_z);
    let row_bytes = (format.width as usize) * 3;
    let payload_bytes = row_bytes
        .checked_mul(format.height as usize)
        .ok_or_else(|| VlcError::InvalidArg("payload byte count overflow".into()))?;
    let total_bytes = header
        .len()
        .checked_add(payload_bytes)
        .ok_or_else(|| VlcError::InvalidArg("packet size overflow".into()))?;

    out.clear();
    out.reserve(total_bytes);
    out.extend_from_slice(header.as_bytes());

    for row in 0..(format.height as usize) {
        let start = row * pitch;
        out.extend_from_slice(&pixels[start..start + row_bytes]);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockTransport {
        sent_packets: Vec<Vec<u8>>,
        forced_short_send: Option<usize>,
    }

    impl FlaschenTransport for MockTransport {
        fn send_datagram(&mut self, data: &[u8]) -> VlcResult<usize> {
            self.sent_packets.push(data.to_vec());
            Ok(self.forced_short_send.unwrap_or(data.len()))
        }
    }

    #[test]
    fn ppm_header_without_and_with_offsets() {
        assert_eq!(format_ppm_header(25, 20, 0, 0, 0), "P6\n25 20\n255\n");
        assert_eq!(
            format_ppm_header(45, 35, 10, -2, 3),
            "P6\n45 35\n#FT: 10 -2 3\n255\n"
        );
    }

    #[test]
    fn config_from_vars_and_format_negotiation() {
        let mut vars = HashMap::new();
        vars.insert(
            CFG_DISPLAY.into(),
            VlcValue::String("ft.noise".to_string()),
        );
        vars.insert(CFG_WIDTH.into(), VlcValue::Int(40));
        vars.insert(CFG_HEIGHT.into(), VlcValue::Int(30));
        vars.insert(CFG_OFFSET_X.into(), VlcValue::Int(5));
        vars.insert(CFG_OFFSET_Z.into(), VlcValue::Int(2));

        let cfg = FlaschenConfig::from_vars(&vars).expect("valid config");
        assert_eq!(cfg.display.as_deref(), Some("ft.noise"));
        assert_eq!(cfg.width, 40);
        assert_eq!(cfg.height, 30);
        assert_eq!(cfg.offset_x, 5);
        assert_eq!(cfg.offset_y, 0);
        assert_eq!(cfg.offset_z, 2);
        assert_eq!(cfg.port, FLASCHEN_DEFAULT_PORT);

        let mut fmt = FlaschenVideoFormat {
            chroma: VlcFourcc::from_bytes(*b"I420"),
            width: 1920,
            height: 1080,
            visible_width: 1920,
            visible_height: 1080,
            orientation: VideoOrientation::Rotated90,
        };
        negotiate_format(&cfg, &mut fmt);
        assert_eq!(fmt.chroma, VLC_CODEC_RGB24);
        assert_eq!(fmt.width, 40);
        assert_eq!(fmt.height, 30);
        assert_eq!(fmt.visible_width, 40);
        assert_eq!(fmt.visible_height, 30);
        assert_eq!(fmt.orientation, VideoOrientation::Normal);
    }

    #[test]
    fn open_requires_non_empty_display() {
        let mut fmt = FlaschenVideoFormat::default();
        let err = FlaschenDisplay::open_with_transport(
            FlaschenConfig::default(),
            &mut fmt,
            MockTransport::default(),
        )
        .unwrap_err();
        assert_eq!(err, VlcError::Generic("missing flaschen-display".into()));
    }

    #[test]
    fn display_packs_pitched_rows_and_detects_short_send() {
        let cfg = FlaschenConfig {
            display: Some("ftkleine.noise".into()),
            width: 2,
            height: 2,
            offset_x: 1,
            offset_y: 2,
            offset_z: 0,
            port: FLASCHEN_DEFAULT_PORT,
        };
        let mut fmt = FlaschenVideoFormat::default();
        let mut disp =
            FlaschenDisplay::open_with_transport(cfg, &mut fmt, MockTransport::default())
                .expect("open display");

        // 2 pixels wide (6 bytes) with 8-byte stride (2 bytes padding per row).
        let pixels = vec![
            1, 2, 3, 4, 5, 6, 0xAA, 0xBB, // row 0 + padding
            7, 8, 9, 10, 11, 12, 0xCC, 0xDD, // row 1 + padding
        ];
        let pic = FlaschenPicture::new(fmt, pixels, 8).expect("valid picture");

        let sent = disp.display(&pic).expect("full send");
        let expected_hdr = b"P6\n2 2\n#FT: 1 2 0\n255\n";
        let mut expected = expected_hdr.to_vec();
        expected.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);

        assert_eq!(sent, expected.len());
        assert_eq!(disp.transport().sent_packets.len(), 1);
        assert_eq!(disp.transport().sent_packets[0], expected);

        let mut short_disp = FlaschenDisplay::open_with_transport(
            disp.config().clone(),
            &mut fmt,
            MockTransport {
                sent_packets: Vec::new(),
                forced_short_send: Some(4),
            },
        )
        .expect("open short transport");
        let err = short_disp.display(&pic).unwrap_err();
        assert_eq!(
            err,
            VlcError::Io("sendmsg only sent 4 bytes in vout display flaschen".into())
        );
        let _transport = short_disp.close();
    }
}
