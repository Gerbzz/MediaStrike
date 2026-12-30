//! Pure-Rust port of `videolan/vlc` `modules/misc/webservices/json_helper.h`.
//!
//! Copyright (C) 2012-2019 VLC authors, VideoLabs and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;
use std::io::{self, Read};

/// Default chunk size (64 KiB) used when reading JSON documents from a VLC stream.
pub const JSON_READ_CHUNK_SIZE: usize = 65_536;

/// Filter name passed to `vlc_stream_FilterNew` for compressed HTTP/webservice responses.
pub const JSON_INFLATE_FILTER: &str = "inflate";

/// JSON value variants corresponding to `enum json_type` / `struct json_value` in `demux/json/json.h`.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum JsonValue {
    #[default]
    Null,
    Boolean(bool),
    Number(f64),
    String(String),
    Array(Vec<JsonValue>),
    Object(JsonObject),
}

/// A single key/value entry corresponding to `struct json_member`.
#[derive(Debug, Clone, PartialEq)]
pub struct JsonMember {
    pub name: String,
    pub value: JsonValue,
}

impl JsonMember {
    /// Creates a new JSON object member.
    pub fn new(name: impl Into<String>, value: JsonValue) -> Self {
        Self {
            name: name.into(),
            value,
        }
    }
}

/// JSON object corresponding to `struct json_object`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JsonObject {
    pub members: Vec<JsonMember>,
}

impl JsonObject {
    /// Creates an empty JSON object.
    pub fn new() -> Self {
        Self {
            members: Vec::new(),
        }
    }

    /// Inserts or replaces a member by key name.
    pub fn insert(&mut self, name: impl Into<String>, value: JsonValue) {
        let name = name.into();
        if let Some(existing) = self.members.iter_mut().find(|m| m.name == name) {
            existing.value = value;
        } else {
            self.members.push(JsonMember { name, value });
        }
    }

    /// Looks up a member value by name (`json_get`).
    pub fn get(&self, name: &str) -> Option<&JsonValue> {
        self.members
            .iter()
            .find(|m| m.name == name)
            .map(|m| &m.value)
    }

    /// Looks up a string member by name (`json_get_str`).
    pub fn get_str(&self, name: &str) -> Option<&str> {
        match self.get(name) {
            Some(JsonValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }
}

/// Looks up a member value by name on a `JsonObject` (`json_get`).
pub fn json_get<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a JsonValue> {
    obj.get(name)
}

/// Looks up a string member by name on a `JsonObject` (`json_get_str`).
pub fn json_get_str<'a>(obj: &'a JsonObject, name: &str) -> Option<&'a str> {
    obj.get_str(name)
}

/// Duplicates a string member from `obj` at `key` (`json_dupstring`).
///
/// Returns `None` if `key` does not exist or does not hold a JSON string.
pub fn json_dupstring(obj: &JsonObject, key: &str) -> Option<String> {
    json_get_str(obj, key).map(ToOwned::to_owned)
}

/// Logger sink corresponding to `struct vlc_logger` used by `json_parse_error`.
pub trait JsonLogger {
    /// Records an error message (mirrors `vlc_error(logger, "%s", msg)`).
    fn error(&mut self, msg: &str);
}

/// Byte stream abstraction corresponding to `stream_t` for `json_retrieve_document`.
pub trait JsonByteStream {
    /// Reads up to `buf.len()` bytes into `buf`, returning `0` at EOF.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
}

/// Object/stream factory abstraction corresponding to `vlc_object_t` + `vlc_stream_*`.
pub trait JsonDocumentTransport {
    type Stream: JsonByteStream;

    /// Returns the current `no_interact` flag on the VLC object.
    fn no_interact(&self) -> bool;

    /// Updates the `no_interact` flag on the VLC object.
    fn set_no_interact(&mut self, no_interact: bool);

    /// Opens a stream for `url` (`vlc_stream_NewURL`).
    ///
    /// Returning `Ok(None)` mirrors `vlc_stream_NewURL` returning `NULL`.
    fn open_url(&mut self, url: &str) -> VlcResult<Option<Self::Stream>>;

    /// Optionally wraps `stream` with a named stream filter such as `"inflate"` (`vlc_stream_FilterNew`).
    ///
    /// If the filter is not applicable or unavailable, returns `stream` unwrapped.
    fn attach_filter(&mut self, stream: Self::Stream, filter_name: &str) -> Self::Stream {
        let _ = filter_name;
        stream
    }
}

/// Retrieves a JSON document from `url` via `obj`, mirroring `json_retrieve_document`.
///
/// Temporarily sets `no_interact = true` while calling `open_url` and restores the previous
/// value immediately afterward (even if opening fails). Attaches the `"inflate"` stream
/// filter when supported and reads in [`JSON_READ_CHUNK_SIZE`] increments until EOF.
pub fn json_retrieve_document<T: JsonDocumentTransport>(
    obj: &mut T,
    url: &str,
) -> VlcResult<Vec<u8>> {
    if url.is_empty() {
        return Err(VlcError::InvalidArg("empty URL".to_string()));
    }

    let saved_no_interact = obj.no_interact();
    obj.set_no_interact(true);
    let open_res = obj.open_url(url);
    obj.set_no_interact(saved_no_interact);

    let stream = match open_res? {
        Some(s) => s,
        None => return Err(VlcError::Io(format!("failed to open stream for URL: {url}"))),
    };

    let mut stream = obj.attach_filter(stream, JSON_INFLATE_FILTER);

    let mut buffer = Vec::new();
    let mut chunk = vec![0u8; JSON_READ_CHUNK_SIZE];

    loop {
        if buffer.len() >= usize::MAX.saturating_sub(JSON_READ_CHUNK_SIZE + 1) {
            break;
        }

        let n = stream.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        let read_len = n.min(chunk.len());
        buffer.extend_from_slice(&chunk[..read_len]);
    }

    Ok(buffer)
}

/// Retrieves a JSON document from `url` and validates it as UTF-8 text.
pub fn json_retrieve_document_str<T: JsonDocumentTransport>(
    obj: &mut T,
    url: &str,
) -> VlcResult<String> {
    let bytes = json_retrieve_document(obj, url)?;
    String::from_utf8(bytes)
        .map_err(|e| VlcError::InvalidArg(format!("invalid UTF-8 in JSON document: {e}")))
}

/// Helper state for feeding an in-memory buffer and capturing parse errors (`struct json_helper_sys`).
pub struct JsonHelperSys<'a> {
    pub logger: Option<&'a mut dyn JsonLogger>,
    pub buffer: &'a [u8],
    pub errors: Vec<String>,
}

impl<'a> JsonHelperSys<'a> {
    /// Creates a new `JsonHelperSys` backed by `buffer` with no external logger.
    pub fn new(buffer: &'a [u8]) -> Self {
        Self {
            logger: None,
            buffer,
            errors: Vec::new(),
        }
    }

    /// Creates a new `JsonHelperSys` backed by `buffer` and an error `logger`.
    pub fn with_logger(buffer: &'a [u8], logger: &'a mut dyn JsonLogger) -> Self {
        Self {
            logger: Some(logger),
            buffer,
            errors: Vec::new(),
        }
    }

    /// Returns the number of unread bytes remaining in `buffer`.
    pub fn remaining(&self) -> usize {
        self.buffer.len()
    }

    /// Returns all parse error messages logged via [`json_parse_error`].
    pub fn errors(&self) -> &[String] {
        &self.errors
    }
}

impl Read for JsonHelperSys<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        Ok(json_read(self, buf))
    }
}

/// Logs a JSON parser error message through `sys` (`json_parse_error`).
pub fn json_parse_error(sys: &mut JsonHelperSys<'_>, msg: &str) {
    if let Some(logger) = sys.logger.as_deref_mut() {
        logger.error(msg);
    }
    sys.errors.push(msg.to_owned());
}

/// Reads up to `buf.len()` bytes from `sys.buffer` into `buf` and advances the cursor (`json_read`).
pub fn json_read(sys: &mut JsonHelperSys<'_>, buf: &mut [u8]) -> usize {
    let s = buf.len().min(sys.buffer.len());
    buf[..s].copy_from_slice(&sys.buffer[..s]);
    sys.buffer = &sys.buffer[s..];
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestLogger {
        messages: Vec<String>,
    }

    impl JsonLogger for TestLogger {
        fn error(&mut self, msg: &str) {
            self.messages.push(msg.to_owned());
        }
    }

    struct MockStream {
        payload: Vec<u8>,
        offset: usize,
        max_step: usize,
    }

    impl JsonByteStream for MockStream {
        fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            if self.offset >= self.payload.len() {
                return Ok(0);
            }
            let avail = self.payload.len() - self.offset;
            let n = buf.len().min(self.max_step).min(avail);
            buf[..n].copy_from_slice(&self.payload[self.offset..self.offset + n]);
            self.offset += n;
            Ok(n)
        }
    }

    struct MockTransport {
        no_interact: bool,
        saw_no_interact_during_open: Option<bool>,
        saw_filter: Option<String>,
        payload: Option<Vec<u8>>,
        max_step: usize,
    }

    impl JsonDocumentTransport for MockTransport {
        type Stream = MockStream;

        fn no_interact(&self) -> bool {
            self.no_interact
        }

        fn set_no_interact(&mut self, no_interact: bool) {
            self.no_interact = no_interact;
        }

        fn open_url(&mut self, _url: &str) -> VlcResult<Option<Self::Stream>> {
            self.saw_no_interact_during_open = Some(self.no_interact);
            Ok(self.payload.clone().map(|payload| MockStream {
                payload,
                offset: 0,
                max_step: self.max_step,
            }))
        }

        fn attach_filter(&mut self, stream: Self::Stream, filter_name: &str) -> Self::Stream {
            self.saw_filter = Some(filter_name.to_owned());
            stream
        }
    }

    #[test]
    fn dupstring_clones_only_string_values() {
        let mut obj = JsonObject::new();
        obj.insert("title", JsonValue::String("VLC Media Player".to_owned()));
        obj.insert("track", JsonValue::Number(7.0));
        obj.insert("flag", JsonValue::Boolean(true));

        assert_eq!(json_dupstring(&obj, "title").as_deref(), Some("VLC Media Player"));
        assert_eq!(json_dupstring(&obj, "track"), None);
        assert_eq!(json_dupstring(&obj, "flag"), None);
        assert_eq!(json_dupstring(&obj, "missing"), None);
    }

    #[test]
    fn json_read_chunks_and_advances_cursor() {
        let data = b"{\"ok\":true,\"n\":42}";
        let mut sys = JsonHelperSys::new(data);
        let mut chunk = [0u8; 6];

        assert_eq!(json_read(&mut sys, &mut chunk), 6);
        assert_eq!(&chunk, b"{\"ok\":");
        assert_eq!(sys.remaining(), data.len() - 6);

        let mut rest = Vec::new();
        sys.read_to_end(&mut rest).expect("std::io::Read succeeds");
        assert_eq!(rest, b"true,\"n\":42}");
        assert_eq!(sys.remaining(), 0);
        assert_eq!(json_read(&mut sys, &mut chunk), 0);
    }

    #[test]
    fn json_parse_error_forwards_and_stores_messages() {
        let mut logger = TestLogger {
            messages: Vec::new(),
        };
        let mut sys = JsonHelperSys::with_logger(b"{bad", &mut logger);
        json_parse_error(&mut sys, "unexpected token at offset 1");

        assert_eq!(sys.errors(), &["unexpected token at offset 1"]);
        drop(sys);
        assert_eq!(logger.messages, vec!["unexpected token at offset 1"]);
    }

    #[test]
    fn retrieve_document_sets_and_restores_no_interact_and_reads_multi_chunk() {
        let large_json = vec![b'a'; JSON_READ_CHUNK_SIZE + 123];
        let mut transport = MockTransport {
            no_interact: false,
            saw_no_interact_during_open: None,
            saw_filter: None,
            payload: Some(large_json.clone()),
            max_step: 10_000,
        };

        let doc = json_retrieve_document(&mut transport, "https://example.test/data.json")
            .expect("document retrieval succeeds");

        assert_eq!(doc, large_json);
        assert_eq!(transport.saw_no_interact_during_open, Some(true));
        assert!(!transport.no_interact);
        assert_eq!(transport.saw_filter.as_deref(), Some(JSON_INFLATE_FILTER));
    }

    #[test]
    fn retrieve_document_restores_no_interact_when_open_returns_none() {
        let mut transport = MockTransport {
            no_interact: false,
            saw_no_interact_during_open: None,
            saw_filter: None,
            payload: None,
            max_step: 1024,
        };

        let err = json_retrieve_document(&mut transport, "https://example.test/missing.json")
            .expect_err("missing stream returns Io error");

        assert!(matches!(err, VlcError::Io(_)));
        assert_eq!(transport.saw_no_interact_during_open, Some(true));
        assert!(!transport.no_interact);
        assert_eq!(transport.saw_filter, None);
    }
}
