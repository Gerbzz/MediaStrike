//! Pure-Rust port of `videolan/vlc` `modules/codec/webvtt/css_bridge.h`.
//!
//! CSS grammar/lexer bridge providing safe Rust equivalents for the Flex/Bison
//! reentrant scanner lifecycle (`csslex_init`, `css_scan_string`,
//! `css_scan_bytes`, `css_delete_buffer`, `csslex_destroy`) and semantic value
//! type aliases (`YYSTYPE` / `CSSSTYPE`).
//!
//! Upstream provenance:
//! - File: `modules/codec/webvtt/css_bridge.h`
//! - Copyright (C) 2017 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::HashMap;

use crate::prelude::{VlcError, VlcResult, VlcValue};

/// Semantic value type produced by the CSS grammar (`CSSSTYPE`).
pub type CssStype = VlcValue;

/// Bison `YYSTYPE` alias mapped to [`CssStype`] (`#define YYSTYPE CSSSTYPE`).
pub type Yystype = CssStype;

/// Opaque handle to a buffer managed by [`CssScanner`] (`YY_BUFFER_STATE`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct YyBufferState {
    pub id: u64,
}

/// Internal input buffer stored within a [`CssScanner`] (`struct yy_buffer_state`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CssBuffer {
    pub id: u64,
    pub data: Vec<u8>,
    pub cursor: usize,
    pub is_string: bool,
}

impl CssBuffer {
    /// Returns the unread slice of bytes remaining in this buffer.
    pub fn remaining(&self) -> &[u8] {
        &self.data[self.cursor..]
    }

    /// Returns `true` when all bytes in this buffer have been consumed.
    pub fn is_eof(&self) -> bool {
        self.cursor >= self.data.len()
    }
}

/// Reentrant CSS lexer scanner state (`yyscan_t`).
#[derive(Debug, Clone, Default)]
pub struct CssScanner {
    next_buffer_id: u64,
    current_buffer: Option<u64>,
    buffers: HashMap<u64, CssBuffer>,
    destroyed: bool,
}

/// Alias matching the upstream C `yyscan_t` typedef.
pub type YyscanT = CssScanner;

impl CssScanner {
    /// Creates a new initialized CSS scanner with no active input buffers.
    pub fn new() -> Self {
        Self::default()
    }

    /// Allocates and activates a buffer from a UTF-8 CSS string.
    pub fn scan_string(&mut self, yy_str: &str) -> VlcResult<YyBufferState> {
        self.alloc_buffer(yy_str.as_bytes().to_vec(), true)
    }

    /// Allocates and activates a buffer from the full byte slice.
    pub fn scan_bytes(&mut self, bytes: &[u8]) -> VlcResult<YyBufferState> {
        self.alloc_buffer(bytes.to_vec(), false)
    }

    /// Allocates and activates a buffer from `len` bytes of `bytes`, matching
    /// the C `css_scan_bytes(const char *bytes, int len, yyscan_t scanner)` contract.
    pub fn scan_bytes_n(&mut self, bytes: &[u8], len: i32) -> VlcResult<YyBufferState> {
        if len < 0 {
            return Err(VlcError::InvalidArg(format!(
                "negative CSS buffer length: {len}"
            )));
        }
        let byte_len = len as usize;
        if byte_len > bytes.len() {
            return Err(VlcError::InvalidArg(format!(
                "CSS buffer length {byte_len} exceeds input slice length {}",
                bytes.len()
            )));
        }
        self.alloc_buffer(bytes[..byte_len].to_vec(), false)
    }

    fn alloc_buffer(&mut self, data: Vec<u8>, is_string: bool) -> VlcResult<YyBufferState> {
        if self.destroyed {
            return Err(VlcError::InvalidArg(
                "cannot allocate buffer on destroyed CSS scanner".to_string(),
            ));
        }
        let next_id = self
            .next_buffer_id
            .checked_add(1)
            .ok_or(VlcError::NoMem)?;
        self.next_buffer_id = next_id;
        let buffer = CssBuffer {
            id: next_id,
            data,
            cursor: 0,
            is_string,
        };
        self.buffers.insert(next_id, buffer);
        self.current_buffer = Some(next_id);
        Ok(YyBufferState { id: next_id })
    }

    /// Deletes a previously allocated buffer from this scanner.
    pub fn delete_buffer(&mut self, b: YyBufferState) -> bool {
        let removed = self.buffers.remove(&b.id).is_some();
        if self.current_buffer == Some(b.id) {
            self.current_buffer = None;
        }
        removed
    }

    /// Switches the active buffer to `b` if it belongs to this scanner.
    pub fn switch_to_buffer(&mut self, b: YyBufferState) -> VlcResult<()> {
        if self.destroyed {
            return Err(VlcError::InvalidArg(
                "CSS scanner has been destroyed".to_string(),
            ));
        }
        if !self.buffers.contains_key(&b.id) {
            return Err(VlcError::NotFound(format!(
                "CSS buffer {} not found",
                b.id
            )));
        }
        self.current_buffer = Some(b.id);
        Ok(())
    }

    /// Returns the currently active buffer handle, if any.
    pub fn current_buffer(&self) -> Option<YyBufferState> {
        self.current_buffer.map(|id| YyBufferState { id })
    }

    /// Returns the raw bytes stored for buffer `b`, if present.
    pub fn buffer_bytes(&self, b: YyBufferState) -> Option<&[u8]> {
        self.buffers.get(&b.id).map(|buf| buf.data.as_slice())
    }

    /// Returns the unread bytes of the active buffer, if one is selected.
    pub fn remaining_bytes(&self) -> Option<&[u8]> {
        let id = self.current_buffer?;
        self.buffers.get(&id).map(CssBuffer::remaining)
    }

    /// Consumes and returns the next byte from the active buffer, if available.
    pub fn read_byte(&mut self) -> Option<u8> {
        let id = self.current_buffer?;
        let buf = self.buffers.get_mut(&id)?;
        let byte = *buf.data.get(buf.cursor)?;
        buf.cursor += 1;
        Some(byte)
    }

    /// Returns the number of live buffers currently tracked by this scanner.
    pub fn buffer_count(&self) -> usize {
        self.buffers.len()
    }

    /// Returns `true` if [`CssScanner::destroy`] has been called.
    pub fn is_destroyed(&self) -> bool {
        self.destroyed
    }

    /// Releases all buffers and marks the scanner destroyed.
    pub fn destroy(&mut self) {
        self.buffers.clear();
        self.current_buffer = None;
        self.destroyed = true;
    }
}

/// Initializes a reentrant CSS lexer scanner (`int csslex_init(yyscan_t* scanner)`).
///
/// Returns `0` on success, matching Flex's `yylex_init` convention.
pub fn csslex_init(scanner: &mut Option<YyscanT>) -> i32 {
    *scanner = Some(CssScanner::new());
    0
}

/// Scans a UTF-8 CSS string (`YY_BUFFER_STATE css_scan_string(const char *yy_str, yyscan_t yyscanner)`).
pub fn css_scan_string(yy_str: &str, yyscanner: &mut YyscanT) -> VlcResult<YyBufferState> {
    yyscanner.scan_string(yy_str)
}

/// Scans a byte slice up to `len` bytes (`YY_BUFFER_STATE css_scan_bytes(const char *bytes, int, yyscan_t yyscanner)`).
pub fn css_scan_bytes(
    bytes: &[u8],
    len: i32,
    yyscanner: &mut YyscanT,
) -> VlcResult<YyBufferState> {
    yyscanner.scan_bytes_n(bytes, len)
}

/// Destroys a reentrant CSS lexer scanner (`int csslex_destroy(yyscan_t yyscanner)`).
///
/// Clears all owned buffers, drops the scanner if present, and returns `0`.
pub fn csslex_destroy(yyscanner: &mut Option<YyscanT>) -> i32 {
    if let Some(mut scanner) = yyscanner.take() {
        scanner.destroy();
    }
    0
}

/// Deletes a buffer from a scanner (`void css_delete_buffer(YY_BUFFER_STATE b, yyscan_t yyscanner)`).
pub fn css_delete_buffer(b: YyBufferState, yyscanner: &mut YyscanT) {
    yyscanner.delete_buffer(b);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_scan_string_and_destroy_lifecycle() {
        let mut scanner = None;
        assert_eq!(csslex_init(&mut scanner), 0);
        let sc = scanner.as_mut().expect("scanner initialized");

        let css = "::cue { color: #fff; }";
        let buf = css_scan_string(css, sc).expect("scan_string succeeds");
        assert_eq!(sc.current_buffer(), Some(buf));
        assert_eq!(sc.buffer_count(), 1);
        assert_eq!(sc.buffer_bytes(buf), Some(css.as_bytes()));
        assert_eq!(sc.remaining_bytes(), Some(css.as_bytes()));

        assert_eq!(sc.read_byte(), Some(b':'));
        assert_eq!(sc.read_byte(), Some(b':'));
        assert_eq!(sc.remaining_bytes(), Some(&css.as_bytes()[2..]));

        css_delete_buffer(buf, sc);
        assert_eq!(sc.current_buffer(), None);
        assert_eq!(sc.buffer_count(), 0);

        assert_eq!(csslex_destroy(&mut scanner), 0);
        assert!(scanner.is_none());
        assert_eq!(csslex_destroy(&mut scanner), 0);
    }

    #[test]
    fn scan_bytes_validates_bounds_and_switches_buffers() {
        let mut scanner = CssScanner::new();
        let raw = b"body { font-size: 14px; }extra";

        assert!(css_scan_bytes(raw, -1, &mut scanner).is_err());
        assert!(css_scan_bytes(raw, (raw.len() + 1) as i32, &mut scanner).is_err());

        let b1 = css_scan_bytes(raw, 25, &mut scanner).expect("valid prefix length");
        assert_eq!(scanner.buffer_bytes(b1), Some(&raw[..25]));

        let b2 = css_scan_string("b { font-weight: bold; }", &mut scanner).unwrap();
        assert_eq!(scanner.current_buffer(), Some(b2));
        assert_eq!(scanner.buffer_count(), 2);

        scanner.switch_to_buffer(b1).expect("switch back to b1");
        assert_eq!(scanner.current_buffer(), Some(b1));

        css_delete_buffer(b2, &mut scanner);
        assert!(scanner.switch_to_buffer(b2).is_err());
        assert_eq!(scanner.current_buffer(), Some(b1));
    }

    #[test]
    fn destroyed_scanner_rejects_new_buffers_and_yystype_matches() {
        let mut scanner = CssScanner::new();
        scanner.destroy();
        assert!(scanner.is_destroyed());
        assert!(css_scan_string("i { font-style: italic; }", &mut scanner).is_err());

        let val: Yystype = CssStype::String("cue".to_string());
        assert_eq!(val, VlcValue::String("cue".to_string()));
    }
}
