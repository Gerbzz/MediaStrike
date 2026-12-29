//! Pure-Rust port of `videolan/vlc` `src/input/stream_memory.c`
//! (`stream_t` wrapper around memory buffer and `input_attachment_t`).
//!
//! Upstream provenance:
//! - Source: `src/input/stream_memory.c`
//! - Copyright (C) 1999-2008 VLC authors and VideoLAN
//! - Authors: Sigmund Augdal Helberg `<dnumgis@videolan.org>`
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::io::{self, Read as IoRead, Seek as IoSeek, SeekFrom};
use std::sync::Arc;

use crate::prelude::*;

/// Stream control query codes mirroring `enum stream_query_e` from `vlc_stream.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum StreamQuery {
    CanSeek = 0,
    CanFastSeek = 1,
    CanPause = 2,
    CanControlPace = 3,
    CanDownload = 4,
    GetSize = 6,
    GetMtime = 7,
    GetPtsDelay = 0x101,
    GetTitleInfo = 0x102,
    GetTitle = 0x103,
    GetSeekpoint = 0x104,
    GetMeta = 0x105,
    GetContentType = 0x106,
    GetSignal = 0x107,
    GetTags = 0x108,
    GetType = 0x109,
    SetPauseState = 0x200,
    SetTitle = 0x201,
    SetSeekpoint = 0x202,
    SetRecordState = 0x203,
    SetPrivateIdState = 0x1000,
    SetPrivateIdCa = 0x1001,
    GetPrivateIdState = 0x1002,
}

impl StreamQuery {
    /// Converts a raw integer query code (`i_query`) into a [`StreamQuery`].
    pub const fn from_raw(query: i32) -> Option<Self> {
        match query {
            0 => Some(Self::CanSeek),
            1 => Some(Self::CanFastSeek),
            2 => Some(Self::CanPause),
            3 => Some(Self::CanControlPace),
            4 => Some(Self::CanDownload),
            6 => Some(Self::GetSize),
            7 => Some(Self::GetMtime),
            0x101 => Some(Self::GetPtsDelay),
            0x102 => Some(Self::GetTitleInfo),
            0x103 => Some(Self::GetTitle),
            0x104 => Some(Self::GetSeekpoint),
            0x105 => Some(Self::GetMeta),
            0x106 => Some(Self::GetContentType),
            0x107 => Some(Self::GetSignal),
            0x108 => Some(Self::GetTags),
            0x109 => Some(Self::GetType),
            0x200 => Some(Self::SetPauseState),
            0x201 => Some(Self::SetTitle),
            0x202 => Some(Self::SetSeekpoint),
            0x203 => Some(Self::SetRecordState),
            0x1000 => Some(Self::SetPrivateIdState),
            0x1001 => Some(Self::SetPrivateIdCa),
            0x1002 => Some(Self::GetPrivateIdState),
            _ => None,
        }
    }
}

/// Typed control result/response mirroring the `va_list` out-parameters of `Control()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum StreamControlValue {
    Bool(bool),
    Size(u64),
    PtsDelay(VlcTick),
    Ack,
}

/// Attachment payload mirroring `struct input_attachment_t` from `vlc_input.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub psz_name: Option<String>,
    pub psz_mime: Option<String>,
    pub psz_description: Option<String>,
    pub p_data: Vec<u8>,
}

impl InputAttachment {
    /// Creates a new attachment (`vlc_input_attachment_New`).
    pub fn new(
        name: Option<impl Into<String>>,
        mime: Option<impl Into<String>>,
        description: Option<impl Into<String>>,
        data: Vec<u8>,
    ) -> Self {
        Self {
            psz_name: name.map(Into::into),
            psz_mime: mime.map(Into::into),
            psz_description: description.map(Into::into),
            p_data: data,
        }
    }

    /// Returns the byte slice of the attachment data (`p_data` / `i_data`).
    pub fn data(&self) -> &[u8] {
        &self.p_data
    }

    /// Returns the attachment size in bytes (`i_data`).
    pub fn len(&self) -> usize {
        self.p_data.len()
    }

    /// Returns `true` if the attachment contains zero bytes.
    pub fn is_empty(&self) -> bool {
        self.p_data.is_empty()
    }
}

/// Safe backing storage for [`vlc_stream_memory_private`].
#[derive(Debug, Clone)]
pub enum MemoryBuffer<'a> {
    /// Owned buffer freed when the stream closes (`preserve == false` in C).
    Owned(Vec<u8>),
    /// Borrowed buffer preserved by caller (`preserve == true` in C).
    Borrowed(&'a [u8]),
    /// Reference-counted buffer preserved across clones (`preserve == true`).
    Shared(Arc<[u8]>),
    /// Attachment-backed buffer (`vlc_stream_AttachmentNew`).
    Attachment(Arc<InputAttachment>),
}

impl<'a> MemoryBuffer<'a> {
    pub fn as_slice(&self) -> &[u8] {
        match self {
            Self::Owned(v) => v.as_slice(),
            Self::Borrowed(s) => s,
            Self::Shared(s) => s.as_ref(),
            Self::Attachment(att) => att.p_data.as_slice(),
        }
    }

    pub fn len(&self) -> usize {
        self.as_slice().len()
    }

    pub fn is_empty(&self) -> bool {
        self.as_slice().is_empty()
    }

    pub fn is_preserved(&self) -> bool {
        !matches!(self, Self::Owned(_))
    }
}

/// Internal state of a memory stream (`struct vlc_stream_memory_private`).
#[derive(Debug, Clone)]
pub struct vlc_stream_memory_private<'a> {
    /// Current reading offset (`i_pos`).
    pub i_pos: usize,
    /// Total buffer length in bytes (`i_size`).
    pub i_size: usize,
    /// Backing memory buffer (`p_buffer`).
    pub p_buffer: MemoryBuffer<'a>,
    /// Whether the caller retains ownership of the underlying buffer (`preserve`).
    pub preserve: bool,
}

impl<'a> vlc_stream_memory_private<'a> {
    fn new(p_buffer: MemoryBuffer<'a>, preserve: bool) -> Self {
        let i_size = p_buffer.len();
        Self {
            i_pos: 0,
            i_size,
            p_buffer,
            preserve,
        }
    }

    fn as_slice(&self) -> &[u8] {
        &self.p_buffer.as_slice()[..self.i_size]
    }
}

/// Internal state of an attachment-backed memory stream
/// (`struct vlc_stream_attachment_private`).
#[derive(Debug, Clone)]
pub struct vlc_stream_attachment_private<'a> {
    pub memory: vlc_stream_memory_private<'a>,
    pub attachment: Arc<InputAttachment>,
}

/// Distinguishes memory-stream destruction semantics (`stream_MemoryDelete`,
/// `stream_MemoryPreserveDelete`, `stream_AttachmentDelete`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MemoryStreamKind {
    /// `stream_MemoryDelete` (`preserve == false`): releases owned buffer on close.
    OwnedMemory,
    /// `stream_MemoryPreserveDelete` (`preserve == true`): preserves caller buffer on close.
    PreservedMemory,
    /// `stream_AttachmentDelete`: releases held attachment reference and clears `psz_name`.
    Attachment,
}

/// Safe pure-Rust representation of VLC's memory `stream_t` wrapper.
#[derive(Debug, Clone)]
pub struct VlcMemoryStream<'a> {
    pub psz_name: Option<String>,
    pub kind: MemoryStreamKind,
    sys: vlc_stream_memory_private<'a>,
    last_error: Option<String>,
    paused: bool,
}

impl<'a> VlcMemoryStream<'a> {
    /// Creates a new memory stream mirroring `vlc_stream_MemoryNew`.
    ///
    /// - When `preserve` is `false`, corresponds to `stream_MemoryDelete` (stream owns
    ///   and drops `p_buffer`).
    /// - When `preserve` is `true`, corresponds to `stream_MemoryPreserveDelete`.
    pub fn vlc_stream_memory_new(p_buffer: Vec<u8>, preserve: bool) -> Self {
        let kind = if preserve {
            MemoryStreamKind::PreservedMemory
        } else {
            MemoryStreamKind::OwnedMemory
        };
        Self {
            psz_name: None,
            kind,
            sys: vlc_stream_memory_private::new(MemoryBuffer::Owned(p_buffer), preserve),
            last_error: None,
            paused: false,
        }
    }

    /// Creates a zero-copy preserved memory stream over a borrowed byte slice
    /// (`preserve = true`).
    pub fn from_slice(p_buffer: &'a [u8]) -> Self {
        Self {
            psz_name: None,
            kind: MemoryStreamKind::PreservedMemory,
            sys: vlc_stream_memory_private::new(MemoryBuffer::Borrowed(p_buffer), true),
            last_error: None,
            paused: false,
        }
    }

    /// Creates a preserved memory stream backed by an `Arc<[u8]>` (`preserve = true`).
    pub fn from_shared(p_buffer: Arc<[u8]>) -> Self {
        Self {
            psz_name: None,
            kind: MemoryStreamKind::PreservedMemory,
            sys: vlc_stream_memory_private::new(MemoryBuffer::Shared(p_buffer), true),
            last_error: None,
            paused: false,
        }
    }

    /// Creates a read-only stream backed by an `InputAttachment`
    /// mirroring `vlc_stream_AttachmentNew`.
    pub fn vlc_stream_attachment_new(attachment: Arc<InputAttachment>) -> Self {
        let sys = vlc_stream_memory_private::new(
            MemoryBuffer::Attachment(attachment),
            true,
        );
        Self {
            psz_name: Some("attachment".to_string()),
            kind: MemoryStreamKind::Attachment,
            sys,
            last_error: None,
            paused: false,
        }
    }

    /// Returns the current read offset (`i_pos`).
    pub fn pos(&self) -> usize {
        self.sys.i_pos
    }

    /// Returns the stream size in bytes (`i_size`).
    pub fn size(&self) -> usize {
        self.sys.i_size
    }

    /// Returns the number of unread bytes remaining in the buffer.
    pub fn remaining(&self) -> usize {
        self.sys.i_size.saturating_sub(self.sys.i_pos)
    }

    /// Returns whether the stream cursor has reached the end of the buffer.
    pub fn is_eof(&self) -> bool {
        self.sys.i_pos >= self.sys.i_size
    }

    /// Returns the held attachment if this stream was created by `vlc_stream_attachment_new`.
    pub fn attachment(&self) -> Option<&Arc<InputAttachment>> {
        match &self.sys.p_buffer {
            MemoryBuffer::Attachment(att) => Some(att),
            _ => None,
        }
    }

    /// Returns the last diagnostic error message emitted by `control()`, if any.
    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    /// Returns a view of the full underlying byte slice.
    pub fn as_slice(&self) -> &[u8] {
        self.sys.as_slice()
    }

    /// Mirrors `Read(stream_t *, void *p_read, size_t i_read)` from `stream_memory.c`.
    ///
    /// When `p_read` is `Some(buf)`, copies up to `min(i_read, buf.len(), remaining)` bytes
    /// into `buf` and advances `i_pos`.
    /// When `p_read` is `None`, skips up to `min(i_read, remaining)` bytes by advancing
    /// `i_pos` without copying (matching VLC's `if (p_read) memcpy(...)` behavior).
    pub fn read_opt(&mut self, p_read: Option<&mut [u8]>, mut i_read: usize) -> usize {
        let avail = self.sys.i_size.saturating_sub(self.sys.i_pos);
        if i_read > avail {
            i_read = avail;
        }
        if let Some(dst) = p_read {
            let to_copy = i_read.min(dst.len());
            let src = &self.sys.as_slice()[self.sys.i_pos..self.sys.i_pos + to_copy];
            dst[..to_copy].copy_from_slice(src);
            self.sys.i_pos += to_copy;
            return to_copy;
        }
        self.sys.i_pos += i_read;
        i_read
    }

    /// Convenience wrapper reading into `buf` (`Read(s, buf, buf.len())`).
    pub fn read_bytes(&mut self, buf: &mut [u8]) -> usize {
        let len = buf.len();
        self.read_opt(Some(buf), len)
    }

    /// Convenience wrapper skipping `i_read` bytes (`Read(s, NULL, i_read)`).
    pub fn skip(&mut self, i_read: usize) -> usize {
        self.read_opt(None, i_read)
    }

    /// Mirrors `Seek(stream_t *, uint64_t offset)` from `stream_memory.c`.
    ///
    /// Clamps `offset` to `i_size` and always returns `Ok(())` (`VLC_SUCCESS`).
    pub fn seek(&mut self, offset: u64) -> VlcResult<()> {
        let clamped = offset.min(self.sys.i_size as u64) as usize;
        self.sys.i_pos = clamped;
        Ok(())
    }

    /// Mirrors `Control(stream_t *, int i_query, va_list args)` from `stream_memory.c`.
    pub fn control(&mut self, query: StreamQuery, arg: Option<bool>) -> VlcResult<StreamControlValue> {
        match query {
            StreamQuery::GetSize => Ok(StreamControlValue::Size(self.sys.i_size as u64)),
            StreamQuery::CanSeek
            | StreamQuery::CanFastSeek
            | StreamQuery::CanPause
            | StreamQuery::CanControlPace => Ok(StreamControlValue::Bool(true)),
            StreamQuery::GetPtsDelay => Ok(StreamControlValue::PtsDelay(0)),
            StreamQuery::GetTitleInfo
            | StreamQuery::GetTitle
            | StreamQuery::GetSeekpoint
            | StreamQuery::GetMeta
            | StreamQuery::GetContentType
            | StreamQuery::GetSignal
            | StreamQuery::SetTitle
            | StreamQuery::SetSeekpoint => Err(VlcError::Generic(format!(
                "unsupported memory stream query: {query:?}"
            ))),
            StreamQuery::SetPauseState => {
                if let Some(paused) = arg {
                    self.paused = paused;
                }
                Ok(StreamControlValue::Ack)
            }
            StreamQuery::SetPrivateIdState
            | StreamQuery::SetPrivateIdCa
            | StreamQuery::GetPrivateIdState => {
                let msg = "Hey, what are you thinking? DO NOT USE PRIVATE STREAM CONTROLS!!!"
                    .to_string();
                self.last_error = Some(msg.clone());
                Err(VlcError::Generic(msg))
            }
            other => self.control_raw(other as i32),
        }
    }

    /// Raw integer query dispatcher matching `switch(i_query)` default handling in `Control()`.
    pub fn control_raw(&mut self, i_query: i32) -> VlcResult<StreamControlValue> {
        if let Some(q) = StreamQuery::from_raw(i_query) {
            match q {
                StreamQuery::CanDownload
                | StreamQuery::GetMtime
                | StreamQuery::GetTags
                | StreamQuery::GetType
                | StreamQuery::SetRecordState => {
                    let msg = format!("invalid vlc_stream_vaControl query=0x{i_query:x}");
                    self.last_error = Some(msg.clone());
                    Err(VlcError::Generic(msg))
                }
                _ => self.control(q, None),
            }
        } else {
            let msg = format!("invalid vlc_stream_vaControl query=0x{i_query:x}");
            self.last_error = Some(msg.clone());
            Err(VlcError::Generic(msg))
        }
    }

    /// Releases resources following the stream's deletion callback semantics and returns
    /// any preserved owned buffer when `kind == MemoryStreamKind::PreservedMemory`.
    pub fn close(mut self) -> Option<Vec<u8>> {
        match self.kind {
            MemoryStreamKind::OwnedMemory => {
                // `stream_MemoryDelete`: buffer is freed/dropped.
                None
            }
            MemoryStreamKind::PreservedMemory => {
                // `stream_MemoryPreserveDelete`: caller preserves buffer.
                match self.sys.p_buffer {
                    MemoryBuffer::Owned(v) => Some(v),
                    _ => None,
                }
            }
            MemoryStreamKind::Attachment => {
                // `stream_AttachmentDelete`: releases attachment (when `self` drops) & clears psz_name.
                self.psz_name.take();
                None
            }
        }
    }
}

impl IoRead for VlcMemoryStream<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        Ok(self.read_bytes(buf))
    }
}

impl IoSeek for VlcMemoryStream<'_> {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let size = self.sys.i_size as i128;
        let current = self.sys.i_pos as i128;
        let target: i128 = match pos {
            SeekFrom::Start(n) => n as i128,
            SeekFrom::End(delta) => size.saturating_add(delta as i128),
            SeekFrom::Current(delta) => current.saturating_add(delta as i128),
        };
        if target < 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid seek to a negative position",
            ));
        }
        let clamped = (target as u64).min(self.sys.i_size as u64);
        self.sys.i_pos = clamped as usize;
        Ok(clamped)
    }
}

/// Convenience constructor mirroring C's `vlc_stream_MemoryNew`.
pub fn vlc_stream_MemoryNew(p_buffer: Vec<u8>, preserve: bool) -> VlcMemoryStream<'static> {
    VlcMemoryStream::vlc_stream_memory_new(p_buffer, preserve)
}

/// Convenience constructor mirroring C's `vlc_stream_AttachmentNew`.
pub fn vlc_stream_AttachmentNew(attachment: Arc<InputAttachment>) -> VlcMemoryStream<'static> {
    VlcMemoryStream::vlc_stream_attachment_new(attachment)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Seek, SeekFrom};

    #[test]
    fn memory_stream_read_skip_and_eof() {
        let payload = b"VLC-MEMORY-STREAM".to_vec();
        let mut stream = vlc_stream_MemoryNew(payload.clone(), false);

        assert_eq!(stream.kind, MemoryStreamKind::OwnedMemory);
        assert_eq!(stream.pos(), 0);
        assert_eq!(stream.size(), payload.len());
        assert!(!stream.is_eof());

        let mut head = [0u8; 4];
        assert_eq!(stream.read_bytes(&mut head), 4);
        assert_eq!(&head, b"VLC-");
        assert_eq!(stream.pos(), 4);

        // Null-buffer skip behavior: Read(s, NULL, 7) skips "MEMORY-".
        assert_eq!(stream.skip(7), 7);
        assert_eq!(stream.pos(), 11);

        // Reading past EOF clamps to remaining bytes ("STREAM", 6 bytes).
        let mut tail = [0u8; 32];
        let n = stream.read(&mut tail).expect("std::io::Read must succeed");
        assert_eq!(n, 6);
        assert_eq!(&tail[..n], b"STREAM");
        assert!(stream.is_eof());
        assert_eq!(stream.read_bytes(&mut head), 0);
    }

    #[test]
    fn memory_stream_seek_clamping_and_std_seek() {
        let data = b"0123456789";
        let mut stream = VlcMemoryStream::from_slice(data);
        assert_eq!(stream.kind, MemoryStreamKind::PreservedMemory);

        // Seeking beyond i_size clamps to i_size and succeeds (VLC_SUCCESS).
        assert!(stream.seek(999).is_ok());
        assert_eq!(stream.pos(), 10);
        assert!(stream.is_eof());

        // std::io::Seek relative / end / negative error.
        let pos = Seek::seek(&mut stream, SeekFrom::End(-3)).unwrap();
        assert_eq!(pos, 7);
        let mut buf = [0u8; 3];
        assert_eq!(stream.read(&mut buf).unwrap(), 3);
        assert_eq!(&buf, b"789");

        let err = Seek::seek(&mut stream, SeekFrom::Start(2))
            .and_then(|_| Seek::seek(&mut stream, SeekFrom::Current(-5)))
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
    }

    #[test]
    fn memory_stream_control_queries() {
        let mut stream = vlc_stream_MemoryNew(vec![1, 2, 3, 4, 5], true);

        assert_eq!(
            stream.control(StreamQuery::GetSize, None),
            Ok(StreamControlValue::Size(5))
        );
        for cap in [
            StreamQuery::CanSeek,
            StreamQuery::CanFastSeek,
            StreamQuery::CanPause,
            StreamQuery::CanControlPace,
        ] {
            assert_eq!(stream.control(cap, None), Ok(StreamControlValue::Bool(true)));
        }
        assert_eq!(
            stream.control(StreamQuery::GetPtsDelay, None),
            Ok(StreamControlValue::PtsDelay(0))
        );
        assert_eq!(
            stream.control(StreamQuery::SetPauseState, Some(true)),
            Ok(StreamControlValue::Ack)
        );

        // Unsupported metadata/title queries fail with Generic error.
        assert!(matches!(
            stream.control(StreamQuery::GetMeta, None),
            Err(VlcError::Generic(_))
        ));

        // Private stream controls produce the upstream warning message.
        let priv_err = stream
            .control(StreamQuery::SetPrivateIdState, None)
            .unwrap_err();
        assert!(matches!(priv_err, VlcError::Generic(ref m) if m.contains("PRIVATE STREAM CONTROLS")));

        // Unknown raw query fails with invalid vlc_stream_vaControl diagnostic.
        let unknown_err = stream.control_raw(0x7fff).unwrap_err();
        assert!(matches!(unknown_err, VlcError::Generic(ref m) if m.contains("0x7fff")));

        // Preserved buffer can be recovered on close.
        assert_eq!(stream.close(), Some(vec![1, 2, 3, 4, 5]));
    }

    #[test]
    fn attachment_stream_lifecycle_and_reads() {
        let att = Arc::new(InputAttachment::new(
            Some("cover.jpg"),
            Some("image/jpeg"),
            Some("Album art"),
            vec![0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10],
        ));
        assert_eq!(Arc::strong_count(&att), 1);

        let mut stream = vlc_stream_AttachmentNew(Arc::clone(&att));
        assert_eq!(Arc::strong_count(&att), 2);
        assert_eq!(stream.psz_name.as_deref(), Some("attachment"));
        assert_eq!(stream.kind, MemoryStreamKind::Attachment);
        assert_eq!(stream.size(), 6);

        let mut magic = [0u8; 4];
        assert_eq!(stream.read_bytes(&mut magic), 4);
        assert_eq!(magic, [0xff, 0xd8, 0xff, 0xe0]);

        stream.seek(2).unwrap();
        let mut rest = Vec::new();
        stream.read_to_end(&mut rest).unwrap();
        assert_eq!(rest, vec![0xff, 0xe0, 0x00, 0x10]);

        // Closing attachment stream releases its Arc reference.
        assert_eq!(stream.close(), None);
        assert_eq!(Arc::strong_count(&att), 1);
    }
}
