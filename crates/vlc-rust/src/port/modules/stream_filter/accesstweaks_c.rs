//! Pure-Rust port of `videolan/vlc` `modules/stream_filter/accesstweaks.c`.
//!
//! Access controls tweaking stream filter (`accesstweaks`, shortcut `"tweaks"`).
//! Allows selectively masking `STREAM_CAN_SEEK`, `STREAM_CAN_FASTSEEK`, and
//! `STREAM_GET_SIZE` capabilities exposed by an upstream byte stream.
//!
//! Upstream provenance:
//! - Source: `modules/stream_filter/accesstweaks.c`
//! - Copyright (C) 2015 VideoLAN Authors
//! - License: LGPL-2.1-or-later

use std::collections::HashMap;

use crate::prelude::*;

/// Module descriptor constants matching `vlc_module_begin ()` in `accesstweaks.c`.
pub const MODULE_SHORTNAME: &str = "accesstweaks";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_STREAM_FILTER";
pub const MODULE_CAPABILITY: &str = "stream_filter";
pub const MODULE_PRIORITY: u32 = 301;
pub const MODULE_DESCRIPTION: &str = "Access controls tweaking";
pub const MODULE_SHORTCUT: &str = "tweaks";

/// Configuration variable names and defaults (`add_bool(..., true, ...)`).
pub const OPT_SEEK: &str = "seek";
pub const OPT_FASTSEEK: &str = "fastseek";
pub const OPT_STREAM_SIZE: &str = "stream-size";
pub const DEFAULT_SEEK: bool = true;
pub const DEFAULT_FASTSEEK: bool = true;
pub const DEFAULT_STREAM_SIZE: bool = true;

/// Stream control query identifiers matching `enum stream_query_e` (`include/vlc_stream.h`).
pub const STREAM_CAN_SEEK: i32 = 0;
pub const STREAM_CAN_FASTSEEK: i32 = 1;
pub const STREAM_CAN_PAUSE: i32 = 2;
pub const STREAM_CAN_CONTROL_PACE: i32 = 3;
pub const STREAM_CAN_DOWNLOAD: i32 = 4;
pub const STREAM_GET_SIZE: i32 = 6;
pub const STREAM_GET_MTIME: i32 = 7;

/// Inherited configuration variables for the `accesstweaks` filter.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AccessTweaksConfig {
    /// Expose seeking capability (`"seek"`, default `true`).
    pub seek: bool,
    /// Expose fast-seeking capability (`"fastseek"`, default `true`).
    pub fastseek: bool,
    /// Expose stream size if known (`"stream-size"`, default `true`).
    pub stream_size: bool,
}

impl Default for AccessTweaksConfig {
    fn default() -> Self {
        Self {
            seek: DEFAULT_SEEK,
            fastseek: DEFAULT_FASTSEEK,
            stream_size: DEFAULT_STREAM_SIZE,
        }
    }
}

impl AccessTweaksConfig {
    /// Mirrors `var_InheritBool` lookups for `"seek"`, `"fastseek"`, and `"stream-size"`.
    pub fn from_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let inherit_bool = |key: &str, default: bool| -> bool {
            match vars.get(key) {
                Some(VlcValue::Bool(v)) => *v,
                _ => default,
            }
        };
        Self {
            seek: inherit_bool(OPT_SEEK, DEFAULT_SEEK),
            fastseek: inherit_bool(OPT_FASTSEEK, DEFAULT_FASTSEEK),
            stream_size: inherit_bool(OPT_STREAM_SIZE, DEFAULT_STREAM_SIZE),
        }
    }
}

/// Internal state mirroring `stream_sys_t` in `accesstweaks.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct StreamSys {
    pub b_seek: bool,
    pub b_fastseek: bool,
    pub b_size: bool,
}

/// Minimal stream interface required by `accesstweaks` (`p_stream->s` in C).
pub trait UpstreamStream {
    /// Reads up to `buffer.len()` bytes (`vlc_stream_Read`).
    fn read(&mut self, buffer: &mut [u8]) -> VlcResult<usize>;

    /// Seeks to `offset` bytes from start (`vlc_stream_Seek`).
    fn seek(&mut self, offset: u64) -> VlcResult<()>;

    /// Queries `STREAM_CAN_SEEK`.
    fn can_seek(&mut self) -> VlcResult<bool>;

    /// Queries `STREAM_CAN_FASTSEEK`.
    fn can_fastseek(&mut self) -> VlcResult<bool>;

    /// Queries `STREAM_GET_SIZE` (`vlc_stream_GetSize`).
    fn get_size(&mut self) -> VlcResult<u64>;

    /// Forwards generic `vlc_stream_vaControl` requests to the upstream stream.
    fn control(&mut self, query: i32, arg: Option<&mut VlcValue>) -> VlcResult<VlcValue> {
        match query {
            STREAM_CAN_SEEK => {
                let v = self.can_seek()?;
                if let Some(out) = arg {
                    *out = VlcValue::Bool(v);
                }
                Ok(VlcValue::Bool(v))
            }
            STREAM_CAN_FASTSEEK => {
                let v = self.can_fastseek()?;
                if let Some(out) = arg {
                    *out = VlcValue::Bool(v);
                }
                Ok(VlcValue::Bool(v))
            }
            STREAM_GET_SIZE => {
                let sz = self.get_size()?;
                let val = i64::try_from(sz).map_err(|_| {
                    VlcError::Generic("stream size exceeds i64 range for VlcValue::Int".into())
                })?;
                if let Some(out) = arg {
                    *out = VlcValue::Int(val);
                }
                Ok(VlcValue::Int(val))
            }
            _ => Err(VlcError::Unsupported(format!(
                "unsupported upstream stream control query: {query}"
            ))),
        }
    }
}

/// Access controls tweaking stream filter (`Open`, `Read`, `Seek`, `Control`).
#[derive(Debug)]
pub struct AccessTweaksFilter<S> {
    upstream: S,
    sys: StreamSys,
}

impl<S: UpstreamStream> AccessTweaksFilter<S> {
    /// Opens the stream filter (`Open(vlc_object_t *)`).
    ///
    /// Returns `Err(VlcError::Generic(_))` (`VLC_EGENERIC`) when none of the
    /// configured tweaks alter the upstream stream's reported capabilities,
    /// allowing the filter chain to skip this filter.
    pub fn open(mut upstream: S, config: AccessTweaksConfig) -> VlcResult<Self> {
        let b_seek = config.seek;
        let b_size = config.stream_size;
        let mut used = false;

        let b_fastseek = if !b_seek {
            if let Ok(b) = upstream.can_seek() {
                used = b;
            }
            false
        } else {
            let fastseek = config.fastseek;
            if !fastseek {
                if let Ok(b) = upstream.can_fastseek() {
                    used = b;
                }
            }
            fastseek
        };

        if !b_size && upstream.get_size().is_ok() {
            used = true;
        }

        if !used {
            return Err(VlcError::Generic(
                "accesstweaks: nothing to do, skipping filter".into(),
            ));
        }

        Ok(Self {
            upstream,
            sys: StreamSys {
                b_seek,
                b_fastseek,
                b_size,
            },
        })
    }

    /// Opens the filter using inherited VLC variable values.
    pub fn open_with_vars(upstream: S, vars: &HashMap<String, VlcValue>) -> VlcResult<Self> {
        Self::open(upstream, AccessTweaksConfig::from_vars(vars))
    }

    /// Returns the active filter configuration (`p_sys`).
    pub const fn sys(&self) -> &StreamSys {
        &self.sys
    }

    /// Returns whether `pf_seek` is active (`p_sys->b_seek ? Seek : NULL`).
    pub const fn supports_seek(&self) -> bool {
        self.sys.b_seek
    }

    /// Returns a shared reference to the wrapped upstream stream.
    pub const fn inner(&self) -> &S {
        &self.upstream
    }

    /// Returns a mutable reference to the wrapped upstream stream.
    pub fn inner_mut(&mut self) -> &mut S {
        &mut self.upstream
    }

    /// Consumes the filter and returns the wrapped upstream stream.
    pub fn into_inner(self) -> S {
        self.upstream
    }

    /// Reads bytes from the upstream stream (`Read`).
    pub fn read(&mut self, buffer: &mut [u8]) -> VlcResult<usize> {
        self.upstream.read(buffer)
    }

    /// Seeks the upstream stream when seeking is exposed (`Seek`).
    pub fn seek(&mut self, offset: u64) -> VlcResult<()> {
        if !self.sys.b_seek {
            return Err(VlcError::Unsupported(
                "accesstweaks: seek callback is disabled (pf_seek == NULL)".into(),
            ));
        }
        self.upstream.seek(offset)
    }

    /// Handles `STREAM_CAN_FASTSEEK` (`Control`).
    pub fn can_fastseek(&mut self) -> VlcResult<bool> {
        if !self.sys.b_fastseek || !self.sys.b_seek {
            return Ok(false);
        }
        self.upstream.can_fastseek()
    }

    /// Handles `STREAM_CAN_SEEK` (`Control`).
    pub fn can_seek(&mut self) -> VlcResult<bool> {
        if !self.sys.b_seek {
            return Ok(false);
        }
        self.upstream.can_seek()
    }

    /// Handles `STREAM_GET_SIZE` (`Control`).
    pub fn get_size(&mut self) -> VlcResult<u64> {
        if !self.sys.b_size {
            return Err(VlcError::Generic(
                "accesstweaks: stream-size hidden by filter".into(),
            ));
        }
        self.upstream.get_size()
    }

    /// Dispatches a control query (`Control(stream_t *, int i_query, va_list args)`).
    pub fn control(&mut self, i_query: i32, mut arg: Option<&mut VlcValue>) -> VlcResult<VlcValue> {
        match i_query {
            STREAM_CAN_FASTSEEK => {
                if !self.sys.b_fastseek || !self.sys.b_seek {
                    if let Some(out) = arg.as_deref_mut() {
                        *out = VlcValue::Bool(false);
                    }
                    return Ok(VlcValue::Bool(false));
                }
            }
            STREAM_CAN_SEEK => {
                if !self.sys.b_seek {
                    if let Some(out) = arg.as_deref_mut() {
                        *out = VlcValue::Bool(false);
                    }
                    return Ok(VlcValue::Bool(false));
                }
            }
            STREAM_GET_SIZE => {
                if !self.sys.b_size {
                    return Err(VlcError::Generic(
                        "accesstweaks: STREAM_GET_SIZE blocked by filter".into(),
                    ));
                }
            }
            _ => {}
        }

        self.upstream.control(i_query, arg)
    }
}

impl<S: UpstreamStream> UpstreamStream for AccessTweaksFilter<S> {
    fn read(&mut self, buffer: &mut [u8]) -> VlcResult<usize> {
        AccessTweaksFilter::read(self, buffer)
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        AccessTweaksFilter::seek(self, offset)
    }

    fn can_seek(&mut self) -> VlcResult<bool> {
        AccessTweaksFilter::can_seek(self)
    }

    fn can_fastseek(&mut self) -> VlcResult<bool> {
        AccessTweaksFilter::can_fastseek(self)
    }

    fn get_size(&mut self) -> VlcResult<u64> {
        AccessTweaksFilter::get_size(self)
    }

    fn control(&mut self, query: i32, arg: Option<&mut VlcValue>) -> VlcResult<VlcValue> {
        AccessTweaksFilter::control(self, query, arg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone)]
    struct MockStream {
        data: Vec<u8>,
        pos: usize,
        seekable: bool,
        fastseekable: bool,
        known_size: Option<u64>,
        can_seek_calls: usize,
        can_fastseek_calls: usize,
        get_size_calls: usize,
        pause_supported: bool,
    }

    impl MockStream {
        fn new(data: Vec<u8>, seekable: bool, fastseekable: bool, known_size: Option<u64>) -> Self {
            Self {
                data,
                pos: 0,
                seekable,
                fastseekable,
                known_size,
                can_seek_calls: 0,
                can_fastseek_calls: 0,
                get_size_calls: 0,
                pause_supported: true,
            }
        }
    }

    impl UpstreamStream for MockStream {
        fn read(&mut self, buffer: &mut [u8]) -> VlcResult<usize> {
            let remaining = self.data.len().saturating_sub(self.pos);
            let n = remaining.min(buffer.len());
            buffer[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
            self.pos += n;
            Ok(n)
        }

        fn seek(&mut self, offset: u64) -> VlcResult<()> {
            if !self.seekable {
                return Err(VlcError::Unsupported("upstream not seekable".into()));
            }
            let idx = usize::try_from(offset)
                .map_err(|_| VlcError::InvalidArg("seek offset overflow".into()))?;
            if idx > self.data.len() {
                return Err(VlcError::InvalidArg("seek past end".into()));
            }
            self.pos = idx;
            Ok(())
        }

        fn can_seek(&mut self) -> VlcResult<bool> {
            self.can_seek_calls += 1;
            Ok(self.seekable)
        }

        fn can_fastseek(&mut self) -> VlcResult<bool> {
            self.can_fastseek_calls += 1;
            Ok(self.fastseekable)
        }

        fn get_size(&mut self) -> VlcResult<u64> {
            self.get_size_calls += 1;
            self.known_size
                .ok_or_else(|| VlcError::Generic("unknown stream size".into()))
        }

        fn control(&mut self, query: i32, arg: Option<&mut VlcValue>) -> VlcResult<VlcValue> {
            match query {
                STREAM_CAN_PAUSE => {
                    let v = self.pause_supported;
                    if let Some(out) = arg {
                        *out = VlcValue::Bool(v);
                    }
                    Ok(VlcValue::Bool(v))
                }
                _ => match query {
                    STREAM_CAN_SEEK => {
                        let v = self.can_seek()?;
                        if let Some(out) = arg {
                            *out = VlcValue::Bool(v);
                        }
                        Ok(VlcValue::Bool(v))
                    }
                    STREAM_CAN_FASTSEEK => {
                        let v = self.can_fastseek()?;
                        if let Some(out) = arg {
                            *out = VlcValue::Bool(v);
                        }
                        Ok(VlcValue::Bool(v))
                    }
                    STREAM_GET_SIZE => {
                        let sz = self.get_size()? as i64;
                        if let Some(out) = arg {
                            *out = VlcValue::Int(sz);
                        }
                        Ok(VlcValue::Int(sz))
                    }
                    _ => Err(VlcError::Unsupported(format!("unknown query {query}"))),
                },
            }
        }
    }

    #[test]
    fn open_skips_when_nothing_to_tweak() {
        let stream = MockStream::new(b"hello".to_vec(), true, true, Some(5));
        assert!(matches!(
            AccessTweaksFilter::open(stream, AccessTweaksConfig::default()),
            Err(VlcError::Generic(_))
        ));

        let non_seek_no_size = MockStream::new(b"hello".to_vec(), false, false, None);
        let cfg = AccessTweaksConfig {
            seek: false,
            fastseek: true,
            stream_size: false,
        };
        assert!(matches!(
            AccessTweaksFilter::open(non_seek_no_size, cfg),
            Err(VlcError::Generic(_))
        ));
    }

    #[test]
    fn disabling_seek_disables_fastseek_and_blocks_seek() {
        let stream = MockStream::new(b"abcdef".to_vec(), true, true, Some(6));
        let cfg = AccessTweaksConfig {
            seek: false,
            fastseek: true,
            stream_size: true,
        };
        let mut filter = AccessTweaksFilter::open(stream, cfg).expect("filter should open");

        assert_eq!(
            *filter.sys(),
            StreamSys {
                b_seek: false,
                b_fastseek: false,
                b_size: true,
            }
        );
        assert!(!filter.supports_seek());
        assert_eq!(filter.can_seek().unwrap(), false);
        assert_eq!(filter.can_fastseek().unwrap(), false);
        assert_eq!(filter.get_size().unwrap(), 6);
        assert!(matches!(filter.seek(2), Err(VlcError::Unsupported(_))));

        let mut buf = [0u8; 3];
        assert_eq!(filter.read(&mut buf).unwrap(), 3);
        assert_eq!(&buf, b"abc");
    }

    #[test]
    fn disabling_fastseek_only_preserves_seek_and_masks_fastseek() {
        let stream = MockStream::new(b"0123456789".to_vec(), true, true, Some(10));
        let cfg = AccessTweaksConfig {
            seek: true,
            fastseek: false,
            stream_size: true,
        };
        let mut filter = AccessTweaksFilter::open(stream, cfg).expect("filter should open");

        assert!(filter.supports_seek());
        assert_eq!(filter.can_seek().unwrap(), true);
        assert_eq!(filter.can_fastseek().unwrap(), false);

        let mut out = VlcValue::Void;
        assert_eq!(
            filter.control(STREAM_CAN_FASTSEEK, Some(&mut out)).unwrap(),
            VlcValue::Bool(false)
        );
        assert_eq!(out, VlcValue::Bool(false));

        filter.seek(4).unwrap();
        let mut buf = [0u8; 2];
        assert_eq!(filter.read(&mut buf).unwrap(), 2);
        assert_eq!(&buf, b"45");
    }

    #[test]
    fn disabling_stream_size_hides_size_and_forwards_other_controls() {
        let stream = MockStream::new(b"data".to_vec(), false, false, Some(4));
        let mut vars = HashMap::new();
        vars.insert(OPT_STREAM_SIZE.to_string(), VlcValue::Bool(false));

        let mut filter =
            AccessTweaksFilter::open_with_vars(stream, &vars).expect("filter should open");

        assert!(matches!(filter.get_size(), Err(VlcError::Generic(_))));
        assert!(matches!(
            filter.control(STREAM_GET_SIZE, None),
            Err(VlcError::Generic(_))
        ));

        let mut pause_val = VlcValue::Void;
        assert_eq!(
            filter
                .control(STREAM_CAN_PAUSE, Some(&mut pause_val))
                .unwrap(),
            VlcValue::Bool(true)
        );
        assert_eq!(pause_val, VlcValue::Bool(true));
    }
}
