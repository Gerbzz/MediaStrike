//! Pure-Rust port of `videolan/vlc` `modules/access/sdp.c` ("Fake input for sdp:// scheme").
//!
//! Upstream provenance:
//! - File: `modules/access/sdp.c`
//! - Copyright (C) 2010 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::{VlcError, VlcResult, VlcTick, vlc_tick_from_ms};

/// Short module name registered via `set_shortname`.
pub const MODULE_SHORTNAME: &str = "SDP";
/// Human-readable module description registered via `set_description`.
pub const MODULE_DESCRIPTION: &str = "Session Description Protocol";
/// VLC module capability string registered via `set_capability`.
pub const MODULE_CAPABILITY: &str = "access";
/// VLC module priority score registered via `set_capability`.
pub const MODULE_SCORE: i32 = 0;
/// URL scheme shortcut registered via `add_shortcut`.
pub const MODULE_SHORTCUT: &str = "sdp";
/// VLC input access subcategory (`SUBCAT_INPUT_ACCESS`).
pub const SUBCAT_INPUT_ACCESS: u32 = 401;

/// Default PTS caching delay in VLC ticks (`DEFAULT_PTS_DELAY` = 300 ms).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Metadata mirroring the `vlc_module_begin() ... vlc_module_end()` descriptor.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SdpModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: u32,
    pub capability: &'static str,
    pub score: i32,
    pub shortcut: &'static str,
}

/// Static descriptor for the `sdp` access module.
pub const SDP_MODULE: SdpModuleDescriptor = SdpModuleDescriptor {
    shortname: MODULE_SHORTNAME,
    description: MODULE_DESCRIPTION,
    subcategory: SUBCAT_INPUT_ACCESS,
    capability: MODULE_CAPABILITY,
    score: MODULE_SCORE,
    shortcut: MODULE_SHORTCUT,
};

/// Stream control queries handled by `Control()` in `modules/access/sdp.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamQuery {
    /// `STREAM_CAN_SEEK`
    CanSeek,
    /// `STREAM_CAN_FASTSEEK`
    CanFastSeek,
    /// `STREAM_CAN_PAUSE`
    CanPause,
    /// `STREAM_CAN_CONTROL_PACE`
    CanControlPace,
    /// `STREAM_GET_SIZE`
    GetSize,
    /// `STREAM_GET_PTS_DELAY`
    GetPtsDelay,
    /// `STREAM_SET_PAUSE_STATE`
    SetPauseState(bool),
    /// Any unhandled VLC stream query code (`default` branch returning `VLC_EGENERIC`).
    Unsupported(i32),
}

/// Typed output returned by [`SdpAccess::control`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum StreamControlValue {
    /// Boolean capability response (`bool *`).
    Bool(bool),
    /// Byte length response (`uint64_t *`).
    Size(u64),
    /// Delay response (`vlc_tick_t *`).
    Tick(VlcTick),
    /// Acknowledgement for queries with no out-parameter (e.g. `STREAM_SET_PAUSE_STATE`).
    Ack,
}

/// Fake access stream reading directly from the `sdp://` location string (`psz_location`).
///
/// Mirrors `stream_t` + `p_sys` (`const char **`) from `modules/access/sdp.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SdpAccess {
    /// Original location payload (`access->psz_location`).
    psz_location: String,
    /// Effective C-string length (up to the first NUL byte if any, matching `strlen`/`strnlen`).
    c_len: usize,
    /// Current byte offset into `psz_location` (`*inp - access->psz_location`).
    cursor: usize,
    /// Pause state updated via `STREAM_SET_PAUSE_STATE`.
    paused: bool,
}

impl SdpAccess {
    /// Opens an `sdp://` fake input stream over `psz_location`.
    ///
    /// Mirrors `Open(vlc_object_t *obj)` in `modules/access/sdp.c`.
    pub fn open(psz_location: impl Into<String>) -> VlcResult<Self> {
        let psz_location = psz_location.into();
        let bytes = psz_location.as_bytes();
        let c_len = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
        Ok(Self {
            psz_location,
            c_len,
            cursor: 0,
            paused: false,
        })
    }

    /// Returns the full underlying location string (`psz_location`).
    pub fn location(&self) -> &str {
        &self.psz_location
    }

    /// Returns the current read offset in bytes.
    pub fn position(&self) -> usize {
        self.cursor
    }

    /// Returns the number of unread bytes remaining.
    pub fn remaining(&self) -> usize {
        self.c_len.saturating_sub(self.cursor)
    }

    /// Returns the total effective C-string size in bytes (`strlen(psz_location)`).
    pub fn size(&self) -> u64 {
        self.c_len as u64
    }

    /// Returns whether the stream is currently paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Reads up to `buf.len()` bytes into `buf` and advances the stream cursor.
    ///
    /// Mirrors `Read(stream_t *access, void *buf, size_t len)` in `modules/access/sdp.c`.
    pub fn read(&mut self, buf: &mut [u8]) -> usize {
        let avail = self.remaining();
        let n = buf.len().min(avail);
        if n > 0 {
            let src = &self.psz_location.as_bytes()[self.cursor..self.cursor + n];
            buf[..n].copy_from_slice(src);
            self.cursor += n;
        }
        n
    }

    /// Seeks to `position`, clamped to the effective length of `psz_location` (and `usize::MAX`).
    ///
    /// Mirrors `Seek(stream_t *access, uint64_t position)` in `modules/access/sdp.c`.
    pub fn seek(&mut self, position: u64) -> VlcResult<()> {
        let clamped_usize = usize::try_from(position).unwrap_or(usize::MAX);
        self.cursor = clamped_usize.min(self.c_len);
        Ok(())
    }

    /// Handles stream control queries (`STREAM_CAN_*`, `STREAM_GET_*`, `STREAM_SET_PAUSE_STATE`).
    ///
    /// Mirrors `Control(stream_t *access, int query, va_list args)` in `modules/access/sdp.c`.
    pub fn control(&mut self, query: StreamQuery) -> VlcResult<StreamControlValue> {
        match query {
            StreamQuery::CanSeek
            | StreamQuery::CanFastSeek
            | StreamQuery::CanPause
            | StreamQuery::CanControlPace => Ok(StreamControlValue::Bool(true)),
            StreamQuery::GetSize => Ok(StreamControlValue::Size(self.c_len as u64)),
            StreamQuery::GetPtsDelay => Ok(StreamControlValue::Tick(DEFAULT_PTS_DELAY)),
            StreamQuery::SetPauseState(paused) => {
                self.paused = paused;
                Ok(StreamControlValue::Ack)
            }
            StreamQuery::Unsupported(code) => Err(VlcError::Generic(format!(
                "unsupported SDP stream control query: {code}"
            ))),
        }
    }
}

/// Functional wrapper mirroring `Open(vlc_object_t *)`.
pub fn open(psz_location: impl Into<String>) -> VlcResult<SdpAccess> {
    SdpAccess::open(psz_location)
}

/// Functional wrapper mirroring `Read(stream_t *, void *, size_t)`.
pub fn read(access: &mut SdpAccess, buf: &mut [u8]) -> usize {
    access.read(buf)
}

/// Functional wrapper mirroring `Seek(stream_t *, uint64_t)`.
pub fn seek(access: &mut SdpAccess, position: u64) -> VlcResult<()> {
    access.seek(position)
}

/// Functional wrapper mirroring `Control(stream_t *, int, va_list)`.
pub fn control(access: &mut SdpAccess, query: StreamQuery) -> VlcResult<StreamControlValue> {
    access.control(query)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_SDP: &str = "v=0\r\no=- 0 0 IN IP4 127.0.0.1\r\ns=Test\r\nt=0 0\r\n";

    #[test]
    fn module_descriptor_and_constants_match_upstream() {
        assert_eq!(SDP_MODULE.shortname, "SDP");
        assert_eq!(SDP_MODULE.description, "Session Description Protocol");
        assert_eq!(SDP_MODULE.capability, "access");
        assert_eq!(SDP_MODULE.score, 0);
        assert_eq!(SDP_MODULE.shortcut, "sdp");
        assert_eq!(DEFAULT_PTS_DELAY, 300_000);
    }

    #[test]
    fn read_and_eof_behavior() {
        let mut access = open(SAMPLE_SDP).expect("open should succeed");
        let mut chunk = [0u8; 10];

        let n1 = read(&mut access, &mut chunk);
        assert_eq!(n1, 10);
        assert_eq!(&chunk, &SAMPLE_SDP.as_bytes()[..10]);
        assert_eq!(access.position(), 10);

        let mut rest = vec![0u8; 128];
        let n2 = read(&mut access, &mut rest);
        assert_eq!(n2, SAMPLE_SDP.len() - 10);
        assert_eq!(&rest[..n2], &SAMPLE_SDP.as_bytes()[10..]);
        assert_eq!(access.remaining(), 0);

        let n3 = read(&mut access, &mut rest);
        assert_eq!(n3, 0);
    }

    #[test]
    fn seek_clamps_to_location_length_and_handles_nul() {
        let mut access = open("v=0\r\n\0ignored").expect("open should succeed");
        assert_eq!(access.size(), 5);

        seek(&mut access, u64::MAX).expect("seek past end clamps cleanly");
        assert_eq!(access.position(), 5);
        assert_eq!(access.remaining(), 0);

        seek(&mut access, 2).expect("seek to offset 2");
        assert_eq!(access.position(), 2);
        let mut buf = [0u8; 8];
        let n = read(&mut access, &mut buf);
        assert_eq!(n, 3);
        assert_eq!(&buf[..n], b"0\r\n");
    }

    #[test]
    fn control_queries_match_upstream_contract() {
        let mut access = open(SAMPLE_SDP).expect("open should succeed");

        assert_eq!(
            control(&mut access, StreamQuery::CanSeek),
            Ok(StreamControlValue::Bool(true))
        );
        assert_eq!(
            control(&mut access, StreamQuery::CanFastSeek),
            Ok(StreamControlValue::Bool(true))
        );
        assert_eq!(
            control(&mut access, StreamQuery::CanPause),
            Ok(StreamControlValue::Bool(true))
        );
        assert_eq!(
            control(&mut access, StreamQuery::CanControlPace),
            Ok(StreamControlValue::Bool(true))
        );
        assert_eq!(
            control(&mut access, StreamQuery::GetSize),
            Ok(StreamControlValue::Size(SAMPLE_SDP.len() as u64))
        );
        assert_eq!(
            control(&mut access, StreamQuery::GetPtsDelay),
            Ok(StreamControlValue::Tick(DEFAULT_PTS_DELAY))
        );
        assert_eq!(
            control(&mut access, StreamQuery::SetPauseState(true)),
            Ok(StreamControlValue::Ack)
        );
        assert!(access.is_paused());
        assert!(matches!(
            control(&mut access, StreamQuery::Unsupported(999)),
            Err(VlcError::Generic(_))
        ));
    }
}
