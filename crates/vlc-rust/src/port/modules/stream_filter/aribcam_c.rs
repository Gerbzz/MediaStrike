//! Pure-Rust port of `videolan/vlc` `modules/stream_filter/aribcam.c`.
//!
//! Upstream provenance:
//! - File: `modules/stream_filter/aribcam.c` ("ARIB STB-B25 software CAM stream filter")
//! - Copyright (C) 2014 VideoLAN and authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! The `aribcam` stream filter decrypts ARIB STD-B25 scrambled MPEG-2 Transport
//! Stream (188-byte packet) data using a B25 decoder and a B-CAS smart card
//! interface (`libaribb25`). This pure-Rust port preserves the module constants,
//! error tables, remainder block queue, `Open`/`Close`/`Read`/`Seek`/`Control`
//! state machine, and diagnostic logging behind safe Rust traits.

use std::collections::VecDeque;
use std::io::{self, Read, Seek, SeekFrom};
use std::marker::PhantomData;

use crate::prelude::*;

/// Module shortcut (`add_shortcut("aribcam")`).
pub const ARIBCAM_SHORTCUT: &str = "aribcam";

/// Module capability (`set_capability("stream_filter", 0)`).
pub const ARIBCAM_CAPABILITY: &str = "stream_filter";

/// Module capability priority (`0`).
pub const ARIBCAM_PRIORITY: i32 = 0;

/// Module description (`N_("ARIB STD-B25 Cam module")`).
pub const ARIBCAM_DESCRIPTION: &str = "ARIB STD-B25 Cam module";

/// ARIB STD-B25 scrambled TS packet size in bytes (`set_unit_size(..., 188)`).
pub const ARIB_STD_B25_TS_PACKET_SIZE: i32 = 188;

/// Default MULTI2 round count configured in `Open()` (`set_multi2_round(..., 4)`).
pub const ARIB_STD_B25_MULTI2_ROUND_DEFAULT: i32 = 4;

/// Minimum stream byte size required when stream size is known (`ARIB_STD_B25_TS_PROBING_MIN_DATA`).
///
/// Upstream `aribcam.c` obtains this threshold from `<aribb25/arib_std_b25.h>`;
/// two 188-byte MPEG-TS packets (376 bytes) is the minimum probing threshold.
pub const ARIB_STD_B25_TS_PROBING_MIN_DATA: u64 = 188 * 2;

/// Readiness bitmask flags referenced by `ALL_READY` in `aribcam.c`.
pub const UNIT_SIZE_READY: u32 = 1 << 0;
pub const ECM_READY: u32 = 1 << 1;
pub const PMT_READY: u32 = 1 << 2;
pub const ALL_READY: u32 = UNIT_SIZE_READY | ECM_READY | PMT_READY;

/// Error codes from `<aribb25/arib_std_b25_error_code.h>`.
pub const ARIB_STD_B25_ERROR_INVALID_PARAM: i8 = -1;
pub const ARIB_STD_B25_ERROR_NO_ENOUGH_MEMORY: i8 = -2;
pub const ARIB_STD_B25_ERROR_NON_TS_INPUT_STREAM: i8 = -3;
pub const ARIB_STD_B25_ERROR_NO_PAT_IN_HEAD_16M: i8 = -4;
pub const ARIB_STD_B25_ERROR_NO_PMT_IN_HEAD_32M: i8 = -5;
pub const ARIB_STD_B25_ERROR_NO_ECM_IN_HEAD_32M: i8 = -6;
pub const ARIB_STD_B25_ERROR_EMPTY_B_CAS_CARD: i8 = -7;
pub const ARIB_STD_B25_ERROR_INVALID_B_CAS_STATUS: i8 = -8;
pub const ARIB_STD_B25_ERROR_ECM_PROC_FAILURE: i8 = -9;
pub const ARIB_STD_B25_ERROR_DECRYPT_FAILURE: i8 = -10;
pub const ARIB_STD_B25_ERROR_PAT_PARSE_FAILURE: i8 = -11;
pub const ARIB_STD_B25_ERROR_PMT_PARSE_FAILURE: i8 = -12;
pub const ARIB_STD_B25_ERROR_ECM_PARSE_FAILURE: i8 = -13;
pub const ARIB_STD_B25_ERROR_CAT_PARSE_FAILURE: i8 = -14;
pub const ARIB_STD_B25_ERROR_EMM_PARSE_FAILURE: i8 = -15;
pub const ARIB_STD_B25_ERROR_EMM_PROC_FAILURE: i8 = -16;

/// Error codes from `<aribb25/b_cas_card_error_code.h>`.
pub const B_CAS_CARD_ERROR_INVALID_PARAMETER: i8 = -1;
pub const B_CAS_CARD_ERROR_NOT_INITIALIZED: i8 = -2;
pub const B_CAS_CARD_ERROR_NO_SMART_CARD_READER: i8 = -3;
pub const B_CAS_CARD_ERROR_ALL_READERS_CONNECTION_FAILED: i8 = -4;
pub const B_CAS_CARD_ERROR_NO_ENOUGH_MEMORY: i8 = -5;
pub const B_CAS_CARD_ERROR_TRANSMIT_FAILED: i8 = -6;

/// Typed ARIB STD-B25 error enum corresponding to `ARIB_STD_B25_ERROR_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i8)]
pub enum AribStdB25ErrorCode {
    InvalidParam = ARIB_STD_B25_ERROR_INVALID_PARAM,
    NoEnoughMemory = ARIB_STD_B25_ERROR_NO_ENOUGH_MEMORY,
    NonTsInputStream = ARIB_STD_B25_ERROR_NON_TS_INPUT_STREAM,
    NoPatInHead16M = ARIB_STD_B25_ERROR_NO_PAT_IN_HEAD_16M,
    NoPmtInHead32M = ARIB_STD_B25_ERROR_NO_PMT_IN_HEAD_32M,
    NoEcmInHead32M = ARIB_STD_B25_ERROR_NO_ECM_IN_HEAD_32M,
    EmptyBCasCard = ARIB_STD_B25_ERROR_EMPTY_B_CAS_CARD,
    InvalidBCasStatus = ARIB_STD_B25_ERROR_INVALID_B_CAS_STATUS,
    EcmProcFailure = ARIB_STD_B25_ERROR_ECM_PROC_FAILURE,
    DecryptFailure = ARIB_STD_B25_ERROR_DECRYPT_FAILURE,
    PatParseFailure = ARIB_STD_B25_ERROR_PAT_PARSE_FAILURE,
    PmtParseFailure = ARIB_STD_B25_ERROR_PMT_PARSE_FAILURE,
    EcmParseFailure = ARIB_STD_B25_ERROR_ECM_PARSE_FAILURE,
    CatParseFailure = ARIB_STD_B25_ERROR_CAT_PARSE_FAILURE,
    EmmParseFailure = ARIB_STD_B25_ERROR_EMM_PARSE_FAILURE,
    EmmProcFailure = ARIB_STD_B25_ERROR_EMM_PROC_FAILURE,
}

impl AribStdB25ErrorCode {
    /// Returns the raw `i8` error code.
    pub const fn code(self) -> i8 {
        self as i8
    }

    /// Converts a raw `i8` error code into [`AribStdB25ErrorCode`], if known.
    pub const fn from_code(code: i8) -> Option<Self> {
        match code {
            ARIB_STD_B25_ERROR_INVALID_PARAM => Some(Self::InvalidParam),
            ARIB_STD_B25_ERROR_NO_ENOUGH_MEMORY => Some(Self::NoEnoughMemory),
            ARIB_STD_B25_ERROR_NON_TS_INPUT_STREAM => Some(Self::NonTsInputStream),
            ARIB_STD_B25_ERROR_NO_PAT_IN_HEAD_16M => Some(Self::NoPatInHead16M),
            ARIB_STD_B25_ERROR_NO_PMT_IN_HEAD_32M => Some(Self::NoPmtInHead32M),
            ARIB_STD_B25_ERROR_NO_ECM_IN_HEAD_32M => Some(Self::NoEcmInHead32M),
            ARIB_STD_B25_ERROR_EMPTY_B_CAS_CARD => Some(Self::EmptyBCasCard),
            ARIB_STD_B25_ERROR_INVALID_B_CAS_STATUS => Some(Self::InvalidBCasStatus),
            ARIB_STD_B25_ERROR_ECM_PROC_FAILURE => Some(Self::EcmProcFailure),
            ARIB_STD_B25_ERROR_DECRYPT_FAILURE => Some(Self::DecryptFailure),
            ARIB_STD_B25_ERROR_PAT_PARSE_FAILURE => Some(Self::PatParseFailure),
            ARIB_STD_B25_ERROR_PMT_PARSE_FAILURE => Some(Self::PmtParseFailure),
            ARIB_STD_B25_ERROR_ECM_PARSE_FAILURE => Some(Self::EcmParseFailure),
            ARIB_STD_B25_ERROR_CAT_PARSE_FAILURE => Some(Self::CatParseFailure),
            ARIB_STD_B25_ERROR_EMM_PARSE_FAILURE => Some(Self::EmmParseFailure),
            ARIB_STD_B25_ERROR_EMM_PROC_FAILURE => Some(Self::EmmProcFailure),
            _ => None,
        }
    }

    /// Returns the human-readable error message from [`B25_ERRORS`].
    pub fn message(self) -> &'static str {
        get_error_message(self.code(), B25_ERRORS)
    }
}

/// Typed B-CAS card error enum corresponding to `B_CAS_CARD_ERROR_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i8)]
pub enum BCasCardErrorCode {
    InvalidParameter = B_CAS_CARD_ERROR_INVALID_PARAMETER,
    NotInitialized = B_CAS_CARD_ERROR_NOT_INITIALIZED,
    NoSmartCardReader = B_CAS_CARD_ERROR_NO_SMART_CARD_READER,
    AllReadersConnectionFailed = B_CAS_CARD_ERROR_ALL_READERS_CONNECTION_FAILED,
    NoEnoughMemory = B_CAS_CARD_ERROR_NO_ENOUGH_MEMORY,
    TransmitFailed = B_CAS_CARD_ERROR_TRANSMIT_FAILED,
}

impl BCasCardErrorCode {
    /// Returns the raw `i8` error code.
    pub const fn code(self) -> i8 {
        self as i8
    }

    /// Converts a raw `i8` error code into [`BCasCardErrorCode`], if known.
    pub const fn from_code(code: i8) -> Option<Self> {
        match code {
            B_CAS_CARD_ERROR_INVALID_PARAMETER => Some(Self::InvalidParameter),
            B_CAS_CARD_ERROR_NOT_INITIALIZED => Some(Self::NotInitialized),
            B_CAS_CARD_ERROR_NO_SMART_CARD_READER => Some(Self::NoSmartCardReader),
            B_CAS_CARD_ERROR_ALL_READERS_CONNECTION_FAILED => {
                Some(Self::AllReadersConnectionFailed)
            }
            B_CAS_CARD_ERROR_NO_ENOUGH_MEMORY => Some(Self::NoEnoughMemory),
            B_CAS_CARD_ERROR_TRANSMIT_FAILED => Some(Self::TransmitFailed),
            _ => None,
        }
    }

    /// Returns the human-readable error message from [`BCAS_ERRORS`].
    pub fn message(self) -> &'static str {
        get_error_message(self.code(), BCAS_ERRORS)
    }
}

/// Error code / message entry (`struct error_messages_s`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ErrorMessage {
    pub code: i8,
    pub message: &'static str,
}

/// Lookup table mirroring `b25_errors[]` in `aribcam.c`.
pub const B25_ERRORS: &[ErrorMessage] = &[
    ErrorMessage {
        code: ARIB_STD_B25_ERROR_INVALID_PARAM,
        message: "Invalid parameter",
    },
    ErrorMessage {
        code: ARIB_STD_B25_ERROR_NO_ENOUGH_MEMORY,
        message: "Not enough memory",
    },
    ErrorMessage {
        code: ARIB_STD_B25_ERROR_NON_TS_INPUT_STREAM,
        message: "Non TS input stream",
    },
    ErrorMessage {
        code: ARIB_STD_B25_ERROR_NO_PAT_IN_HEAD_16M,
        message: "No PAT in first 16MB",
    },
    ErrorMessage {
        code: ARIB_STD_B25_ERROR_NO_PMT_IN_HEAD_32M,
        message: "No PMT in first 32MB",
    },
    ErrorMessage {
        code: ARIB_STD_B25_ERROR_NO_ECM_IN_HEAD_32M,
        message: "No ECM in first 32MB",
    },
    ErrorMessage {
        code: ARIB_STD_B25_ERROR_EMPTY_B_CAS_CARD,
        message: "Empty BCAS card",
    },
    ErrorMessage {
        code: ARIB_STD_B25_ERROR_INVALID_B_CAS_STATUS,
        message: "Invalid BCAS status",
    },
    ErrorMessage {
        code: ARIB_STD_B25_ERROR_ECM_PROC_FAILURE,
        message: "ECM Proc failure",
    },
    ErrorMessage {
        code: ARIB_STD_B25_ERROR_DECRYPT_FAILURE,
        message: "Decryption failure",
    },
    ErrorMessage {
        code: ARIB_STD_B25_ERROR_PAT_PARSE_FAILURE,
        message: "PAT Parsing failure",
    },
    ErrorMessage {
        code: ARIB_STD_B25_ERROR_PMT_PARSE_FAILURE,
        message: "PMT Parsing failure",
    },
    ErrorMessage {
        code: ARIB_STD_B25_ERROR_ECM_PARSE_FAILURE,
        message: "ECM Parsing failure",
    },
    ErrorMessage {
        code: ARIB_STD_B25_ERROR_CAT_PARSE_FAILURE,
        message: "CAT Parsing failure",
    },
    ErrorMessage {
        code: ARIB_STD_B25_ERROR_EMM_PARSE_FAILURE,
        message: "EMM Parsing failure",
    },
    ErrorMessage {
        code: ARIB_STD_B25_ERROR_EMM_PROC_FAILURE,
        message: "EMM Proc failure",
    },
];

/// Lookup table mirroring `bcas_errors[]` in `aribcam.c`.
pub const BCAS_ERRORS: &[ErrorMessage] = &[
    ErrorMessage {
        code: B_CAS_CARD_ERROR_INVALID_PARAMETER,
        message: "Invalid parameter",
    },
    ErrorMessage {
        code: B_CAS_CARD_ERROR_NOT_INITIALIZED,
        message: "Card not initialized",
    },
    ErrorMessage {
        code: B_CAS_CARD_ERROR_NO_SMART_CARD_READER,
        message: "No smart card reader",
    },
    ErrorMessage {
        code: B_CAS_CARD_ERROR_ALL_READERS_CONNECTION_FAILED,
        message: "Reader connection failed",
    },
    ErrorMessage {
        code: B_CAS_CARD_ERROR_NO_ENOUGH_MEMORY,
        message: "Not enough memory",
    },
    ErrorMessage {
        code: B_CAS_CARD_ERROR_TRANSMIT_FAILED,
        message: "Transmission failed",
    },
];

/// Resolves an error code against an [`ErrorMessage`] table (`GetErrorMessage()` in `aribcam.c`).
pub fn get_error_message(error_code: i8, table: &[ErrorMessage]) -> &'static str {
    for entry in table {
        if entry.code == error_code {
            return entry.message;
        }
    }
    "unknown error"
}

/// Severity level for recorded module diagnostic messages (`msg_Err`, `msg_Warn`, `msg_Dbg`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Error,
    Warn,
    Debug,
}

/// Diagnostic log entry emitted during [`AribcamStreamFilter`] lifecycle and I/O.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Card identifier list (`B_CAS_ID`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct BCasId {
    pub data: Vec<i64>,
}

/// Initial status returned by B-CAS card initialization (`B_CAS_INIT_STATUS`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct BCasInitStatus {
    pub ca_system_id: u32,
}

/// Abstraction over a `B_CAS_CARD` smart card instance.
pub trait BCasCard {
    /// Initializes the smart card reader and card (`p_bcas->init`).
    fn init(&mut self) -> Result<(), i8>;

    /// Reads card IDs (`p_bcas->get_id`).
    fn get_id(&self) -> Result<BCasId, i8>;

    /// Reads initial card status (`p_bcas->get_init_status`).
    fn get_init_status(&self) -> Result<BCasInitStatus, i8>;

    /// Releases the B-CAS card resources (`p_bcas->release`).
    fn release(&mut self) {}
}

/// Abstraction over an `ARIB_STD_B25` decoder instance.
pub trait AribStdB25Decoder<C: BCasCard> {
    /// Sets MULTI2 round count (`set_multi2_round`).
    fn set_multi2_round(&mut self, round: i32) -> Result<(), i8>;

    /// Enables or disables stripping of null/EMM packets (`set_strip`).
    fn set_strip(&mut self, strip: i32) -> Result<(), i8>;

    /// Enables or disables EMM processing (`set_emm_proc`).
    fn set_emm_proc(&mut self, enable: i32) -> Result<(), i8>;

    /// Configures TS packet unit size, typically 188 bytes (`set_unit_size`).
    fn set_unit_size(&mut self, size: i32) -> Result<(), i8>;

    /// Attaches a B-CAS card to the decoder (`set_b_cas_card`).
    fn set_b_cas_card(&mut self, card: C) -> Result<(), i8>;

    /// Feeds scrambled TS bytes into the decoder (`put`).
    fn put(&mut self, data: &[u8]) -> Result<(), i8>;

    /// Retrieves decrypted TS bytes from the decoder (`get`).
    fn get(&mut self) -> Result<Vec<u8>, i8>;

    /// Releases decoder and attached card resources (`release`).
    fn release(&mut self) {}

    /// Optional shared access to the attached B-CAS card, if any.
    fn card(&self) -> Option<&C> {
        None
    }

    /// Optional mutable access to the attached B-CAS card, if any.
    fn card_mut(&mut self) -> Option<&mut C> {
        None
    }
}

/// Stream control queries forwarded to the upstream via [`AribcamStreamFilter::control`].
#[derive(Debug, Clone, PartialEq)]
pub enum AribcamStreamQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetSize,
    GetPtsDelay,
    GetContentType,
    SetPauseState(bool),
    Custom { query: i32, arg: VlcValue },
}

/// Responses returned by an upstream for [`AribcamStreamQuery`].
#[derive(Debug, Clone, PartialEq)]
pub enum AribcamStreamReply {
    Bool(bool),
    Size(Option<u64>),
    Tick(VlcTick),
    Text(Option<String>),
    Ack,
    Value(VlcValue),
}

/// Underlying stream abstraction consumed by [`AribcamStreamFilter`].
pub trait AribcamUpstream {
    /// Reads up to `buf.len()` bytes into `buf`, returning `0` on EOF (`vlc_stream_Read`).
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Seeks to absolute byte offset `pos` from the start of the stream (`vlc_stream_Seek`).
    fn seek(&mut self, pos: u64) -> VlcResult<()>;

    /// Returns the total byte size of the stream if known (`stream_Size`).
    fn size(&self) -> Option<u64>;

    /// Forwards a stream control query (`vlc_stream_vaControl`).
    fn control(&mut self, query: AribcamStreamQuery) -> VlcResult<AribcamStreamReply>;
}

/// Adapter wrapping any `std::io::Read + std::io::Seek` stream as an [`AribcamUpstream`].
#[derive(Debug, Clone)]
pub struct IoStreamAdapter<T> {
    inner: T,
    size: Option<u64>,
}

impl<T> IoStreamAdapter<T> {
    /// Creates a new adapter with an unknown stream size.
    pub fn new(inner: T) -> Self {
        Self { inner, size: None }
    }

    /// Creates a new adapter with a known stream byte size.
    pub fn with_size(inner: T, size: u64) -> Self {
        Self {
            inner,
            size: Some(size),
        }
    }

    /// Returns a shared reference to the wrapped stream.
    pub fn inner(&self) -> &T {
        &self.inner
    }

    /// Returns a mutable reference to the wrapped stream.
    pub fn inner_mut(&mut self) -> &mut T {
        &mut self.inner
    }

    /// Consumes the adapter and returns the wrapped stream.
    pub fn into_inner(self) -> T {
        self.inner
    }
}

impl<T: Read + Seek> AribcamUpstream for IoStreamAdapter<T> {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        self.inner
            .read(buf)
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        self.inner
            .seek(SeekFrom::Start(pos))
            .map(|_| ())
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn size(&self) -> Option<u64> {
        self.size
    }

    fn control(&mut self, query: AribcamStreamQuery) -> VlcResult<AribcamStreamReply> {
        match query {
            AribcamStreamQuery::CanSeek
            | AribcamStreamQuery::CanFastSeek
            | AribcamStreamQuery::CanPause
            | AribcamStreamQuery::CanControlPace => Ok(AribcamStreamReply::Bool(true)),
            AribcamStreamQuery::GetSize => Ok(AribcamStreamReply::Size(self.size)),
            AribcamStreamQuery::GetPtsDelay => Ok(AribcamStreamReply::Tick(VLC_TICK_INVALID)),
            AribcamStreamQuery::GetContentType => Ok(AribcamStreamReply::Text(None)),
            AribcamStreamQuery::SetPauseState(_) => Ok(AribcamStreamReply::Ack),
            AribcamStreamQuery::Custom { query, .. } => Err(VlcError::Unsupported(format!(
                "unsupported stream control query: {query}"
            ))),
        }
    }
}

/// Remainder block queue mirroring `p_sys->remain` (`RemainRead`, `RemainAdd`, `RemainFlush`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct RemainBuffer {
    chunks: VecDeque<Vec<u8>>,
    head_offset: usize,
    total_size: usize,
}

impl RemainBuffer {
    /// Creates an empty remainder buffer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Total unread bytes currently buffered (`remain.i_size`).
    pub fn len(&self) -> usize {
        self.total_size
    }

    /// Returns `true` when no remainder bytes are buffered.
    pub fn is_empty(&self) -> bool {
        self.total_size == 0
    }

    /// Reads up to `dst.len()` bytes from the front of the queue (`RemainRead()`).
    pub fn read(&mut self, dst: &mut [u8]) -> usize {
        let mut to_read = dst.len();
        let mut total = 0usize;

        while to_read > 0 {
            let Some(front) = self.chunks.front() else {
                break;
            };
            let avail = front.len().saturating_sub(self.head_offset);
            let copy_len = to_read.min(avail);

            if copy_len > 0 {
                let end = self.head_offset + copy_len;
                dst[total..total + copy_len].copy_from_slice(&front[self.head_offset..end]);
                total += copy_len;
                to_read -= copy_len;
                self.head_offset = end;
                self.total_size -= copy_len;
            }

            if self.head_offset >= front.len() {
                self.chunks.pop_front();
                self.head_offset = 0;
            }
        }

        total
    }

    /// Appends `data` to the tail of the remainder queue (`RemainAdd()`).
    pub fn add(&mut self, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        self.total_size += data.len();
        self.chunks.push_back(data.to_vec());
    }

    /// Releases all buffered remainder chunks (`RemainFlush()`).
    pub fn flush(&mut self) {
        self.chunks.clear();
        self.head_offset = 0;
        self.total_size = 0;
    }
}

/// Pure-Rust stream filter equivalent of `modules/stream_filter/aribcam.c`.
#[derive(Debug)]
pub struct AribcamStreamFilter<S, B, C>
where
    S: AribcamUpstream,
    B: AribStdB25Decoder<C>,
    C: BCasCard,
{
    upstream: Option<S>,
    b25: B,
    remain: RemainBuffer,
    logs: Vec<LogEntry>,
    closed: bool,
    _card_marker: PhantomData<C>,
}

impl<S, B, C> AribcamStreamFilter<S, B, C>
where
    S: AribcamUpstream,
    B: AribStdB25Decoder<C>,
    C: BCasCard,
{
    /// Probes and opens an ARIB STD-B25 CAM stream filter (`Open()` in `aribcam.c`).
    ///
    /// - Rejects streams whose known size is strictly between `1` and
    ///   [`ARIB_STD_B25_TS_PROBING_MIN_DATA`] (exclusive).
    /// - Creates the B25 decoder via `create_b25`, configures `multi2_round = 4`,
    ///   `strip = 0`, `emm_proc = 0`, and `unit_size = 188` (logging warnings if any
    ///   configuration call fails).
    /// - Creates and initializes the optional B-CAS card via `create_bcas`. If card
    ///   creation returns `Some` and initialization or attachment fails, cleans up
    ///   and returns `Err`. If card creation returns `None`, logs `"cannot create BCAS card"`
    ///   and continues, matching upstream `aribcam.c`.
    pub fn open<F1, F2>(upstream: S, create_b25: F1, create_bcas: F2) -> VlcResult<Self>
    where
        F1: FnOnce() -> Option<B>,
        F2: FnOnce() -> Option<C>,
    {
        let mut logs = Vec::new();

        if let Some(stream_size) = upstream.size() {
            if stream_size > 0 && stream_size < ARIB_STD_B25_TS_PROBING_MIN_DATA {
                return Err(VlcError::Generic(format!(
                    "stream too small for ARIB STD-B25 probing: {stream_size} < {ARIB_STD_B25_TS_PROBING_MIN_DATA}"
                )));
            }
        }

        let Some(mut b25) = create_b25() else {
            logs.push(LogEntry {
                level: LogLevel::Error,
                message: "cannot create B25 instance".to_string(),
            });
            return Err(VlcError::Generic("cannot create B25 instance".to_string()));
        };

        if b25
            .set_multi2_round(ARIB_STD_B25_MULTI2_ROUND_DEFAULT)
            .is_err()
        {
            logs.push(LogEntry {
                level: LogLevel::Warn,
                message: "cannot set B25 round number".to_string(),
            });
        }

        if b25.set_strip(0).is_err() {
            logs.push(LogEntry {
                level: LogLevel::Warn,
                message: "cannot set B25 strip option".to_string(),
            });
        }

        if b25.set_emm_proc(0).is_err() {
            logs.push(LogEntry {
                level: LogLevel::Warn,
                message: "cannot set B25 emm_proc".to_string(),
            });
        }

        // ARIB STD-B25 scrambled TS's packet size is always 188 bytes.
        if b25.set_unit_size(ARIB_STD_B25_TS_PACKET_SIZE).is_err() {
            logs.push(LogEntry {
                level: LogLevel::Warn,
                message: "cannot set B25 TS packet size".to_string(),
            });
        }

        if let Some(mut bcas) = create_bcas() {
            if let Err(code) = bcas.init() {
                let err_msg = get_error_message(code, BCAS_ERRORS);
                logs.push(LogEntry {
                    level: LogLevel::Warn,
                    message: format!("cannot initialize BCAS card (missing ?): {err_msg}"),
                });
                bcas.release();
                b25.release();
                return Err(VlcError::Generic(format!(
                    "cannot initialize BCAS card (missing ?): {err_msg}"
                )));
            }

            if let Ok(bcas_id) = bcas.get_id() {
                for id in bcas_id.data {
                    logs.push(LogEntry {
                        level: LogLevel::Debug,
                        message: format!("BCAS card id 0x{id:x} initialized"),
                    });
                }
            }

            if let Ok(status) = bcas.get_init_status() {
                logs.push(LogEntry {
                    level: LogLevel::Debug,
                    message: format!("BCAS card system id 0x{:x}", status.ca_system_id),
                });
            }

            if let Err(code) = b25.set_b_cas_card(bcas) {
                let err_msg = get_error_message(code, BCAS_ERRORS);
                logs.push(LogEntry {
                    level: LogLevel::Error,
                    message: format!("cannot attach BCAS card to decoder: {err_msg}"),
                });
                b25.release();
                return Err(VlcError::Generic(format!(
                    "cannot attach BCAS card to decoder: {err_msg}"
                )));
            }
        } else {
            logs.push(LogEntry {
                level: LogLevel::Error,
                message: "cannot create BCAS card".to_string(),
            });
        }

        Ok(Self {
            upstream: Some(upstream),
            b25,
            remain: RemainBuffer::new(),
            logs,
            closed: false,
            _card_marker: PhantomData,
        })
    }

    /// Reads decrypted bytes into `buf` (`Read()` in `aribcam.c`).
    ///
    /// Returns `Err(VlcError::InvalidArg)` when `buf` is empty, matching the
    /// upstream `if (!i_toread) return -1;` contract. Otherwise drains buffered
    /// remainder bytes first and feeds upstream TS data through `b25.put()` /
    /// `b25.get()` until `buf` is filled or EOF is reached.
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if buf.is_empty() {
            return Err(VlcError::InvalidArg(
                "read buffer length must be non-zero".to_string(),
            ));
        }

        let mut total_read = self.remain.read(buf);
        let mut to_read = buf.len() - total_read;

        while to_read > 0 {
            let src_read = {
                let upstream = self
                    .upstream
                    .as_mut()
                    .ok_or_else(|| VlcError::Generic("stream already closed".to_string()))?;
                let dst = &mut buf[total_read..total_read + to_read];
                match upstream.read(dst) {
                    Ok(0) => return Ok(total_read),
                    Ok(n) => n,
                    Err(e) => {
                        self.logs.push(LogEntry {
                            level: LogLevel::Error,
                            message: format!(
                                "Can't read {to_read} bytes from source stream: {e}"
                            ),
                        });
                        return Err(e);
                    }
                }
            };

            if let Err(code) = self.b25.put(&buf[total_read..total_read + src_read]) {
                let err_msg = get_error_message(code, B25_ERRORS);
                self.logs.push(LogEntry {
                    level: LogLevel::Error,
                    message: format!("decoder put failed: {err_msg}"),
                });
                return Err(VlcError::Generic(format!("decoder put failed: {err_msg}")));
            }

            let decoded = match self.b25.get() {
                Ok(data) => data,
                Err(code) => {
                    let err_msg = get_error_message(code, B25_ERRORS);
                    self.logs.push(LogEntry {
                        level: LogLevel::Error,
                        message: format!("decoder get failed: {err_msg}"),
                    });
                    return Err(VlcError::Generic(format!("decoder get failed: {err_msg}")));
                }
            };

            if decoded.len() > to_read {
                self.remain.add(&decoded[to_read..]);
            }

            let consume = decoded.len().min(to_read);
            buf[total_read..total_read + consume].copy_from_slice(&decoded[..consume]);

            total_read += consume;
            to_read -= consume;
        }

        Ok(total_read)
    }

    /// Seeks the upstream to byte offset `pos` and flushes buffered remainder
    /// bytes on success (`Seek()` in `aribcam.c`).
    pub fn seek(&mut self, pos: u64) -> VlcResult<()> {
        let upstream = self
            .upstream
            .as_mut()
            .ok_or_else(|| VlcError::Generic("stream already closed".to_string()))?;
        upstream.seek(pos)?;
        self.remain.flush();
        Ok(())
    }

    /// Forwards a stream control query to the upstream (`Control()` in `aribcam.c`).
    pub fn control(&mut self, query: AribcamStreamQuery) -> VlcResult<AribcamStreamReply> {
        let upstream = self
            .upstream
            .as_mut()
            .ok_or_else(|| VlcError::Generic("stream already closed".to_string()))?;
        upstream.control(query)
    }

    /// Explicitly closes the filter (`Close()` in `aribcam.c`), releasing decoder
    /// and card resources and returning the underlying stream.
    pub fn close(mut self) -> S {
        self.release_inner();
        self.upstream
            .take()
            .expect("upstream stream missing during close")
    }

    /// Returns the number of unread remainder bytes queued from prior `get()` calls.
    pub fn remaining_len(&self) -> usize {
        self.remain.len()
    }

    /// Returns all recorded diagnostic log entries.
    pub fn logs(&self) -> &[LogEntry] {
        &self.logs
    }

    /// Returns a shared reference to the B25 decoder.
    pub fn decoder(&self) -> &B {
        &self.b25
    }

    /// Returns a mutable reference to the B25 decoder.
    pub fn decoder_mut(&mut self) -> &mut B {
        &mut self.b25
    }

    /// Returns a shared reference to the underlying stream.
    pub fn upstream(&self) -> &S {
        self.upstream
            .as_ref()
            .expect("upstream stream missing after close")
    }

    /// Returns a mutable reference to the underlying stream.
    pub fn upstream_mut(&mut self) -> &mut S {
        self.upstream
            .as_mut()
            .expect("upstream stream missing after close")
    }

    fn release_inner(&mut self) {
        if !self.closed {
            self.remain.flush();
            self.b25.release();
            self.closed = true;
        }
    }
}

impl<S, B, C> Drop for AribcamStreamFilter<S, B, C>
where
    S: AribcamUpstream,
    B: AribStdB25Decoder<C>,
    C: BCasCard,
{
    fn drop(&mut self) {
        self.release_inner();
    }
}

impl<S, B, C> Read for AribcamStreamFilter<S, B, C>
where
    S: AribcamUpstream,
    B: AribStdB25Decoder<C>,
    C: BCasCard,
{
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        AribcamStreamFilter::read(self, buf).map_err(|e| io::Error::other(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[derive(Debug, Default)]
    struct MockBCasCard {
        init_err: Option<i8>,
        ids: Vec<i64>,
        ca_system_id: u32,
        initialized: bool,
        released: bool,
    }

    impl BCasCard for MockBCasCard {
        fn init(&mut self) -> Result<(), i8> {
            if let Some(code) = self.init_err {
                return Err(code);
            }
            self.initialized = true;
            Ok(())
        }

        fn get_id(&self) -> Result<BCasId, i8> {
            if !self.initialized {
                return Err(B_CAS_CARD_ERROR_NOT_INITIALIZED);
            }
            Ok(BCasId {
                data: self.ids.clone(),
            })
        }

        fn get_init_status(&self) -> Result<BCasInitStatus, i8> {
            if !self.initialized {
                return Err(B_CAS_CARD_ERROR_NOT_INITIALIZED);
            }
            Ok(BCasInitStatus {
                ca_system_id: self.ca_system_id,
            })
        }

        fn release(&mut self) {
            self.released = true;
        }
    }

    #[derive(Debug, Default)]
    struct MockB25Decoder {
        multi2_round: i32,
        strip: i32,
        emm_proc: i32,
        unit_size: i32,
        card: Option<MockBCasCard>,
        attach_err: Option<i8>,
        put_err: Option<i8>,
        get_err: Option<i8>,
        emit_threshold: usize,
        pending: Vec<u8>,
        xor_key: u8,
        released: bool,
    }

    impl AribStdB25Decoder<MockBCasCard> for MockB25Decoder {
        fn set_multi2_round(&mut self, round: i32) -> Result<(), i8> {
            self.multi2_round = round;
            Ok(())
        }

        fn set_strip(&mut self, strip: i32) -> Result<(), i8> {
            self.strip = strip;
            Ok(())
        }

        fn set_emm_proc(&mut self, enable: i32) -> Result<(), i8> {
            self.emm_proc = enable;
            Ok(())
        }

        fn set_unit_size(&mut self, size: i32) -> Result<(), i8> {
            self.unit_size = size;
            Ok(())
        }

        fn set_b_cas_card(&mut self, card: MockBCasCard) -> Result<(), i8> {
            if let Some(code) = self.attach_err {
                return Err(code);
            }
            self.card = Some(card);
            Ok(())
        }

        fn put(&mut self, data: &[u8]) -> Result<(), i8> {
            if let Some(code) = self.put_err {
                return Err(code);
            }
            self.pending
                .extend(data.iter().map(|b| b ^ self.xor_key));
            Ok(())
        }

        fn get(&mut self) -> Result<Vec<u8>, i8> {
            if let Some(code) = self.get_err {
                return Err(code);
            }
            if self.emit_threshold > 0 && self.pending.len() < self.emit_threshold {
                return Ok(Vec::new());
            }
            Ok(std::mem::take(&mut self.pending))
        }

        fn release(&mut self) {
            if let Some(card) = &mut self.card {
                card.release();
            }
            self.released = true;
        }

        fn card(&self) -> Option<&MockBCasCard> {
            self.card.as_ref()
        }

        fn card_mut(&mut self) -> Option<&mut MockBCasCard> {
            self.card.as_mut()
        }
    }

    #[test]
    fn test_error_message_tables() {
        assert_eq!(
            get_error_message(ARIB_STD_B25_ERROR_INVALID_PARAM, B25_ERRORS),
            "Invalid parameter"
        );
        assert_eq!(
            get_error_message(ARIB_STD_B25_ERROR_DECRYPT_FAILURE, B25_ERRORS),
            "Decryption failure"
        );
        assert_eq!(
            get_error_message(ARIB_STD_B25_ERROR_EMM_PROC_FAILURE, B25_ERRORS),
            "EMM Proc failure"
        );
        assert_eq!(
            get_error_message(B_CAS_CARD_ERROR_NO_SMART_CARD_READER, BCAS_ERRORS),
            "No smart card reader"
        );
        assert_eq!(
            get_error_message(B_CAS_CARD_ERROR_TRANSMIT_FAILED, BCAS_ERRORS),
            "Transmission failed"
        );
        assert_eq!(get_error_message(-127, B25_ERRORS), "unknown error");
        assert_eq!(get_error_message(0, BCAS_ERRORS), "unknown error");

        assert_eq!(
            AribStdB25ErrorCode::from_code(ARIB_STD_B25_ERROR_NO_PAT_IN_HEAD_16M)
                .map(AribStdB25ErrorCode::message),
            Some("No PAT in first 16MB")
        );
        assert_eq!(
            BCasCardErrorCode::from_code(B_CAS_CARD_ERROR_ALL_READERS_CONNECTION_FAILED)
                .map(BCasCardErrorCode::message),
            Some("Reader connection failed")
        );
    }

    #[test]
    fn test_remain_buffer_read_add_flush() {
        let mut remain = RemainBuffer::new();
        assert!(remain.is_empty());

        remain.add(&[]);
        assert!(remain.is_empty());

        remain.add(b"abcdef");
        remain.add(b"ghij");
        assert_eq!(remain.len(), 10);

        let mut out = [0u8; 4];
        assert_eq!(remain.read(&mut out), 4);
        assert_eq!(&out, b"abcd");
        assert_eq!(remain.len(), 6);

        let mut out2 = [0u8; 4];
        assert_eq!(remain.read(&mut out2), 4);
        assert_eq!(&out2, b"efgh");
        assert_eq!(remain.len(), 2);

        remain.flush();
        assert!(remain.is_empty());
        assert_eq!(remain.read(&mut out), 0);
    }

    #[test]
    fn test_open_probing_config_and_card_handling() {
        // Stream known to be smaller than ARIB_STD_B25_TS_PROBING_MIN_DATA fails.
        let too_small = IoStreamAdapter::with_size(Cursor::new(vec![0x47u8; 100]), 100);
        let res = AribcamStreamFilter::open(
            too_small,
            || Some(MockB25Decoder::default()),
            || Some(MockBCasCard::default()),
        );
        assert!(res.is_err());

        // Missing B-CAS card logs error but still opens successfully (upstream behavior).
        let valid = IoStreamAdapter::with_size(
            Cursor::new(vec![0x47u8; 512]),
            ARIB_STD_B25_TS_PROBING_MIN_DATA,
        );
        let filter = AribcamStreamFilter::open(
            valid,
            || Some(MockB25Decoder::default()),
            || None::<MockBCasCard>,
        )
        .expect("open without card should succeed like upstream");
        assert_eq!(
            filter.decoder().multi2_round,
            ARIB_STD_B25_MULTI2_ROUND_DEFAULT
        );
        assert_eq!(filter.decoder().strip, 0);
        assert_eq!(filter.decoder().emm_proc, 0);
        assert_eq!(filter.decoder().unit_size, ARIB_STD_B25_TS_PACKET_SIZE);
        assert!(filter.logs().iter().any(|entry| {
            entry.level == LogLevel::Error && entry.message == "cannot create BCAS card"
        }));

        // Card init failure aborts open cleanly.
        let valid2 = IoStreamAdapter::new(Cursor::new(vec![0x47u8; 512]));
        let err = AribcamStreamFilter::open(
            valid2,
            || Some(MockB25Decoder::default()),
            || {
                Some(MockBCasCard {
                    init_err: Some(B_CAS_CARD_ERROR_NO_SMART_CARD_READER),
                    ..Default::default()
                })
            },
        )
        .expect_err("card init failure should fail open");
        assert!(
            err.to_string().contains("No smart card reader"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn test_read_remainder_seek_and_control() {
        let mut plain = b"0123456789ABCDEFGHIJ".to_vec();
        plain.resize(ARIB_STD_B25_TS_PROBING_MIN_DATA as usize, b'X');
        let encrypted: Vec<u8> = plain.iter().map(|b| b ^ 0x5A).collect();
        let upstream = IoStreamAdapter::with_size(Cursor::new(encrypted), plain.len() as u64);

        let mut filter = AribcamStreamFilter::open(
            upstream,
            || {
                Some(MockB25Decoder {
                    emit_threshold: 8,
                    xor_key: 0x5A,
                    ..Default::default()
                })
            },
            || {
                Some(MockBCasCard {
                    ids: vec![0x1234_5678],
                    ca_system_id: 0x0005,
                    ..Default::default()
                })
            },
        )
        .expect("open should succeed");

        assert!(filter.logs().iter().any(|e| {
            e.level == LogLevel::Debug && e.message.contains("0x12345678")
        }));
        assert!(filter.logs().iter().any(|e| {
            e.level == LogLevel::Debug && e.message.contains("0x5")
        }));

        // Empty read returns InvalidArg (matching `if (!i_toread) return -1;`).
        assert!(matches!(filter.read(&mut []), Err(VlcError::InvalidArg(_))));

        // First read of 5 bytes pulls two 5-byte chunks (10 bytes total) to reach
        // `emit_threshold = 8`, leaving 5 bytes (`"56789"`) in `remain`.
        let mut buf5 = [0u8; 5];
        assert_eq!(filter.read(&mut buf5).expect("read 5"), 5);
        assert_eq!(&buf5, b"01234");
        assert_eq!(filter.remaining_len(), 5);

        // Next read of 3 bytes drains from `remain` without hitting upstream,
        // leaving 2 bytes (`"89"`) in `remain`.
        let mut buf3 = [0u8; 3];
        assert_eq!(filter.read(&mut buf3).expect("read 3 from remain"), 3);
        assert_eq!(&buf3, b"567");
        assert_eq!(filter.remaining_len(), 2);

        // Seek back to 0 and verify remainder is flushed on seek.
        filter.seek(0).expect("seek to start");
        assert_eq!(filter.remaining_len(), 0);

        let mut buf8 = [0u8; 8];
        assert_eq!(filter.read(&mut buf8).expect("read 8 after seek"), 8);
        assert_eq!(&buf8, b"01234567");
        assert_eq!(filter.remaining_len(), 0);

        assert_eq!(
            filter.control(AribcamStreamQuery::GetSize),
            Ok(AribcamStreamReply::Size(Some(plain.len() as u64)))
        );
    }

    #[test]
    fn test_read_decoder_error_reporting() {
        let upstream = IoStreamAdapter::new(Cursor::new(vec![0x47u8; 64]));
        let mut filter = AribcamStreamFilter::open(
            upstream,
            || {
                Some(MockB25Decoder {
                    put_err: Some(ARIB_STD_B25_ERROR_DECRYPT_FAILURE),
                    ..Default::default()
                })
            },
            || None::<MockBCasCard>,
        )
        .expect("open should succeed");

        let mut buf = [0u8; 16];
        let err = filter
            .read(&mut buf)
            .expect_err("put error should propagate");
        assert!(err.to_string().contains("Decryption failure"));
        assert!(filter.logs().iter().any(|entry| {
            entry.level == LogLevel::Error
                && entry.message == "decoder put failed: Decryption failure"
        }));
    }
}
