//! Shared foundational pure-Rust types mirroring `videolan/vlc` core primitives.
//! Every file-by-file ported module under `crate::port::*` imports `crate::prelude::*`.

use std::collections::HashMap;
use std::fmt;

/// Microsecond-precision VLC tick (`vlc_tick_t`, `CLOCK_FREQ = 1_000_000`).
pub type VlcTick = i64;
pub const VLC_TICK_INVALID: VlcTick = 0;
pub const VLC_TICK_0: VlcTick = 1;
pub const CLOCK_FREQ: i64 = 1_000_000;

/// Four-character media codec/chroma code (`vlc_fourcc_t`).
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct VlcFourcc(pub u32);

impl VlcFourcc {
    pub const fn from_bytes(b: [u8; 4]) -> Self {
        Self(u32::from_le_bytes(b))
    }

    pub const fn to_bytes(self) -> [u8; 4] {
        self.0.to_le_bytes()
    }
}

impl fmt::Debug for VlcFourcc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let b = self.to_bytes();
        let s: String = b
            .iter()
            .map(|&c| if c.is_ascii_graphic() || c == b' ' { c as char } else { '.' })
            .collect();
        write!(f, "VlcFourcc({s:?} / 0x{:08x})", self.0)
    }
}

impl fmt::Display for VlcFourcc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for c in self.to_bytes() {
            write!(f, "{}", if c.is_ascii_graphic() || c == b' ' { c as char } else { '?' })?;
        }
        Ok(())
    }
}

/// Rational number (`vlc_rational_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VlcRational {
    pub num: u32,
    pub den: u32,
}

impl Default for VlcRational {
    fn default() -> Self {
        Self { num: 0, den: 1 }
    }
}

impl VlcRational {
    pub const fn new(num: u32, den: u32) -> Self {
        Self { num, den }
    }

    pub fn as_f64(self) -> f64 {
        if self.den == 0 { 0.0 } else { self.num as f64 / self.den as f64 }
    }
}

/// Standard VLC error codes (`VLC_SUCCESS`, `VLC_EGENERIC`, etc.).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum VlcError {
    Generic(String),
    NoMem,
    Timeout,
    NoObj,
    NoVar,
    BadVar,
    NotFound(String),
    Unsupported(String),
    InvalidArg(String),
    Io(String),
    Eof,
}

impl fmt::Display for VlcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Generic(m) => write!(f, "VLC error: {m}"),
            Self::NoMem => write!(f, "out of memory"),
            Self::Timeout => write!(f, "operation timed out"),
            Self::NoObj => write!(f, "object not found"),
            Self::NoVar => write!(f, "variable not found"),
            Self::BadVar => write!(f, "invalid variable type"),
            Self::NotFound(m) => write!(f, "not found: {m}"),
            Self::Unsupported(m) => write!(f, "unsupported: {m}"),
            Self::InvalidArg(m) => write!(f, "invalid argument: {m}"),
            Self::Io(m) => write!(f, "I/O error: {m}"),
            Self::Eof => write!(f, "end of stream"),
        }
    }
}

impl std::error::Error for VlcError {}

pub type VlcResult<T> = Result<T, VlcError>;

/// Elementary stream category (`es_format_category_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EsCategory {
    #[default]
    Unknown,
    Video,
    Audio,
    Spu,
    Data,
}

/// Dynamic typed variable value (`vlc_value_t`).
#[derive(Debug, Clone, PartialEq)]
pub enum VlcValue {
    Bool(bool),
    Int(i64),
    Float(f32),
    String(String),
    Coords { x: i32, y: i32 },
    Void,
}

/// Packet / frame buffer (`vlc_frame_t` / `block_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct VlcFrame {
    pub data: Vec<u8>,
    pub pts: VlcTick,
    pub dts: VlcTick,
    pub length: VlcTick,
    pub flags: u32,
    pub nb_samples: u32,
}

impl VlcFrame {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
            length: 0,
            flags: 0,
            nb_samples: 0,
        }
    }
}

/// Metadata map (`vlc_meta_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMeta {
    pub fields: HashMap<String, String>,
}

impl VlcMeta {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, key: impl Into<String>, val: impl Into<String>) {
        self.fields.insert(key.into(), val.into());
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.fields.get(key).map(|s| s.as_str())
    }
}

/// Helper conversions matching `vlc_tick_from_*`.
pub const fn vlc_tick_from_sec(sec: i64) -> VlcTick {
    sec.saturating_mul(CLOCK_FREQ)
}

pub const fn vlc_tick_from_ms(ms: i64) -> VlcTick {
    ms.saturating_mul(CLOCK_FREQ / 1_000)
}

pub const fn sec_from_vlc_tick(tick: VlcTick) -> i64 {
    tick / CLOCK_FREQ
}

pub const fn ms_from_vlc_tick(tick: VlcTick) -> i64 {
    tick / (CLOCK_FREQ / 1_000)
}
