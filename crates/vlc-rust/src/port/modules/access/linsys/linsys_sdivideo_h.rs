//! Pure-Rust port of `videolan/vlc` `modules/access/linsys/linsys_sdivideo.h`
//! (Linear Systems Ltd. `sdivideo.h` Linux user-space API for SMPTE 292M and
//! SMPTE 259M-C interface boards).
//!
//! Upstream provenance:
//! - File: `modules/access/linsys/linsys_sdivideo.h` in `videolan/vlc`
//! - Upstream header copyright (C) 2009-2010 Linear Systems Ltd. (BSD-3-Clause)
//! - VLC repository license: LGPL-2.1-or-later / GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;

// ============================================================================
// Driver info & buffer limits
// ============================================================================

/// Linux kernel driver name for Linear Systems SDI video boards.
pub const SDIVIDEO_DRIVER_NAME: &str = "sdivideo";

/// Major device number (0 = dynamic allocation).
pub const SDIVIDEO_MAJOR: u32 = 0;

/// Minimum number of transmit buffers (must be at least 2).
pub const SDIVIDEO_TX_BUFFERS_MIN: u32 = 2;

/// Minimum transmit buffer size in bytes (positive, divisible by 4, and large
/// enough to avoid exhausting onboard FIFOs faster than interrupts are handled).
pub const SDIVIDEO_TX_BUFSIZE_MIN: u32 = 1024;

/// Minimum number of receive buffers (must be at least 2).
pub const SDIVIDEO_RX_BUFFERS_MIN: u32 = 2;

/// Minimum receive buffer size in bytes (must be positive and divisible by 4).
pub const SDIVIDEO_RX_BUFSIZE_MIN: u32 = 8;

/// Default number of transmit buffers (must be at least 2).
pub const SDIVIDEO_TX_BUFFERS: u32 = 30;

/// Default transmit buffer size in bytes (must be positive and divisible by 4).
pub const SDIVIDEO_TX_BUFSIZE: u32 = 1_843_200;

/// Default number of receive buffers (must be at least 2).
pub const SDIVIDEO_RX_BUFFERS: u32 = 30;

/// Default receive buffer size in bytes (must be positive and divisible by 4).
pub const SDIVIDEO_RX_BUFSIZE: u32 = 1_843_200;

// ============================================================================
// Linux ioctl() encoding helpers & definitions
// ============================================================================

/// Ioctl magic number for `sdivideo` (`'='`).
pub const SDIVIDEO_IOC_MAGIC: u8 = b'=';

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

/// Construct a generic Linux `_IOC(dir, type, nr, size)` request code.
pub const fn sdivideo_ioc(dir: u32, ioc_type: u8, nr: u8, size: usize) -> u32 {
    ((dir & 0x3) << IOC_DIRSHIFT)
        | ((ioc_type as u32) << IOC_TYPESHIFT)
        | ((nr as u32) << IOC_NRSHIFT)
        | (((size as u32) & 0x3fff) << IOC_SIZESHIFT)
}

/// Construct a Linux `_IO(type, nr)` request code.
pub const fn sdivideo_io(ioc_type: u8, nr: u8) -> u32 {
    sdivideo_ioc(IOC_NONE, ioc_type, nr, 0)
}

/// Construct a Linux `_IOR(type, nr, size)` request code.
pub const fn sdivideo_ior(ioc_type: u8, nr: u8, size: usize) -> u32 {
    sdivideo_ioc(IOC_READ, ioc_type, nr, size)
}

/// Construct a Linux `_IOW(type, nr, size)` request code.
pub const fn sdivideo_iow(ioc_type: u8, nr: u8, size: usize) -> u32 {
    sdivideo_ioc(IOC_WRITE, ioc_type, nr, size)
}

const SIZEOF_UINT: usize = std::mem::size_of::<u32>();
const SIZEOF_INT: usize = std::mem::size_of::<i32>();

pub const SDIVIDEO_IOC_TXGETCAP: u32 = sdivideo_ior(SDIVIDEO_IOC_MAGIC, 1, SIZEOF_UINT);
pub const SDIVIDEO_IOC_TXGETEVENTS: u32 = sdivideo_ior(SDIVIDEO_IOC_MAGIC, 2, SIZEOF_UINT);
pub const SDIVIDEO_IOC_TXGETBUFLEVEL: u32 = sdivideo_ior(SDIVIDEO_IOC_MAGIC, 3, SIZEOF_UINT);
pub const SDIVIDEO_IOC_TXGETTXD: u32 = sdivideo_ior(SDIVIDEO_IOC_MAGIC, 4, SIZEOF_INT);
pub const SDIVIDEO_IOC_TXGETREF: u32 = sdivideo_ior(SDIVIDEO_IOC_MAGIC, 5, SIZEOF_UINT);

pub const SDIVIDEO_IOC_RXGETCAP: u32 = sdivideo_ior(SDIVIDEO_IOC_MAGIC, 65, SIZEOF_UINT);
pub const SDIVIDEO_IOC_RXGETEVENTS: u32 = sdivideo_ior(SDIVIDEO_IOC_MAGIC, 66, SIZEOF_UINT);
pub const SDIVIDEO_IOC_RXGETBUFLEVEL: u32 = sdivideo_ior(SDIVIDEO_IOC_MAGIC, 67, SIZEOF_UINT);
pub const SDIVIDEO_IOC_RXGETCARRIER: u32 = sdivideo_ior(SDIVIDEO_IOC_MAGIC, 68, SIZEOF_INT);
pub const SDIVIDEO_IOC_RXGETSTATUS: u32 = sdivideo_ior(SDIVIDEO_IOC_MAGIC, 69, SIZEOF_INT);
pub const SDIVIDEO_IOC_RXGETYCRCERROR: u32 = sdivideo_ior(SDIVIDEO_IOC_MAGIC, 70, SIZEOF_UINT);
pub const SDIVIDEO_IOC_RXGETCCRCERROR: u32 = sdivideo_ior(SDIVIDEO_IOC_MAGIC, 71, SIZEOF_UINT);
pub const SDIVIDEO_IOC_RXGETVIDSTATUS: u32 = sdivideo_ior(SDIVIDEO_IOC_MAGIC, 72, SIZEOF_UINT);

pub const SDIVIDEO_IOC_GETID: u32 = sdivideo_ior(SDIVIDEO_IOC_MAGIC, 129, SIZEOF_UINT);
pub const SDIVIDEO_IOC_GETVERSION: u32 = sdivideo_ior(SDIVIDEO_IOC_MAGIC, 130, SIZEOF_UINT);
/// Compatibility ioctl for applications compiled against the older API.
pub const SDIVIDEO_IOC_QBUF_DEPRECATED: u32 = sdivideo_iow(SDIVIDEO_IOC_MAGIC, 131, SIZEOF_UINT);
pub const SDIVIDEO_IOC_QBUF: u32 = sdivideo_io(SDIVIDEO_IOC_MAGIC, 131);
/// Compatibility ioctl for applications compiled against the older API.
pub const SDIVIDEO_IOC_DQBUF_DEPRECATED: u32 = sdivideo_iow(SDIVIDEO_IOC_MAGIC, 132, SIZEOF_UINT);
pub const SDIVIDEO_IOC_DQBUF: u32 = sdivideo_io(SDIVIDEO_IOC_MAGIC, 132);

// ============================================================================
// Transmitter event flag bit locations
// ============================================================================

pub const SDIVIDEO_EVENT_TX_BUFFER_ORDER: u32 = 0;
pub const SDIVIDEO_EVENT_TX_BUFFER: u32 = 1 << SDIVIDEO_EVENT_TX_BUFFER_ORDER;
pub const SDIVIDEO_EVENT_TX_FIFO_ORDER: u32 = 1;
pub const SDIVIDEO_EVENT_TX_FIFO: u32 = 1 << SDIVIDEO_EVENT_TX_FIFO_ORDER;
pub const SDIVIDEO_EVENT_TX_DATA_ORDER: u32 = 2;
pub const SDIVIDEO_EVENT_TX_DATA: u32 = 1 << SDIVIDEO_EVENT_TX_DATA_ORDER;
pub const SDIVIDEO_EVENT_TX_REF_ORDER: u32 = 3;
pub const SDIVIDEO_EVENT_TX_REF: u32 = 1 << SDIVIDEO_EVENT_TX_REF_ORDER;

// ============================================================================
// Receiver event flag bit locations
// ============================================================================

pub const SDIVIDEO_EVENT_RX_BUFFER_ORDER: u32 = 0;
pub const SDIVIDEO_EVENT_RX_BUFFER: u32 = 1 << SDIVIDEO_EVENT_RX_BUFFER_ORDER;
pub const SDIVIDEO_EVENT_RX_FIFO_ORDER: u32 = 1;
pub const SDIVIDEO_EVENT_RX_FIFO: u32 = 1 << SDIVIDEO_EVENT_RX_FIFO_ORDER;
pub const SDIVIDEO_EVENT_RX_CARRIER_ORDER: u32 = 2;
pub const SDIVIDEO_EVENT_RX_CARRIER: u32 = 1 << SDIVIDEO_EVENT_RX_CARRIER_ORDER;
pub const SDIVIDEO_EVENT_RX_DATA_ORDER: u32 = 3;
pub const SDIVIDEO_EVENT_RX_DATA: u32 = 1 << SDIVIDEO_EVENT_RX_DATA_ORDER;
pub const SDIVIDEO_EVENT_RX_STD_ORDER: u32 = 4;
pub const SDIVIDEO_EVENT_RX_STD: u32 = 1 << SDIVIDEO_EVENT_RX_STD_ORDER;

// ============================================================================
// Interface capabilities
// ============================================================================

pub const SDIVIDEO_CAP_RX_CD: u32 = 0x0000_0001;
pub const SDIVIDEO_CAP_RX_DATA: u32 = 0x0000_0002;
pub const SDIVIDEO_CAP_RX_ERR_COUNT: u32 = 0x0000_0004;
pub const SDIVIDEO_CAP_RX_VBI: u32 = 0x0000_0008;
pub const SDIVIDEO_CAP_RX_RAWMODE: u32 = 0x0000_0010;
pub const SDIVIDEO_CAP_RX_DEINTERLACING: u32 = 0x0000_0020;

// ============================================================================
// Transmitter clock source settings
// ============================================================================

pub const SDIVIDEO_CTL_TX_CLKSRC_ONBOARD: u32 = 0;
pub const SDIVIDEO_CTL_TX_CLKSRC_NTSC: u32 = 1;
pub const SDIVIDEO_CTL_TX_CLKSRC_PAL: u32 = 2;
pub const SDIVIDEO_CTL_TX_CLKSRC_525P: u32 = 3;
pub const SDIVIDEO_CTL_TX_CLKSRC_625P: u32 = 4;
pub const SDIVIDEO_CTL_TX_CLKSRC_720P_60: u32 = 5;
pub const SDIVIDEO_CTL_TX_CLKSRC_720P_59_94: u32 = 6;
pub const SDIVIDEO_CTL_TX_CLKSRC_720P_50: u32 = 7;
pub const SDIVIDEO_CTL_TX_CLKSRC_720P_30: u32 = 8;
pub const SDIVIDEO_CTL_TX_CLKSRC_720P_29_97: u32 = 9;
pub const SDIVIDEO_CTL_TX_CLKSRC_720P_25: u32 = 10;
pub const SDIVIDEO_CTL_TX_CLKSRC_720P_24: u32 = 11;
pub const SDIVIDEO_CTL_TX_CLKSRC_720P_23_98: u32 = 12;
pub const SDIVIDEO_CTL_TX_CLKSRC_1080P_60: u32 = 13;
pub const SDIVIDEO_CTL_TX_CLKSRC_1080P_59_94: u32 = 14;
pub const SDIVIDEO_CTL_TX_CLKSRC_1080P_50: u32 = 15;
pub const SDIVIDEO_CTL_TX_CLKSRC_1080P_30: u32 = 16;
pub const SDIVIDEO_CTL_TX_CLKSRC_1080P_29_97: u32 = 17;
pub const SDIVIDEO_CTL_TX_CLKSRC_1080P_25: u32 = 18;
pub const SDIVIDEO_CTL_TX_CLKSRC_1080P_24: u32 = 19;
pub const SDIVIDEO_CTL_TX_CLKSRC_1080P_23_98: u32 = 20;
pub const SDIVIDEO_CTL_TX_CLKSRC_1080I_60: u32 = 21;
pub const SDIVIDEO_CTL_TX_CLKSRC_1080I_59_94: u32 = 22;
pub const SDIVIDEO_CTL_TX_CLKSRC_1080I_50: u32 = 23;

// ============================================================================
// Mode settings
// ============================================================================

pub const SDIVIDEO_CTL_MODE_UYVY: u32 = 0;
pub const SDIVIDEO_CTL_MODE_V210: u32 = 1;
pub const SDIVIDEO_CTL_MODE_V210_DEINTERLACE: u32 = 2;
pub const SDIVIDEO_CTL_MODE_RAW: u32 = 3;

// ============================================================================
// Frame mode settings
// ============================================================================

pub const SDIVIDEO_CTL_UNLOCKED: u32 = 0;
pub const SDIVIDEO_CTL_SMPTE_125M_486I_59_94HZ: u32 = 1;
pub const SDIVIDEO_CTL_BT_601_576I_50HZ: u32 = 2;
pub const SDIVIDEO_CTL_SMPTE_260M_1035I_60HZ: u32 = 5;
pub const SDIVIDEO_CTL_SMPTE_260M_1035I_59_94HZ: u32 = 6;
pub const SDIVIDEO_CTL_SMPTE_295M_1080I_50HZ: u32 = 7;
pub const SDIVIDEO_CTL_SMPTE_274M_1080I_60HZ: u32 = 8;
pub const SDIVIDEO_CTL_SMPTE_274M_1080PSF_30HZ: u32 = 9;
pub const SDIVIDEO_CTL_SMPTE_274M_1080I_59_94HZ: u32 = 10;
pub const SDIVIDEO_CTL_SMPTE_274M_1080PSF_29_97HZ: u32 = 11;
pub const SDIVIDEO_CTL_SMPTE_274M_1080I_50HZ: u32 = 12;
pub const SDIVIDEO_CTL_SMPTE_274M_1080PSF_25HZ: u32 = 13;
pub const SDIVIDEO_CTL_SMPTE_274M_1080PSF_24HZ: u32 = 14;
pub const SDIVIDEO_CTL_SMPTE_274M_1080PSF_23_98HZ: u32 = 15;
pub const SDIVIDEO_CTL_SMPTE_274M_1080P_30HZ: u32 = 16;
pub const SDIVIDEO_CTL_SMPTE_274M_1080P_29_97HZ: u32 = 17;
pub const SDIVIDEO_CTL_SMPTE_274M_1080P_25HZ: u32 = 18;
pub const SDIVIDEO_CTL_SMPTE_274M_1080P_24HZ: u32 = 19;
pub const SDIVIDEO_CTL_SMPTE_274M_1080P_23_98HZ: u32 = 20;
pub const SDIVIDEO_CTL_SMPTE_296M_720P_60HZ: u32 = 21;
pub const SDIVIDEO_CTL_SMPTE_296M_720P_59_94HZ: u32 = 22;
pub const SDIVIDEO_CTL_SMPTE_296M_720P_50HZ: u32 = 23;
pub const SDIVIDEO_CTL_SMPTE_296M_720P_30HZ: u32 = 24;
pub const SDIVIDEO_CTL_SMPTE_296M_720P_29_97HZ: u32 = 25;
pub const SDIVIDEO_CTL_SMPTE_296M_720P_25HZ: u32 = 26;
pub const SDIVIDEO_CTL_SMPTE_296M_720P_24HZ: u32 = 27;
pub const SDIVIDEO_CTL_SMPTE_296M_720P_23_98HZ: u32 = 28;

// ============================================================================
// Typed Pure-Rust wrappers & validation helpers
// ============================================================================

/// Strongly-typed transmitter event bitmask (`SDIVIDEO_EVENT_TX_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct TxEventFlags(pub u32);

impl TxEventFlags {
    pub const BUFFER: Self = Self(SDIVIDEO_EVENT_TX_BUFFER);
    pub const FIFO: Self = Self(SDIVIDEO_EVENT_TX_FIFO);
    pub const DATA: Self = Self(SDIVIDEO_EVENT_TX_DATA);
    pub const REF: Self = Self(SDIVIDEO_EVENT_TX_REF);

    /// Returns `true` if all bits in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Strongly-typed receiver event bitmask (`SDIVIDEO_EVENT_RX_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct RxEventFlags(pub u32);

impl RxEventFlags {
    pub const BUFFER: Self = Self(SDIVIDEO_EVENT_RX_BUFFER);
    pub const FIFO: Self = Self(SDIVIDEO_EVENT_RX_FIFO);
    pub const CARRIER: Self = Self(SDIVIDEO_EVENT_RX_CARRIER);
    pub const DATA: Self = Self(SDIVIDEO_EVENT_RX_DATA);
    pub const STD: Self = Self(SDIVIDEO_EVENT_RX_STD);

    /// Returns `true` if all bits in `other` are set in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Strongly-typed receiver interface capability bitmask (`SDIVIDEO_CAP_RX_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct RxCapabilities(pub u32);

impl RxCapabilities {
    pub const CD: Self = Self(SDIVIDEO_CAP_RX_CD);
    pub const DATA: Self = Self(SDIVIDEO_CAP_RX_DATA);
    pub const ERR_COUNT: Self = Self(SDIVIDEO_CAP_RX_ERR_COUNT);
    pub const VBI: Self = Self(SDIVIDEO_CAP_RX_VBI);
    pub const RAWMODE: Self = Self(SDIVIDEO_CAP_RX_RAWMODE);
    pub const DEINTERLACING: Self = Self(SDIVIDEO_CAP_RX_DEINTERLACING);

    /// Returns `true` if all capability bits in `other` are present in `self`.
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Transmitter clock source setting (`SDIVIDEO_CTL_TX_CLKSRC_*`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TxClockSource {
    #[default]
    Onboard = SDIVIDEO_CTL_TX_CLKSRC_ONBOARD,
    Ntsc = SDIVIDEO_CTL_TX_CLKSRC_NTSC,
    Pal = SDIVIDEO_CTL_TX_CLKSRC_PAL,
    F525p = SDIVIDEO_CTL_TX_CLKSRC_525P,
    F625p = SDIVIDEO_CTL_TX_CLKSRC_625P,
    F720p60 = SDIVIDEO_CTL_TX_CLKSRC_720P_60,
    F720p59_94 = SDIVIDEO_CTL_TX_CLKSRC_720P_59_94,
    F720p50 = SDIVIDEO_CTL_TX_CLKSRC_720P_50,
    F720p30 = SDIVIDEO_CTL_TX_CLKSRC_720P_30,
    F720p29_97 = SDIVIDEO_CTL_TX_CLKSRC_720P_29_97,
    F720p25 = SDIVIDEO_CTL_TX_CLKSRC_720P_25,
    F720p24 = SDIVIDEO_CTL_TX_CLKSRC_720P_24,
    F720p23_98 = SDIVIDEO_CTL_TX_CLKSRC_720P_23_98,
    F1080p60 = SDIVIDEO_CTL_TX_CLKSRC_1080P_60,
    F1080p59_94 = SDIVIDEO_CTL_TX_CLKSRC_1080P_59_94,
    F1080p50 = SDIVIDEO_CTL_TX_CLKSRC_1080P_50,
    F1080p30 = SDIVIDEO_CTL_TX_CLKSRC_1080P_30,
    F1080p29_97 = SDIVIDEO_CTL_TX_CLKSRC_1080P_29_97,
    F1080p25 = SDIVIDEO_CTL_TX_CLKSRC_1080P_25,
    F1080p24 = SDIVIDEO_CTL_TX_CLKSRC_1080P_24,
    F1080p23_98 = SDIVIDEO_CTL_TX_CLKSRC_1080P_23_98,
    F1080i60 = SDIVIDEO_CTL_TX_CLKSRC_1080I_60,
    F1080i59_94 = SDIVIDEO_CTL_TX_CLKSRC_1080I_59_94,
    F1080i50 = SDIVIDEO_CTL_TX_CLKSRC_1080I_50,
}

impl TryFrom<u32> for TxClockSource {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            SDIVIDEO_CTL_TX_CLKSRC_ONBOARD => Ok(Self::Onboard),
            SDIVIDEO_CTL_TX_CLKSRC_NTSC => Ok(Self::Ntsc),
            SDIVIDEO_CTL_TX_CLKSRC_PAL => Ok(Self::Pal),
            SDIVIDEO_CTL_TX_CLKSRC_525P => Ok(Self::F525p),
            SDIVIDEO_CTL_TX_CLKSRC_625P => Ok(Self::F625p),
            SDIVIDEO_CTL_TX_CLKSRC_720P_60 => Ok(Self::F720p60),
            SDIVIDEO_CTL_TX_CLKSRC_720P_59_94 => Ok(Self::F720p59_94),
            SDIVIDEO_CTL_TX_CLKSRC_720P_50 => Ok(Self::F720p50),
            SDIVIDEO_CTL_TX_CLKSRC_720P_30 => Ok(Self::F720p30),
            SDIVIDEO_CTL_TX_CLKSRC_720P_29_97 => Ok(Self::F720p29_97),
            SDIVIDEO_CTL_TX_CLKSRC_720P_25 => Ok(Self::F720p25),
            SDIVIDEO_CTL_TX_CLKSRC_720P_24 => Ok(Self::F720p24),
            SDIVIDEO_CTL_TX_CLKSRC_720P_23_98 => Ok(Self::F720p23_98),
            SDIVIDEO_CTL_TX_CLKSRC_1080P_60 => Ok(Self::F1080p60),
            SDIVIDEO_CTL_TX_CLKSRC_1080P_59_94 => Ok(Self::F1080p59_94),
            SDIVIDEO_CTL_TX_CLKSRC_1080P_50 => Ok(Self::F1080p50),
            SDIVIDEO_CTL_TX_CLKSRC_1080P_30 => Ok(Self::F1080p30),
            SDIVIDEO_CTL_TX_CLKSRC_1080P_29_97 => Ok(Self::F1080p29_97),
            SDIVIDEO_CTL_TX_CLKSRC_1080P_25 => Ok(Self::F1080p25),
            SDIVIDEO_CTL_TX_CLKSRC_1080P_24 => Ok(Self::F1080p24),
            SDIVIDEO_CTL_TX_CLKSRC_1080P_23_98 => Ok(Self::F1080p23_98),
            SDIVIDEO_CTL_TX_CLKSRC_1080I_60 => Ok(Self::F1080i60),
            SDIVIDEO_CTL_TX_CLKSRC_1080I_59_94 => Ok(Self::F1080i59_94),
            SDIVIDEO_CTL_TX_CLKSRC_1080I_50 => Ok(Self::F1080i50),
            other => Err(VlcError::InvalidArg(format!("unknown TxClockSource: {other}"))),
        }
    }
}

/// SDI pixel/transport mode setting (`SDIVIDEO_CTL_MODE_*`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SdiVideoMode {
    #[default]
    Uyvy = SDIVIDEO_CTL_MODE_UYVY,
    V210 = SDIVIDEO_CTL_MODE_V210,
    V210Deinterlace = SDIVIDEO_CTL_MODE_V210_DEINTERLACE,
    Raw = SDIVIDEO_CTL_MODE_RAW,
}

impl TryFrom<u32> for SdiVideoMode {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            SDIVIDEO_CTL_MODE_UYVY => Ok(Self::Uyvy),
            SDIVIDEO_CTL_MODE_V210 => Ok(Self::V210),
            SDIVIDEO_CTL_MODE_V210_DEINTERLACE => Ok(Self::V210Deinterlace),
            SDIVIDEO_CTL_MODE_RAW => Ok(Self::Raw),
            other => Err(VlcError::InvalidArg(format!("unknown SdiVideoMode: {other}"))),
        }
    }
}

/// Detected or configured SDI frame mode (`SDIVIDEO_CTL_*`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SdiFrameMode {
    #[default]
    Unlocked = SDIVIDEO_CTL_UNLOCKED,
    Smpte125m486i59_94Hz = SDIVIDEO_CTL_SMPTE_125M_486I_59_94HZ,
    Bt601576i50Hz = SDIVIDEO_CTL_BT_601_576I_50HZ,
    Smpte260m1035i60Hz = SDIVIDEO_CTL_SMPTE_260M_1035I_60HZ,
    Smpte260m1035i59_94Hz = SDIVIDEO_CTL_SMPTE_260M_1035I_59_94HZ,
    Smpte295m1080i50Hz = SDIVIDEO_CTL_SMPTE_295M_1080I_50HZ,
    Smpte274m1080i60Hz = SDIVIDEO_CTL_SMPTE_274M_1080I_60HZ,
    Smpte274m1080Psf30Hz = SDIVIDEO_CTL_SMPTE_274M_1080PSF_30HZ,
    Smpte274m1080i59_94Hz = SDIVIDEO_CTL_SMPTE_274M_1080I_59_94HZ,
    Smpte274m1080Psf29_97Hz = SDIVIDEO_CTL_SMPTE_274M_1080PSF_29_97HZ,
    Smpte274m1080i50Hz = SDIVIDEO_CTL_SMPTE_274M_1080I_50HZ,
    Smpte274m1080Psf25Hz = SDIVIDEO_CTL_SMPTE_274M_1080PSF_25HZ,
    Smpte274m1080Psf24Hz = SDIVIDEO_CTL_SMPTE_274M_1080PSF_24HZ,
    Smpte274m1080Psf23_98Hz = SDIVIDEO_CTL_SMPTE_274M_1080PSF_23_98HZ,
    Smpte274m1080p30Hz = SDIVIDEO_CTL_SMPTE_274M_1080P_30HZ,
    Smpte274m1080p29_97Hz = SDIVIDEO_CTL_SMPTE_274M_1080P_29_97HZ,
    Smpte274m1080p25Hz = SDIVIDEO_CTL_SMPTE_274M_1080P_25HZ,
    Smpte274m1080p24Hz = SDIVIDEO_CTL_SMPTE_274M_1080P_24HZ,
    Smpte274m1080p23_98Hz = SDIVIDEO_CTL_SMPTE_274M_1080P_23_98HZ,
    Smpte296m720p60Hz = SDIVIDEO_CTL_SMPTE_296M_720P_60HZ,
    Smpte296m720p59_94Hz = SDIVIDEO_CTL_SMPTE_296M_720P_59_94HZ,
    Smpte296m720p50Hz = SDIVIDEO_CTL_SMPTE_296M_720P_50HZ,
    Smpte296m720p30Hz = SDIVIDEO_CTL_SMPTE_296M_720P_30HZ,
    Smpte296m720p29_97Hz = SDIVIDEO_CTL_SMPTE_296M_720P_29_97HZ,
    Smpte296m720p25Hz = SDIVIDEO_CTL_SMPTE_296M_720P_25HZ,
    Smpte296m720p24Hz = SDIVIDEO_CTL_SMPTE_296M_720P_24HZ,
    Smpte296m720p23_98Hz = SDIVIDEO_CTL_SMPTE_296M_720P_23_98HZ,
}

impl SdiFrameMode {
    /// Returns the frame rate as a `VlcRational` (frames/sec), or `None` when unlocked.
    pub const fn frame_rate(self) -> Option<VlcRational> {
        match self {
            Self::Unlocked => None,
            Self::Smpte125m486i59_94Hz
            | Self::Smpte260m1035i59_94Hz
            | Self::Smpte274m1080i59_94Hz
            | Self::Smpte274m1080Psf29_97Hz
            | Self::Smpte274m1080p29_97Hz
            | Self::Smpte296m720p29_97Hz => Some(VlcRational::new(30_000, 1001)),
            Self::Bt601576i50Hz
            | Self::Smpte295m1080i50Hz
            | Self::Smpte274m1080i50Hz
            | Self::Smpte274m1080Psf25Hz
            | Self::Smpte274m1080p25Hz
            | Self::Smpte296m720p25Hz => Some(VlcRational::new(25, 1)),
            Self::Smpte260m1035i60Hz
            | Self::Smpte274m1080i60Hz
            | Self::Smpte274m1080Psf30Hz
            | Self::Smpte274m1080p30Hz
            | Self::Smpte296m720p30Hz => Some(VlcRational::new(30, 1)),
            Self::Smpte274m1080Psf24Hz
            | Self::Smpte274m1080p24Hz
            | Self::Smpte296m720p24Hz => Some(VlcRational::new(24, 1)),
            Self::Smpte274m1080Psf23_98Hz
            | Self::Smpte274m1080p23_98Hz
            | Self::Smpte296m720p23_98Hz => Some(VlcRational::new(24_000, 1001)),
            Self::Smpte296m720p60Hz => Some(VlcRational::new(60, 1)),
            Self::Smpte296m720p59_94Hz => Some(VlcRational::new(60_000, 1001)),
            Self::Smpte296m720p50Hz => Some(VlcRational::new(50, 1)),
        }
    }

    /// Returns active `(width, height)` in pixels for standard modes, or `None` when unlocked.
    pub const fn dimensions(self) -> Option<(u32, u32)> {
        match self {
            Self::Unlocked => None,
            Self::Smpte125m486i59_94Hz => Some((720, 486)),
            Self::Bt601576i50Hz => Some((720, 576)),
            Self::Smpte260m1035i60Hz | Self::Smpte260m1035i59_94Hz => Some((1920, 1035)),
            Self::Smpte295m1080i50Hz
            | Self::Smpte274m1080i60Hz
            | Self::Smpte274m1080Psf30Hz
            | Self::Smpte274m1080i59_94Hz
            | Self::Smpte274m1080Psf29_97Hz
            | Self::Smpte274m1080i50Hz
            | Self::Smpte274m1080Psf25Hz
            | Self::Smpte274m1080Psf24Hz
            | Self::Smpte274m1080Psf23_98Hz
            | Self::Smpte274m1080p30Hz
            | Self::Smpte274m1080p29_97Hz
            | Self::Smpte274m1080p25Hz
            | Self::Smpte274m1080p24Hz
            | Self::Smpte274m1080p23_98Hz => Some((1920, 1080)),
            Self::Smpte296m720p60Hz
            | Self::Smpte296m720p59_94Hz
            | Self::Smpte296m720p50Hz
            | Self::Smpte296m720p30Hz
            | Self::Smpte296m720p29_97Hz
            | Self::Smpte296m720p25Hz
            | Self::Smpte296m720p24Hz
            | Self::Smpte296m720p23_98Hz => Some((1280, 720)),
        }
    }

    /// Returns `true` for interlaced field-based modes (excludes PsF and progressive).
    pub const fn is_interlaced(self) -> bool {
        matches!(
            self,
            Self::Smpte125m486i59_94Hz
                | Self::Bt601576i50Hz
                | Self::Smpte260m1035i60Hz
                | Self::Smpte260m1035i59_94Hz
                | Self::Smpte295m1080i50Hz
                | Self::Smpte274m1080i60Hz
                | Self::Smpte274m1080i59_94Hz
                | Self::Smpte274m1080i50Hz
        )
    }
}

impl TryFrom<u32> for SdiFrameMode {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        match value {
            SDIVIDEO_CTL_UNLOCKED => Ok(Self::Unlocked),
            SDIVIDEO_CTL_SMPTE_125M_486I_59_94HZ => Ok(Self::Smpte125m486i59_94Hz),
            SDIVIDEO_CTL_BT_601_576I_50HZ => Ok(Self::Bt601576i50Hz),
            SDIVIDEO_CTL_SMPTE_260M_1035I_60HZ => Ok(Self::Smpte260m1035i60Hz),
            SDIVIDEO_CTL_SMPTE_260M_1035I_59_94HZ => Ok(Self::Smpte260m1035i59_94Hz),
            SDIVIDEO_CTL_SMPTE_295M_1080I_50HZ => Ok(Self::Smpte295m1080i50Hz),
            SDIVIDEO_CTL_SMPTE_274M_1080I_60HZ => Ok(Self::Smpte274m1080i60Hz),
            SDIVIDEO_CTL_SMPTE_274M_1080PSF_30HZ => Ok(Self::Smpte274m1080Psf30Hz),
            SDIVIDEO_CTL_SMPTE_274M_1080I_59_94HZ => Ok(Self::Smpte274m1080i59_94Hz),
            SDIVIDEO_CTL_SMPTE_274M_1080PSF_29_97HZ => Ok(Self::Smpte274m1080Psf29_97Hz),
            SDIVIDEO_CTL_SMPTE_274M_1080I_50HZ => Ok(Self::Smpte274m1080i50Hz),
            SDIVIDEO_CTL_SMPTE_274M_1080PSF_25HZ => Ok(Self::Smpte274m1080Psf25Hz),
            SDIVIDEO_CTL_SMPTE_274M_1080PSF_24HZ => Ok(Self::Smpte274m1080Psf24Hz),
            SDIVIDEO_CTL_SMPTE_274M_1080PSF_23_98HZ => Ok(Self::Smpte274m1080Psf23_98Hz),
            SDIVIDEO_CTL_SMPTE_274M_1080P_30HZ => Ok(Self::Smpte274m1080p30Hz),
            SDIVIDEO_CTL_SMPTE_274M_1080P_29_97HZ => Ok(Self::Smpte274m1080p29_97Hz),
            SDIVIDEO_CTL_SMPTE_274M_1080P_25HZ => Ok(Self::Smpte274m1080p25Hz),
            SDIVIDEO_CTL_SMPTE_274M_1080P_24HZ => Ok(Self::Smpte274m1080p24Hz),
            SDIVIDEO_CTL_SMPTE_274M_1080P_23_98HZ => Ok(Self::Smpte274m1080p23_98Hz),
            SDIVIDEO_CTL_SMPTE_296M_720P_60HZ => Ok(Self::Smpte296m720p60Hz),
            SDIVIDEO_CTL_SMPTE_296M_720P_59_94HZ => Ok(Self::Smpte296m720p59_94Hz),
            SDIVIDEO_CTL_SMPTE_296M_720P_50HZ => Ok(Self::Smpte296m720p50Hz),
            SDIVIDEO_CTL_SMPTE_296M_720P_30HZ => Ok(Self::Smpte296m720p30Hz),
            SDIVIDEO_CTL_SMPTE_296M_720P_29_97HZ => Ok(Self::Smpte296m720p29_97Hz),
            SDIVIDEO_CTL_SMPTE_296M_720P_25HZ => Ok(Self::Smpte296m720p25Hz),
            SDIVIDEO_CTL_SMPTE_296M_720P_24HZ => Ok(Self::Smpte296m720p24Hz),
            SDIVIDEO_CTL_SMPTE_296M_720P_23_98HZ => Ok(Self::Smpte296m720p23_98Hz),
            other => Err(VlcError::InvalidArg(format!("unknown SdiFrameMode: {other}"))),
        }
    }
}

/// Validates transmit buffer count and byte size against `SDIVIDEO_TX_*_MIN` rules.
pub fn validate_tx_buffer_config(buffers: u32, bufsize: u32) -> VlcResult<()> {
    validate_buffer_config(
        "tx",
        buffers,
        bufsize,
        SDIVIDEO_TX_BUFFERS_MIN,
        SDIVIDEO_TX_BUFSIZE_MIN,
    )
}

/// Validates receive buffer count and byte size against `SDIVIDEO_RX_*_MIN` rules.
pub fn validate_rx_buffer_config(buffers: u32, bufsize: u32) -> VlcResult<()> {
    validate_buffer_config(
        "rx",
        buffers,
        bufsize,
        SDIVIDEO_RX_BUFFERS_MIN,
        SDIVIDEO_RX_BUFSIZE_MIN,
    )
}

fn validate_buffer_config(
    direction: &str,
    buffers: u32,
    bufsize: u32,
    min_buffers: u32,
    min_bufsize: u32,
) -> VlcResult<()> {
    if buffers < min_buffers {
        return Err(VlcError::InvalidArg(format!(
            "{direction} buffer count {buffers} must be >= {min_buffers}"
        )));
    }
    if bufsize < min_bufsize || bufsize % 4 != 0 {
        return Err(VlcError::InvalidArg(format!(
            "{direction} bufsize {bufsize} must be >= {min_bufsize} and divisible by 4"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_defaults_and_validation() {
        assert_eq!(SDIVIDEO_DRIVER_NAME, "sdivideo");
        assert_eq!(SDIVIDEO_MAJOR, 0);
        assert!(validate_tx_buffer_config(SDIVIDEO_TX_BUFFERS, SDIVIDEO_TX_BUFSIZE).is_ok());
        assert!(validate_rx_buffer_config(SDIVIDEO_RX_BUFFERS, SDIVIDEO_RX_BUFSIZE).is_ok());
        assert!(validate_tx_buffer_config(1, SDIVIDEO_TX_BUFSIZE_MIN).is_err());
        assert!(validate_tx_buffer_config(SDIVIDEO_TX_BUFFERS_MIN, 1020).is_err());
        assert!(validate_rx_buffer_config(SDIVIDEO_RX_BUFFERS_MIN, 10).is_err());
    }

    #[test]
    fn ioctl_codes_match_linux_layout() {
        // _IOR('=', 1, 4) -> dir=2 (bits 31:30), size=4 (bits 29:16), type=0x3d (bits 15:8), nr=1
        assert_eq!(SDIVIDEO_IOC_TXGETCAP, 0x8004_3d01);
        assert_eq!(SDIVIDEO_IOC_RXGETCAP, 0x8004_3d41);
        assert_eq!(SDIVIDEO_IOC_GETID, 0x8004_3d81);
        assert_eq!(SDIVIDEO_IOC_QBUF, 0x0000_3d83);
        assert_eq!(SDIVIDEO_IOC_QBUF_DEPRECATED, 0x4004_3d83);
        assert_eq!(SDIVIDEO_IOC_DQBUF, 0x0000_3d84);
        assert_eq!(SDIVIDEO_IOC_DQBUF_DEPRECATED, 0x4004_3d84);
    }

    #[test]
    fn event_and_capability_bitmasks() {
        let tx = TxEventFlags(SDIVIDEO_EVENT_TX_BUFFER | SDIVIDEO_EVENT_TX_REF);
        assert!(tx.contains(TxEventFlags::BUFFER));
        assert!(tx.contains(TxEventFlags::REF));
        assert!(!tx.contains(TxEventFlags::FIFO));

        let rx = RxEventFlags(SDIVIDEO_EVENT_RX_CARRIER | SDIVIDEO_EVENT_RX_STD);
        assert!(rx.contains(RxEventFlags::CARRIER));
        assert!(rx.contains(RxEventFlags::STD));
        assert!(!rx.contains(RxEventFlags::DATA));

        let caps = RxCapabilities(SDIVIDEO_CAP_RX_CD | SDIVIDEO_CAP_RX_DEINTERLACING);
        assert!(caps.contains(RxCapabilities::CD));
        assert!(caps.contains(RxCapabilities::DEINTERLACING));
        assert!(!caps.contains(RxCapabilities::RAWMODE));
    }

    #[test]
    fn enum_conversions_and_frame_mode_metadata() {
        for raw in 0..=23 {
            let clk = TxClockSource::try_from(raw).expect("valid clock source");
            assert_eq!(clk as u32, raw);
        }
        assert!(TxClockSource::try_from(24).is_err());

        for raw in 0..=3 {
            let mode = SdiVideoMode::try_from(raw).expect("valid mode");
            assert_eq!(mode as u32, raw);
        }
        assert!(SdiVideoMode::try_from(4).is_err());

        // Values 3 and 4 are intentionally unassigned in upstream linsys_sdivideo.h.
        assert!(SdiFrameMode::try_from(3).is_err());
        assert!(SdiFrameMode::try_from(4).is_err());
        assert!(SdiFrameMode::try_from(29).is_err());

        let ntsc = SdiFrameMode::try_from(SDIVIDEO_CTL_SMPTE_125M_486I_59_94HZ).unwrap();
        assert_eq!(ntsc.dimensions(), Some((720, 486)));
        assert_eq!(ntsc.frame_rate(), Some(VlcRational::new(30_000, 1001)));
        assert!(ntsc.is_interlaced());

        let hd720 = SdiFrameMode::try_from(SDIVIDEO_CTL_SMPTE_296M_720P_59_94HZ).unwrap();
        assert_eq!(hd720.dimensions(), Some((1280, 720)));
        assert_eq!(hd720.frame_rate(), Some(VlcRational::new(60_000, 1001)));
        assert!(!hd720.is_interlaced());
    }
}
