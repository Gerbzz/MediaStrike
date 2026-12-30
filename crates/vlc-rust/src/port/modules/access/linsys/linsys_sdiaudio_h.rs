//! Pure-Rust port of `videolan/vlc` `modules/access/linsys/linsys_sdiaudio.h`.
//!
//! Upstream provenance:
//! - Source path: `modules/access/linsys/linsys_sdiaudio.h`
//! - VLC license provenance: LGPL-2.1-or-later / GPL-2.0-or-later
//! - Original header copyright: Copyright (C) 2009-2010 Linear Systems Ltd.
//!   (3-clause BSD license for the shared user-space API for Linear Systems Ltd.
//!   SMPTE 292M and SMPTE 259M-C Audio interface boards).

use crate::prelude::*;

/// Driver name for the Linear Systems SDI audio kernel module.
pub const SDIAUDIO_DRIVER_NAME: &str = "sdiaudio";

/// Major device number (`0` = dynamic allocation).
pub const SDIAUDIO_MAJOR: u32 = 0;

/// Minimum number of transmit buffers (must be at least 2).
pub const SDIAUDIO_TX_BUFFERS_MIN: u32 = 2;

/// Minimum transmit buffer size in bytes (positive, divisible by 4, and large
/// enough to avoid interrupt starvation while onboard FIFOs drain).
pub const SDIAUDIO_TX_BUFSIZE_MIN: u32 = 1024;

/// Minimum number of receive buffers (must be at least 2).
pub const SDIAUDIO_RX_BUFFERS_MIN: u32 = 2;

/// Minimum receive buffer size in bytes (must be positive and divisible by 4).
pub const SDIAUDIO_RX_BUFSIZE_MIN: u32 = 8;

/// Default number of transmit buffers.
pub const SDIAUDIO_TX_BUFFERS: u32 = 30;

/// Default transmit buffer size in bytes (positive and divisible by 4).
pub const SDIAUDIO_TX_BUFSIZE: u32 = 6400;

/// Default number of receive buffers.
pub const SDIAUDIO_RX_BUFFERS: u32 = 30;

/// Default receive buffer size in bytes (positive and divisible by 4).
pub const SDIAUDIO_RX_BUFSIZE: u32 = 6400;

/// `ioctl` magic number (`'~'`).
pub const SDIAUDIO_IOC_MAGIC: u8 = b'~';

const IOC_NRBITS: u32 = 8;
const IOC_TYPEBITS: u32 = 8;
const IOC_SIZEBITS: u32 = 14;

const IOC_NRSHIFT: u32 = 0;
const IOC_TYPESHIFT: u32 = IOC_NRSHIFT + IOC_NRBITS;
const IOC_SIZESHIFT: u32 = IOC_TYPESHIFT + IOC_TYPEBITS;
const IOC_DIRSHIFT: u32 = IOC_SIZESHIFT + IOC_SIZEBITS;

const IOC_NONE: u32 = 0;
const IOC_WRITE: u32 = 1;
const IOC_READ: u32 = 2;

/// Encodes a Linux-style `_IOC(dir, type, nr, size)` request number.
pub const fn sdi_ioc(dir: u32, ioc_type: u8, nr: u8, size: usize) -> u32 {
    (dir << IOC_DIRSHIFT)
        | ((ioc_type as u32) << IOC_TYPESHIFT)
        | ((nr as u32) << IOC_NRSHIFT)
        | ((size as u32) << IOC_SIZESHIFT)
}

/// Encodes a Linux-style `_IO(type, nr)` request number.
pub const fn sdi_io(ioc_type: u8, nr: u8) -> u32 {
    sdi_ioc(IOC_NONE, ioc_type, nr, 0)
}

/// Encodes a Linux-style `_IOR(type, nr, size)` request number.
pub const fn sdi_ior(ioc_type: u8, nr: u8, size: usize) -> u32 {
    sdi_ioc(IOC_READ, ioc_type, nr, size)
}

/// Encodes a Linux-style `_IOW(type, nr, size)` request number.
pub const fn sdi_iow(ioc_type: u8, nr: u8, size: usize) -> u32 {
    sdi_ioc(IOC_WRITE, ioc_type, nr, size)
}

const SIZE_UINT: usize = core::mem::size_of::<u32>();
const SIZE_INT: usize = core::mem::size_of::<i32>();

pub const SDIAUDIO_IOC_TXGETCAP: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 1, SIZE_UINT);
pub const SDIAUDIO_IOC_TXGETEVENTS: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 2, SIZE_UINT);
pub const SDIAUDIO_IOC_TXGETBUFLEVEL: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 3, SIZE_UINT);
pub const SDIAUDIO_IOC_TXGETTXD: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 4, SIZE_INT);

pub const SDIAUDIO_IOC_RXGETCAP: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 65, SIZE_UINT);
pub const SDIAUDIO_IOC_RXGETEVENTS: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 66, SIZE_UINT);
pub const SDIAUDIO_IOC_RXGETBUFLEVEL: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 67, SIZE_UINT);
pub const SDIAUDIO_IOC_RXGETCARRIER: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 68, SIZE_INT);
pub const SDIAUDIO_IOC_RXGETSTATUS: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 69, SIZE_INT);
pub const SDIAUDIO_IOC_RXGETAUDIOGR0ERROR: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 70, SIZE_UINT);
pub const SDIAUDIO_IOC_RXGETAUDIOGR0DELAYA: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 71, SIZE_UINT);
pub const SDIAUDIO_IOC_RXGETAUDIOGR0DELAYB: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 72, SIZE_UINT);
pub const SDIAUDIO_IOC_RXGETNONAUDIO: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 73, SIZE_UINT);
pub const SDIAUDIO_IOC_RXGETAUDSTAT: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 74, SIZE_UINT);
pub const SDIAUDIO_IOC_RXGETAUDRATE: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 75, SIZE_UINT);

pub const SDIAUDIO_IOC_GETID: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 129, SIZE_UINT);
pub const SDIAUDIO_IOC_GETVERSION: u32 = sdi_ior(SDIAUDIO_IOC_MAGIC, 130, SIZE_UINT);
/// Compatibility ioctl for applications compiled against older API.
pub const SDIAUDIO_IOC_QBUF_DEPRECATED: u32 = sdi_iow(SDIAUDIO_IOC_MAGIC, 131, SIZE_UINT);
pub const SDIAUDIO_IOC_QBUF: u32 = sdi_io(SDIAUDIO_IOC_MAGIC, 131);
/// Compatibility ioctl for applications compiled against older API.
pub const SDIAUDIO_IOC_DQBUF_DEPRECATED: u32 = sdi_iow(SDIAUDIO_IOC_MAGIC, 132, SIZE_UINT);
pub const SDIAUDIO_IOC_DQBUF: u32 = sdi_io(SDIAUDIO_IOC_MAGIC, 132);

/* Transmitter event flag bit locations */
pub const SDIAUDIO_EVENT_TX_BUFFER_ORDER: u32 = 0;
pub const SDIAUDIO_EVENT_TX_BUFFER: u32 = 1 << SDIAUDIO_EVENT_TX_BUFFER_ORDER;
pub const SDIAUDIO_EVENT_TX_FIFO_ORDER: u32 = 1;
pub const SDIAUDIO_EVENT_TX_FIFO: u32 = 1 << SDIAUDIO_EVENT_TX_FIFO_ORDER;
pub const SDIAUDIO_EVENT_TX_DATA_ORDER: u32 = 2;
pub const SDIAUDIO_EVENT_TX_DATA: u32 = 1 << SDIAUDIO_EVENT_TX_DATA_ORDER;

/* Receiver event flag bit locations */
pub const SDIAUDIO_EVENT_RX_BUFFER_ORDER: u32 = 0;
pub const SDIAUDIO_EVENT_RX_BUFFER: u32 = 1 << SDIAUDIO_EVENT_RX_BUFFER_ORDER;
pub const SDIAUDIO_EVENT_RX_FIFO_ORDER: u32 = 1;
pub const SDIAUDIO_EVENT_RX_FIFO: u32 = 1 << SDIAUDIO_EVENT_RX_FIFO_ORDER;
pub const SDIAUDIO_EVENT_RX_CARRIER_ORDER: u32 = 2;
pub const SDIAUDIO_EVENT_RX_CARRIER: u32 = 1 << SDIAUDIO_EVENT_RX_CARRIER_ORDER;
pub const SDIAUDIO_EVENT_RX_DATA_ORDER: u32 = 3;
pub const SDIAUDIO_EVENT_RX_DATA: u32 = 1 << SDIAUDIO_EVENT_RX_DATA_ORDER;

/* Interface capabilities */
pub const SDIAUDIO_CAP_RX_CD: u32 = 0x0000_0001;
pub const SDIAUDIO_CAP_RX_DATA: u32 = 0x0000_0002;
pub const SDIAUDIO_CAP_RX_STATS: u32 = 0x0000_0004;
pub const SDIAUDIO_CAP_RX_NONAUDIO: u32 = 0x0000_0008;
pub const SDIAUDIO_CAP_RX_24BIT: u32 = 0x0000_0010;

/* Audio sample size */
pub const SDIAUDIO_CTL_AUDSAMP_SZ_16: u32 = 16;
pub const SDIAUDIO_CTL_AUDSAMP_SZ_24: u32 = 24;
pub const SDIAUDIO_CTL_AUDSAMP_SZ_32: u32 = 32;

/* Audio channel enable */
pub const SDIAUDIO_CTL_AUDCH_EN_0: u32 = 0;
pub const SDIAUDIO_CTL_AUDCH_EN_2: u32 = 2;
pub const SDIAUDIO_CTL_AUDCH_EN_4: u32 = 4;
pub const SDIAUDIO_CTL_AUDCH_EN_6: u32 = 6;
pub const SDIAUDIO_CTL_AUDCH_EN_8: u32 = 8;

/// PCM for channels 1 - 8.
pub const SDIAUDIO_CTL_PCM_ALLCHANNEL: u32 = 0x0000_0000;
/// Non-audio for channels 1 - 8.
pub const SDIAUDIO_CTL_NONAUDIO_ALLCHANNEL: u32 = 0x0000_00ff;

/* Active audio channels status */
/// No audio control packets.
pub const SDIAUDIO_CTL_ACT_CHAN_0: u32 = 0x00;
/// 2 active channels.
pub const SDIAUDIO_CTL_ACT_CHAN_2: u32 = 0x03;
/// 4 active channels.
pub const SDIAUDIO_CTL_ACT_CHAN_4: u32 = 0x0f;
/// 6 active channels.
pub const SDIAUDIO_CTL_ACT_CHAN_6: u32 = 0x3f;
/// 8 active channels.
pub const SDIAUDIO_CTL_ACT_CHAN_8: u32 = 0xff;

/* Audio rate */
pub const SDIAUDIO_CTL_SYNC_48_KHZ: u32 = 0;
pub const SDIAUDIO_CTL_SYNC_44_1_KHZ: u32 = 2;
pub const SDIAUDIO_CTL_SYNC_32_KHZ: u32 = 4;
pub const SDIAUDIO_CTL_SYNC_96_KHZ: u32 = 8;
pub const SDIAUDIO_CTL_SYNC_FREE_RUNNING: u32 = 14;
pub const SDIAUDIO_CTL_ASYNC_48_KHZ: u32 = 1;
pub const SDIAUDIO_CTL_ASYNC_44_1_KHZ: u32 = 3;
pub const SDIAUDIO_CTL_ASYNC_32_KHZ: u32 = 5;
pub const SDIAUDIO_CTL_ASYNC_96_KHZ: u32 = 9;
pub const SDIAUDIO_CTL_ASYNC_FREE_RUNNING: u32 = 15;

/// Transmitter event bitmask returned by `SDIAUDIO_IOC_TXGETEVENTS`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SdiAudioTxEvents(pub u32);

impl SdiAudioTxEvents {
    pub const BUFFER: Self = Self(SDIAUDIO_EVENT_TX_BUFFER);
    pub const FIFO: Self = Self(SDIAUDIO_EVENT_TX_FIFO);
    pub const DATA: Self = Self(SDIAUDIO_EVENT_TX_DATA);
    pub const ALL: Self = Self(
        SDIAUDIO_EVENT_TX_BUFFER | SDIAUDIO_EVENT_TX_FIFO | SDIAUDIO_EVENT_TX_DATA,
    );

    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & Self::ALL.0)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Receiver event bitmask returned by `SDIAUDIO_IOC_RXGETEVENTS`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SdiAudioRxEvents(pub u32);

impl SdiAudioRxEvents {
    pub const BUFFER: Self = Self(SDIAUDIO_EVENT_RX_BUFFER);
    pub const FIFO: Self = Self(SDIAUDIO_EVENT_RX_FIFO);
    pub const CARRIER: Self = Self(SDIAUDIO_EVENT_RX_CARRIER);
    pub const DATA: Self = Self(SDIAUDIO_EVENT_RX_DATA);
    pub const ALL: Self = Self(
        SDIAUDIO_EVENT_RX_BUFFER
            | SDIAUDIO_EVENT_RX_FIFO
            | SDIAUDIO_EVENT_RX_CARRIER
            | SDIAUDIO_EVENT_RX_DATA,
    );

    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & Self::ALL.0)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Interface capability flags returned by `SDIAUDIO_IOC_RXGETCAP` / `SDIAUDIO_IOC_TXGETCAP`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SdiAudioCapabilities(pub u32);

impl SdiAudioCapabilities {
    pub const RX_CD: Self = Self(SDIAUDIO_CAP_RX_CD);
    pub const RX_DATA: Self = Self(SDIAUDIO_CAP_RX_DATA);
    pub const RX_STATS: Self = Self(SDIAUDIO_CAP_RX_STATS);
    pub const RX_NONAUDIO: Self = Self(SDIAUDIO_CAP_RX_NONAUDIO);
    pub const RX_24BIT: Self = Self(SDIAUDIO_CAP_RX_24BIT);
    pub const ALL: Self = Self(
        SDIAUDIO_CAP_RX_CD
            | SDIAUDIO_CAP_RX_DATA
            | SDIAUDIO_CAP_RX_STATS
            | SDIAUDIO_CAP_RX_NONAUDIO
            | SDIAUDIO_CAP_RX_24BIT,
    );

    pub const fn from_bits_truncate(bits: u32) -> Self {
        Self(bits & Self::ALL.0)
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Audio sample bit depth (`SDIAUDIO_CTL_AUDSAMP_SZ_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum SdiAudioSampleSize {
    Bits16 = SDIAUDIO_CTL_AUDSAMP_SZ_16,
    Bits24 = SDIAUDIO_CTL_AUDSAMP_SZ_24,
    Bits32 = SDIAUDIO_CTL_AUDSAMP_SZ_32,
}

impl SdiAudioSampleSize {
    pub fn from_raw(raw: u32) -> VlcResult<Self> {
        match raw {
            SDIAUDIO_CTL_AUDSAMP_SZ_16 => Ok(Self::Bits16),
            SDIAUDIO_CTL_AUDSAMP_SZ_24 => Ok(Self::Bits24),
            SDIAUDIO_CTL_AUDSAMP_SZ_32 => Ok(Self::Bits32),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid sdiaudio sample size: {raw}"
            ))),
        }
    }

    pub const fn bits(self) -> u32 {
        self as u32
    }

    pub const fn bytes_per_sample(self) -> usize {
        (self as u32 as usize) / 8
    }
}

/// Audio channel enable setting (`SDIAUDIO_CTL_AUDCH_EN_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum SdiAudioChannelEnable {
    Disabled = SDIAUDIO_CTL_AUDCH_EN_0,
    Channels2 = SDIAUDIO_CTL_AUDCH_EN_2,
    Channels4 = SDIAUDIO_CTL_AUDCH_EN_4,
    Channels6 = SDIAUDIO_CTL_AUDCH_EN_6,
    Channels8 = SDIAUDIO_CTL_AUDCH_EN_8,
}

impl SdiAudioChannelEnable {
    pub fn from_raw(raw: u32) -> VlcResult<Self> {
        match raw {
            SDIAUDIO_CTL_AUDCH_EN_0 => Ok(Self::Disabled),
            SDIAUDIO_CTL_AUDCH_EN_2 => Ok(Self::Channels2),
            SDIAUDIO_CTL_AUDCH_EN_4 => Ok(Self::Channels4),
            SDIAUDIO_CTL_AUDCH_EN_6 => Ok(Self::Channels6),
            SDIAUDIO_CTL_AUDCH_EN_8 => Ok(Self::Channels8),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid sdiaudio channel enable count: {raw}"
            ))),
        }
    }

    pub const fn channel_count(self) -> u32 {
        self as u32
    }
}

/// Active audio channels bitmask (`SDIAUDIO_CTL_ACT_CHAN_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum SdiAudioActiveChannels {
    None = SDIAUDIO_CTL_ACT_CHAN_0,
    Channels2 = SDIAUDIO_CTL_ACT_CHAN_2,
    Channels4 = SDIAUDIO_CTL_ACT_CHAN_4,
    Channels6 = SDIAUDIO_CTL_ACT_CHAN_6,
    Channels8 = SDIAUDIO_CTL_ACT_CHAN_8,
}

impl SdiAudioActiveChannels {
    pub fn from_raw(raw: u32) -> VlcResult<Self> {
        match raw {
            SDIAUDIO_CTL_ACT_CHAN_0 => Ok(Self::None),
            SDIAUDIO_CTL_ACT_CHAN_2 => Ok(Self::Channels2),
            SDIAUDIO_CTL_ACT_CHAN_4 => Ok(Self::Channels4),
            SDIAUDIO_CTL_ACT_CHAN_6 => Ok(Self::Channels6),
            SDIAUDIO_CTL_ACT_CHAN_8 => Ok(Self::Channels8),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid sdiaudio active channels status: 0x{raw:02x}"
            ))),
        }
    }

    pub const fn channel_count(self) -> u32 {
        (self as u32).count_ones()
    }
}

/// Audio rate code returned by `SDIAUDIO_IOC_RXGETAUDRATE`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum SdiAudioRate {
    Sync48KHz = SDIAUDIO_CTL_SYNC_48_KHZ,
    Sync44_1KHz = SDIAUDIO_CTL_SYNC_44_1_KHZ,
    Sync32KHz = SDIAUDIO_CTL_SYNC_32_KHZ,
    Sync96KHz = SDIAUDIO_CTL_SYNC_96_KHZ,
    SyncFreeRunning = SDIAUDIO_CTL_SYNC_FREE_RUNNING,
    Async48KHz = SDIAUDIO_CTL_ASYNC_48_KHZ,
    Async44_1KHz = SDIAUDIO_CTL_ASYNC_44_1_KHZ,
    Async32KHz = SDIAUDIO_CTL_ASYNC_32_KHZ,
    Async96KHz = SDIAUDIO_CTL_ASYNC_96_KHZ,
    AsyncFreeRunning = SDIAUDIO_CTL_ASYNC_FREE_RUNNING,
}

impl SdiAudioRate {
    pub fn from_raw(raw: u32) -> VlcResult<Self> {
        match raw {
            SDIAUDIO_CTL_SYNC_48_KHZ => Ok(Self::Sync48KHz),
            SDIAUDIO_CTL_SYNC_44_1_KHZ => Ok(Self::Sync44_1KHz),
            SDIAUDIO_CTL_SYNC_32_KHZ => Ok(Self::Sync32KHz),
            SDIAUDIO_CTL_SYNC_96_KHZ => Ok(Self::Sync96KHz),
            SDIAUDIO_CTL_SYNC_FREE_RUNNING => Ok(Self::SyncFreeRunning),
            SDIAUDIO_CTL_ASYNC_48_KHZ => Ok(Self::Async48KHz),
            SDIAUDIO_CTL_ASYNC_44_1_KHZ => Ok(Self::Async44_1KHz),
            SDIAUDIO_CTL_ASYNC_32_KHZ => Ok(Self::Async32KHz),
            SDIAUDIO_CTL_ASYNC_96_KHZ => Ok(Self::Async96KHz),
            SDIAUDIO_CTL_ASYNC_FREE_RUNNING => Ok(Self::AsyncFreeRunning),
            _ => Err(VlcError::InvalidArg(format!(
                "invalid sdiaudio rate code: {raw}"
            ))),
        }
    }

    pub const fn raw(self) -> u32 {
        self as u32
    }

    /// Returns `true` for synchronous audio clock modes (even codes), `false` for asynchronous.
    pub const fn is_synchronous(self) -> bool {
        (self as u32 & 1) == 0
    }

    /// Returns the nominal sample rate in Hz, or `None` for free-running modes.
    pub const fn sample_rate_hz(self) -> Option<u32> {
        match self {
            Self::Sync48KHz | Self::Async48KHz => Some(48_000),
            Self::Sync44_1KHz | Self::Async44_1KHz => Some(44_100),
            Self::Sync32KHz | Self::Async32KHz => Some(32_000),
            Self::Sync96KHz | Self::Async96KHz => Some(96_000),
            Self::SyncFreeRunning | Self::AsyncFreeRunning => None,
        }
    }
}

/// Transmit/receive ring-buffer configuration constrained by `linsys_sdiaudio.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SdiAudioBufferConfig {
    pub tx_buffers: u32,
    pub tx_bufsize: u32,
    pub rx_buffers: u32,
    pub rx_bufsize: u32,
}

impl Default for SdiAudioBufferConfig {
    fn default() -> Self {
        Self {
            tx_buffers: SDIAUDIO_TX_BUFFERS,
            tx_bufsize: SDIAUDIO_TX_BUFSIZE,
            rx_buffers: SDIAUDIO_RX_BUFFERS,
            rx_bufsize: SDIAUDIO_RX_BUFSIZE,
        }
    }
}

impl SdiAudioBufferConfig {
    /// Validates buffer counts and sizes against the driver's alignment and minimum bounds.
    pub fn validate(&self) -> VlcResult<()> {
        if self.tx_buffers < SDIAUDIO_TX_BUFFERS_MIN {
            return Err(VlcError::InvalidArg(format!(
                "tx_buffers ({}) must be >= {SDIAUDIO_TX_BUFFERS_MIN}",
                self.tx_buffers
            )));
        }
        if self.tx_bufsize < SDIAUDIO_TX_BUFSIZE_MIN || self.tx_bufsize % 4 != 0 {
            return Err(VlcError::InvalidArg(format!(
                "tx_bufsize ({}) must be >= {SDIAUDIO_TX_BUFSIZE_MIN} and divisible by 4",
                self.tx_bufsize
            )));
        }
        if self.rx_buffers < SDIAUDIO_RX_BUFFERS_MIN {
            return Err(VlcError::InvalidArg(format!(
                "rx_buffers ({}) must be >= {SDIAUDIO_RX_BUFFERS_MIN}",
                self.rx_buffers
            )));
        }
        if self.rx_bufsize < SDIAUDIO_RX_BUFSIZE_MIN || self.rx_bufsize % 4 != 0 {
            return Err(VlcError::InvalidArg(format!(
                "rx_bufsize ({}) must be >= {SDIAUDIO_RX_BUFSIZE_MIN} and divisible by 4",
                self.rx_bufsize
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ioctl_codes_match_linux_encoding() {
        assert_eq!(SDIAUDIO_IOC_MAGIC, b'~');
        assert_eq!(SDIAUDIO_IOC_TXGETCAP, 0x8004_7e01);
        assert_eq!(SDIAUDIO_IOC_RXGETCAP, 0x8004_7e41);
        assert_eq!(SDIAUDIO_IOC_RXGETAUDRATE, 0x8004_7e4b);
        assert_eq!(SDIAUDIO_IOC_GETID, 0x8004_7e81);
        assert_eq!(SDIAUDIO_IOC_QBUF_DEPRECATED, 0x4004_7e83);
        assert_eq!(SDIAUDIO_IOC_QBUF, 0x0000_7e83);
        assert_eq!(SDIAUDIO_IOC_DQBUF, 0x0000_7e84);
    }

    #[test]
    fn buffer_config_validates_bounds_and_alignment() {
        let cfg = SdiAudioBufferConfig::default();
        assert!(cfg.validate().is_ok());

        let bad_align = SdiAudioBufferConfig {
            rx_bufsize: 10,
            ..cfg
        };
        assert!(bad_align.validate().is_err());

        let bad_tx_min = SdiAudioBufferConfig {
            tx_bufsize: 512,
            ..cfg
        };
        assert!(bad_tx_min.validate().is_err());
    }

    #[test]
    fn flags_and_channel_mappings_work() {
        let tx = SdiAudioTxEvents::from_bits_truncate(
            SDIAUDIO_EVENT_TX_BUFFER | SDIAUDIO_EVENT_TX_DATA | 0x8000,
        );
        assert!(tx.contains(SdiAudioTxEvents::BUFFER));
        assert!(!tx.contains(SdiAudioTxEvents::FIFO));
        assert!(tx.contains(SdiAudioTxEvents::DATA));

        let caps = SdiAudioCapabilities::from_bits_truncate(
            SDIAUDIO_CAP_RX_CD | SDIAUDIO_CAP_RX_24BIT,
        );
        assert!(caps.contains(SdiAudioCapabilities::RX_CD));
        assert!(caps.contains(SdiAudioCapabilities::RX_24BIT));
        assert!(!caps.contains(SdiAudioCapabilities::RX_NONAUDIO));

        assert_eq!(SdiAudioSampleSize::from_raw(24).unwrap().bytes_per_sample(), 3);
        assert_eq!(SdiAudioActiveChannels::from_raw(0x3f).unwrap().channel_count(), 6);
        assert_eq!(SdiAudioChannelEnable::from_raw(8).unwrap().channel_count(), 8);
    }

    #[test]
    fn audio_rate_decoding_handles_sync_async_and_invalid() {
        let sync48 = SdiAudioRate::from_raw(SDIAUDIO_CTL_SYNC_48_KHZ).unwrap();
        assert!(sync48.is_synchronous());
        assert_eq!(sync48.sample_rate_hz(), Some(48_000));

        let async44 = SdiAudioRate::from_raw(SDIAUDIO_CTL_ASYNC_44_1_KHZ).unwrap();
        assert!(!async44.is_synchronous());
        assert_eq!(async44.sample_rate_hz(), Some(44_100));

        let free = SdiAudioRate::from_raw(SDIAUDIO_CTL_ASYNC_FREE_RUNNING).unwrap();
        assert!(!free.is_synchronous());
        assert_eq!(free.sample_rate_hz(), None);

        assert!(SdiAudioRate::from_raw(99).is_err());
    }
}
