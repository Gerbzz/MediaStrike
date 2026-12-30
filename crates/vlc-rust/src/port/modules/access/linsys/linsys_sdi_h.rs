//! Pure-Rust port of `videolan/vlc` `modules/access/linsys/linsys_sdi.h`.
//!
//! Shared header definitions for the Linux user-space API for
//! Linear Systems Ltd. SMPTE 259M-C interface boards.
//!
//! Upstream provenance:
//! - `videolan/vlc`: `modules/access/linsys/linsys_sdi.h` (LGPL-2.1-or-later / GPL-2.0-or-later)
//! - Original header copyright (C) 2004-2010 Linear Systems Ltd. (3-clause BSD)

use crate::prelude::{VlcError, VlcResult};

// ---------------------------------------------------------------------------
// Driver info
// ---------------------------------------------------------------------------

pub const SDI_DRIVER_NAME: &str = "sdi";

/// Default character device major number (`0` for dynamic allocation; `121` otherwise).
pub const SDI_MAJOR: u32 = 121;

/// Minimum number of transmit DMA buffers (must be at least 2).
pub const SDI_TX_BUFFERS_MIN: u32 = 2;

/// Minimum transmit buffer size in bytes (positive, divisible by 4, and large enough
/// that buffers are not transferred to onboard FIFOs faster than interrupt handling).
pub const SDI_TX_BUFSIZE_MIN: u32 = 1024;

/// Minimum number of receive DMA buffers (must be at least 2).
pub const SDI_RX_BUFFERS_MIN: u32 = 2;

/// Minimum receive buffer size in bytes (must be positive and divisible by 4).
pub const SDI_RX_BUFSIZE_MIN: u32 = 8;

/// Default number of transmit DMA buffers (must be at least 2).
pub const SDI_TX_BUFFERS: u32 = 25;

/// Default transmit buffer size in bytes (must be positive and divisible by 4).
pub const SDI_TX_BUFSIZE: u32 = 1_235_520;

/// Default number of receive DMA buffers (must be at least 2).
pub const SDI_RX_BUFFERS: u32 = 25;

/// Default receive buffer size in bytes (must be positive and divisible by 4).
pub const SDI_RX_BUFSIZE: u32 = 1_235_520;

// ---------------------------------------------------------------------------
// Linux ioctl() encoding helpers & definitions
// ---------------------------------------------------------------------------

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

/// Construct a Linux generic `ioctl` request code (`_IOC(dir, type, nr, size)`).
pub const fn sdi_ioc(dir: u32, ty: u8, nr: u8, size: usize) -> u32 {
    ((dir & 0x3) << IOC_DIRSHIFT)
        | ((ty as u32) << IOC_TYPESHIFT)
        | ((nr as u32) << IOC_NRSHIFT)
        | (((size as u32) & 0x3fff) << IOC_SIZESHIFT)
}

/// Construct a parameterless Linux `ioctl` request code (`_IO(type, nr)`).
pub const fn sdi_io(ty: u8, nr: u8) -> u32 {
    sdi_ioc(IOC_NONE, ty, nr, 0)
}

/// Construct a read-from-driver Linux `ioctl` request code (`_IOR(type, nr, T)`).
pub const fn sdi_ior<T>(ty: u8, nr: u8) -> u32 {
    sdi_ioc(IOC_READ, ty, nr, std::mem::size_of::<T>())
}

/// Construct a write-to-driver Linux `ioctl` request code (`_IOW(type, nr, T)`).
pub const fn sdi_iow<T>(ty: u8, nr: u8) -> u32 {
    sdi_ioc(IOC_WRITE, ty, nr, std::mem::size_of::<T>())
}

/// Ioctl magic byte (`'='`).
pub const SDI_IOC_MAGIC: u8 = b'=';

pub const SDI_IOC_TXGETCAP: u32 = sdi_ior::<u32>(SDI_IOC_MAGIC, 1);
pub const SDI_IOC_TXGETEVENTS: u32 = sdi_ior::<u32>(SDI_IOC_MAGIC, 2);
pub const SDI_IOC_TXGETBUFLEVEL: u32 = sdi_ior::<u32>(SDI_IOC_MAGIC, 3);
pub const SDI_IOC_TXGETTXD: u32 = sdi_ior::<i32>(SDI_IOC_MAGIC, 4);

pub const SDI_IOC_RXGETCAP: u32 = sdi_ior::<u32>(SDI_IOC_MAGIC, 65);
pub const SDI_IOC_RXGETEVENTS: u32 = sdi_ior::<u32>(SDI_IOC_MAGIC, 66);
pub const SDI_IOC_RXGETBUFLEVEL: u32 = sdi_ior::<u32>(SDI_IOC_MAGIC, 67);
pub const SDI_IOC_RXGETCARRIER: u32 = sdi_ior::<i32>(SDI_IOC_MAGIC, 68);
pub const SDI_IOC_RXGETSTATUS: u32 = sdi_ior::<i32>(SDI_IOC_MAGIC, 69);

pub const SDI_IOC_GETID: u32 = sdi_ior::<u32>(SDI_IOC_MAGIC, 129);
pub const SDI_IOC_GETVERSION: u32 = sdi_ior::<u32>(SDI_IOC_MAGIC, 130);

// Compatibility ioctl codes for applications compiled against older API versions
pub const SDI_IOC_QBUF_DEPRECATED: u32 = sdi_ior::<u32>(SDI_IOC_MAGIC, 131);
pub const SDI_IOC_QBUF_DEPRECATED2: u32 = sdi_iow::<u32>(SDI_IOC_MAGIC, 131);
pub const SDI_IOC_QBUF: u32 = sdi_io(SDI_IOC_MAGIC, 131);

pub const SDI_IOC_DQBUF_DEPRECATED: u32 = sdi_ior::<u32>(SDI_IOC_MAGIC, 132);
pub const SDI_IOC_DQBUF_DEPRECATED2: u32 = sdi_iow::<u32>(SDI_IOC_MAGIC, 132);
pub const SDI_IOC_DQBUF: u32 = sdi_io(SDI_IOC_MAGIC, 132);

// ---------------------------------------------------------------------------
// Transmitter event flag bit locations
// ---------------------------------------------------------------------------

pub const SDI_EVENT_TX_BUFFER_ORDER: u32 = 0;
pub const SDI_EVENT_TX_BUFFER: u32 = 1 << SDI_EVENT_TX_BUFFER_ORDER;
pub const SDI_EVENT_TX_FIFO_ORDER: u32 = 1;
pub const SDI_EVENT_TX_FIFO: u32 = 1 << SDI_EVENT_TX_FIFO_ORDER;
pub const SDI_EVENT_TX_DATA_ORDER: u32 = 2;
pub const SDI_EVENT_TX_DATA: u32 = 1 << SDI_EVENT_TX_DATA_ORDER;

// ---------------------------------------------------------------------------
// Receiver event flag bit locations
// ---------------------------------------------------------------------------

pub const SDI_EVENT_RX_BUFFER_ORDER: u32 = 0;
pub const SDI_EVENT_RX_BUFFER: u32 = 1 << SDI_EVENT_RX_BUFFER_ORDER;
pub const SDI_EVENT_RX_FIFO_ORDER: u32 = 1;
pub const SDI_EVENT_RX_FIFO: u32 = 1 << SDI_EVENT_RX_FIFO_ORDER;
pub const SDI_EVENT_RX_CARRIER_ORDER: u32 = 2;
pub const SDI_EVENT_RX_CARRIER: u32 = 1 << SDI_EVENT_RX_CARRIER_ORDER;

// ---------------------------------------------------------------------------
// Interface capabilities
// ---------------------------------------------------------------------------

pub const SDI_CAP_TX_RXCLKSRC: u32 = 0x0000_0001;

// ---------------------------------------------------------------------------
// Transmitter clock source settings
// ---------------------------------------------------------------------------

pub const SDI_CTL_TX_CLKSRC_ONBOARD: u32 = 0;
pub const SDI_CTL_TX_CLKSRC_EXT: u32 = 1;
pub const SDI_CTL_TX_CLKSRC_RX: u32 = 2;

// ---------------------------------------------------------------------------
// Mode settings
// ---------------------------------------------------------------------------

pub const SDI_CTL_MODE_8BIT: u32 = 0;
pub const SDI_CTL_MODE_10BIT: u32 = 1;

// ---------------------------------------------------------------------------
// Idiomatic Rust wrappers & validation helpers
// ---------------------------------------------------------------------------

/// Transmitter clock source selection (`SDI_CTL_TX_CLKSRC_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum SdiTxClockSource {
    #[default]
    Onboard = SDI_CTL_TX_CLKSRC_ONBOARD,
    External = SDI_CTL_TX_CLKSRC_EXT,
    RxRecovered = SDI_CTL_TX_CLKSRC_RX,
}

impl SdiTxClockSource {
    pub const fn as_raw(self) -> u32 {
        self as u32
    }
}

impl TryFrom<u32> for SdiTxClockSource {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            SDI_CTL_TX_CLKSRC_ONBOARD => Ok(Self::Onboard),
            SDI_CTL_TX_CLKSRC_EXT => Ok(Self::External),
            SDI_CTL_TX_CLKSRC_RX => Ok(Self::RxRecovered),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown SDI TX clock source: {value}"
            ))),
        }
    }
}

/// SDI data bit-width mode (`SDI_CTL_MODE_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum SdiMode {
    #[default]
    Bit8 = SDI_CTL_MODE_8BIT,
    Bit10 = SDI_CTL_MODE_10BIT,
}

impl SdiMode {
    pub const fn as_raw(self) -> u32 {
        self as u32
    }
}

impl TryFrom<u32> for SdiMode {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            SDI_CTL_MODE_8BIT => Ok(Self::Bit8),
            SDI_CTL_MODE_10BIT => Ok(Self::Bit10),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown SDI mode setting: {value}"
            ))),
        }
    }
}

/// Transmitter event bitmask (`SDI_EVENT_TX_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SdiTxEvents(pub u32);

impl SdiTxEvents {
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub const fn buffer_underrun(self) -> bool {
        (self.0 & SDI_EVENT_TX_BUFFER) != 0
    }

    pub const fn fifo_underrun(self) -> bool {
        (self.0 & SDI_EVENT_TX_FIFO) != 0
    }

    pub const fn data_change(self) -> bool {
        (self.0 & SDI_EVENT_TX_DATA) != 0
    }
}

/// Receiver event bitmask (`SDI_EVENT_RX_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SdiRxEvents(pub u32);

impl SdiRxEvents {
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub const fn buffer_overrun(self) -> bool {
        (self.0 & SDI_EVENT_RX_BUFFER) != 0
    }

    pub const fn fifo_overrun(self) -> bool {
        (self.0 & SDI_EVENT_RX_FIFO) != 0
    }

    pub const fn carrier_change(self) -> bool {
        (self.0 & SDI_EVENT_RX_CARRIER) != 0
    }
}

/// Interface capability bitmask (`SDI_CAP_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SdiCapabilities(pub u32);

impl SdiCapabilities {
    pub const fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub const fn supports_tx_rxclksrc(self) -> bool {
        (self.0 & SDI_CAP_TX_RXCLKSRC) != 0
    }
}

/// DMA ring buffer configuration for SDI TX or RX channels.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct SdiBufferConfig {
    pub buffers: u32,
    pub bufsize: u32,
}

impl SdiBufferConfig {
    pub const fn default_tx() -> Self {
        Self {
            buffers: SDI_TX_BUFFERS,
            bufsize: SDI_TX_BUFSIZE,
        }
    }

    pub const fn default_rx() -> Self {
        Self {
            buffers: SDI_RX_BUFFERS,
            bufsize: SDI_RX_BUFSIZE,
        }
    }

    /// Validate TX buffer parameters against `SDI_TX_BUFFERS_MIN` and `SDI_TX_BUFSIZE_MIN`.
    pub fn validate_tx(self) -> VlcResult<()> {
        validate_ring(self.buffers, self.bufsize, SDI_TX_BUFFERS_MIN, SDI_TX_BUFSIZE_MIN, "TX")
    }

    /// Validate RX buffer parameters against `SDI_RX_BUFFERS_MIN` and `SDI_RX_BUFSIZE_MIN`.
    pub fn validate_rx(self) -> VlcResult<()> {
        validate_ring(self.buffers, self.bufsize, SDI_RX_BUFFERS_MIN, SDI_RX_BUFSIZE_MIN, "RX")
    }
}

fn validate_ring(
    buffers: u32,
    bufsize: u32,
    min_buffers: u32,
    min_bufsize: u32,
    dir: &str,
) -> VlcResult<()> {
    if buffers < min_buffers {
        return Err(VlcError::InvalidArg(format!(
            "SDI {dir} buffer count {buffers} must be at least {min_buffers}"
        )));
    }
    if bufsize < min_bufsize || (bufsize % 4) != 0 {
        return Err(VlcError::InvalidArg(format!(
            "SDI {dir} buffer size {bufsize} must be >= {min_bufsize} and divisible by 4"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ioctl_encodings_match_linux_abi() {
        // _IOR('=', 1, uint32) = (2 << 30) | (4 << 16) | (b'=' << 8) | 1
        assert_eq!(SDI_IOC_TXGETCAP, 0x8004_3d01);
        assert_eq!(SDI_IOC_RXGETCAP, 0x8004_3d41);
        assert_eq!(SDI_IOC_GETID, 0x8004_3d81);
        // _IO('=', 131) = (0 << 30) | (0 << 16) | (b'=' << 8) | 131
        assert_eq!(SDI_IOC_QBUF, 0x0000_3d83);
        assert_eq!(SDI_IOC_QBUF_DEPRECATED, 0x8004_3d83);
        assert_eq!(SDI_IOC_QBUF_DEPRECATED2, 0x4004_3d83);
        assert_eq!(SDI_IOC_DQBUF, 0x0000_3d84);
    }

    #[test]
    fn event_and_capability_bitmasks() {
        let tx = SdiTxEvents::new(SDI_EVENT_TX_BUFFER | SDI_EVENT_TX_DATA);
        assert!(tx.buffer_underrun());
        assert!(!tx.fifo_underrun());
        assert!(tx.data_change());

        let rx = SdiRxEvents::new(SDI_EVENT_RX_FIFO | SDI_EVENT_RX_CARRIER);
        assert!(!rx.buffer_overrun());
        assert!(rx.fifo_overrun());
        assert!(rx.carrier_change());

        assert!(SdiCapabilities::new(SDI_CAP_TX_RXCLKSRC).supports_tx_rxclksrc());
        assert!(!SdiCapabilities::new(0).supports_tx_rxclksrc());
    }

    #[test]
    fn buffer_defaults_and_validation() {
        assert!(SdiBufferConfig::default_tx().validate_tx().is_ok());
        assert!(SdiBufferConfig::default_rx().validate_rx().is_ok());

        let too_few = SdiBufferConfig {
            buffers: 1,
            bufsize: SDI_RX_BUFSIZE_MIN,
        };
        assert!(too_few.validate_rx().is_err());

        let unaligned = SdiBufferConfig {
            buffers: SDI_TX_BUFFERS_MIN,
            bufsize: SDI_TX_BUFSIZE_MIN + 2,
        };
        assert!(unaligned.validate_tx().is_err());
    }

    #[test]
    fn enum_conversions() {
        assert_eq!(
            SdiTxClockSource::try_from(SDI_CTL_TX_CLKSRC_RX).unwrap(),
            SdiTxClockSource::RxRecovered
        );
        assert!(SdiTxClockSource::try_from(99).is_err());

        assert_eq!(SdiMode::try_from(SDI_CTL_MODE_10BIT).unwrap(), SdiMode::Bit10);
        assert!(SdiMode::try_from(2).is_err());
    }
}
