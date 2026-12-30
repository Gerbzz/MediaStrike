//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/stream_io_callback.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/demux/mkv/stream_io_callback.hpp` (and paired
//!   `modules/demux/mkv/stream_io_callback.cpp`)
//! - Copyright (C) 2003-2004, 2010 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Steve Lhomme
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides the Matroska demuxer stream I/O callback adapter
//! ([`VlcStreamIoCallback`] / [`vlc_stream_io_callback`]) bridging VLC's
//! `stream_t` interface to `libebml::IOCallback`, and the Matroska EBML stream
//! wrapper ([`MatroskaIoStream`] / [`matroska_iostream_c`]).

use crate::prelude::*;

/// Seek origin matching `libebml::seek_mode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SeekMode {
    /// Seek relative to the beginning of the stream (`seek_beginning`).
    #[default]
    SeekBeginning,
    /// Seek relative to the current stream position (`seek_current`).
    SeekCurrent,
    /// Seek relative to the end of the stream (`seek_end`).
    SeekEnd,
}

/// Abstract stream interface mirroring VLC's `stream_t` operations used by
/// `mkv::vlc_stream_io_callback`.
pub trait VlcStream {
    /// Reads up to `buf.len()` bytes into `buf` (`vlc_stream_Read`).
    fn stream_read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Seeks to byte offset `pos` from the start of the stream (`vlc_stream_Seek`).
    fn stream_seek(&mut self, pos: u64) -> VlcResult<()>;

    /// Returns the current byte position in the stream (`vlc_stream_Tell`).
    fn stream_tell(&self) -> u64;

    /// Returns the total byte size of the stream, or `0` if unknown (`stream_Size`).
    fn stream_size(&self) -> u64;

    /// Releases stream resources when owned (`vlc_stream_Delete`).
    fn stream_close(&mut self) {}
}

impl<T: VlcStream + ?Sized> VlcStream for Box<T> {
    fn stream_read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        (**self).stream_read(buf)
    }

    fn stream_seek(&mut self, pos: u64) -> VlcResult<()> {
        (**self).stream_seek(pos)
    }

    fn stream_tell(&self) -> u64 {
        (**self).stream_tell()
    }

    fn stream_size(&self) -> u64 {
        (**self).stream_size()
    }

    fn stream_close(&mut self) {
        (**self).stream_close()
    }
}

/// In-memory [`VlcStream`] backed by a byte buffer.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MemoryStream {
    data: Vec<u8>,
    pos: u64,
}

impl MemoryStream {
    /// Creates a new `MemoryStream` positioned at byte `0`.
    pub fn new(data: Vec<u8>) -> Self {
        Self { data, pos: 0 }
    }

    /// Returns the underlying byte slice.
    pub fn as_slice(&self) -> &[u8] {
        &self.data
    }
}

impl VlcStream for MemoryStream {
    fn stream_read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let start = usize::try_from(self.pos)
            .unwrap_or(self.data.len())
            .min(self.data.len());
        let avail = &self.data[start..];
        let n = avail.len().min(buf.len());
        buf[..n].copy_from_slice(&avail[..n]);
        self.pos = (start + n) as u64;
        Ok(n)
    }

    fn stream_seek(&mut self, pos: u64) -> VlcResult<()> {
        if pos > self.data.len() as u64 {
            return Err(VlcError::Eof);
        }
        self.pos = pos;
        Ok(())
    }

    fn stream_tell(&self) -> u64 {
        self.pos
    }

    fn stream_size(&self) -> u64 {
        self.data.len() as u64
    }
}

/// Pure-Rust equivalent of `libebml::IOCallback`.
pub trait IoCallback {
    /// Reads `buffer.len()` bytes into `buffer`, returning the byte count read
    /// or `0` on EOF/short read/error (`IOCallback::read`).
    fn read(&mut self, buffer: &mut [u8]) -> u32;

    /// Repositions the stream cursor according to `offset` and `mode`
    /// (`IOCallback::setFilePointer`).
    fn set_file_pointer(&mut self, offset: i64, mode: SeekMode);

    /// Writes `buffer` to the stream (`IOCallback::write`).
    fn write(&mut self, buffer: &[u8]) -> usize;

    /// Returns the current byte offset in the stream (`IOCallback::getFilePointer`).
    fn get_file_pointer(&self) -> u64;

    /// Closes the callback (`IOCallback::close`).
    fn close(&mut self) {}
}

/// VLC stream I/O callback adapter (`mkv::vlc_stream_io_callback`).
///
/// Wraps a [`VlcStream`] and tracks EOF state (`mb_eof`) and ownership
/// (`b_owner`). When `b_owner` is `true`, [`VlcStream::stream_close`] is
/// invoked on drop (mirroring `vlc_stream_Delete(s)`).
#[derive(Debug)]
pub struct VlcStreamIoCallback<S: VlcStream> {
    stream: Option<S>,
    mb_eof: bool,
    b_owner: bool,
}

/// Upstream C++ symbol alias for [`VlcStreamIoCallback`].
#[allow(non_camel_case_types)]
pub type vlc_stream_io_callback<S> = VlcStreamIoCallback<S>;

impl<S: VlcStream> VlcStreamIoCallback<S> {
    /// Constructs a new `VlcStreamIoCallback` (`vlc_stream_io_callback(stream_t *, bool owner)`).
    pub fn new(stream: S, owner: bool) -> Self {
        Self {
            stream: Some(stream),
            mb_eof: false,
            b_owner: owner,
        }
    }

    /// Returns `true` if the callback is currently at/past EOF (`IsEOF()`).
    pub fn is_eof(&self) -> bool {
        self.mb_eof
    }

    /// Returns `true` if this callback owns the underlying stream (`b_owner`).
    pub fn is_owner(&self) -> bool {
        self.b_owner
    }

    /// Convenience helper matching C++ default argument `setFilePointer(offset, seek_beginning)`.
    pub fn set_file_pointer_beginning(&mut self, offset: i64) {
        self.set_file_pointer(offset, SeekMode::SeekBeginning);
    }

    /// Returns a shared reference to the underlying stream if still attached.
    pub fn stream(&self) -> Option<&S> {
        self.stream.as_ref()
    }

    /// Returns a mutable reference to the underlying stream if still attached.
    pub fn stream_mut(&mut self) -> Option<&mut S> {
        self.stream.as_mut()
    }
}

impl<S: VlcStream> IoCallback for VlcStreamIoCallback<S> {
    fn read(&mut self, buffer: &mut [u8]) -> u32 {
        assert!(
            buffer.len() <= u32::MAX as usize,
            "read size exceeds u32::MAX"
        );

        if buffer.is_empty() || self.mb_eof {
            return 0;
        }

        let Some(stream) = self.stream.as_mut() else {
            self.mb_eof = true;
            return 0;
        };

        match stream.stream_read(buffer) {
            Ok(n) if n >= buffer.len() => n as u32,
            _ => 0,
        }
    }

    fn set_file_pointer(&mut self, offset: i64, mode: SeekMode) {
        let Some(stream) = self.stream.as_mut() else {
            self.mb_eof = true;
            return;
        };

        let current = i64::try_from(stream.stream_tell()).unwrap_or(i64::MAX);
        let size = i64::try_from(stream.stream_size()).unwrap_or(i64::MAX);

        let target_pos = match mode {
            SeekMode::SeekBeginning => offset,
            SeekMode::SeekEnd => size.saturating_sub(offset),
            SeekMode::SeekCurrent => current.saturating_add(offset),
        };

        if target_pos == current {
            if self.mb_eof && size != 0 && target_pos >= 0 && target_pos < size {
                self.mb_eof = stream.stream_seek(target_pos as u64).is_err();
            }
            return;
        }

        if target_pos < 0 || (size != 0 && target_pos >= size) {
            self.mb_eof = true;
            return;
        }

        self.mb_eof = false;
        if stream.stream_seek(target_pos as u64).is_err() {
            self.mb_eof = true;
        }
    }

    fn write(&mut self, _buffer: &[u8]) -> usize {
        0
    }

    fn get_file_pointer(&self) -> u64 {
        match self.stream.as_ref() {
            Some(stream) => stream.stream_tell(),
            None => 0,
        }
    }

    fn close(&mut self) {}
}

impl<S: VlcStream> Drop for VlcStreamIoCallback<S> {
    fn drop(&mut self) {
        if self.b_owner {
            if let Some(mut stream) = self.stream.take() {
                stream.stream_close();
            }
        }
    }
}

/// Base EBML stream wrapper over an [`IoCallback`] (`libebml::EbmlStream`).
#[derive(Debug)]
pub struct EbmlStream<IO: IoCallback> {
    io: IO,
}

impl<IO: IoCallback> EbmlStream<IO> {
    /// Creates a new `EbmlStream` wrapping `io`.
    pub fn new(io: IO) -> Self {
        Self { io }
    }

    /// Returns a shared reference to the underlying [`IoCallback`].
    pub fn io(&self) -> &IO {
        &self.io
    }

    /// Returns a mutable reference to the underlying [`IoCallback`] (`EbmlStream::I_O()`).
    pub fn io_mut(&mut self) -> &mut IO {
        &mut self.io
    }

    /// Consumes the `EbmlStream` and returns the inner [`IoCallback`].
    pub fn into_inner(self) -> IO {
        self.io
    }
}

/// Matroska EBML stream (`mkv::matroska_iostream_c`).
///
/// Wraps [`EbmlStream`] and hides the generic `EbmlStream::I_O()` accessor in
/// favor of returning the concrete [`VlcStreamIoCallback`].
#[derive(Debug)]
pub struct MatroskaIoStream<S: VlcStream> {
    inner: EbmlStream<VlcStreamIoCallback<S>>,
}

/// Upstream C++ symbol alias for [`MatroskaIoStream`].
#[allow(non_camel_case_types)]
pub type matroska_iostream_c<S> = MatroskaIoStream<S>;

impl<S: VlcStream> MatroskaIoStream<S> {
    /// Constructs a `MatroskaIoStream` from `io` (`matroska_iostream_c(vlc_stream_io_callback & io)`).
    pub fn new(io: VlcStreamIoCallback<S>) -> Self {
        Self {
            inner: EbmlStream::new(io),
        }
    }

    /// Returns a mutable reference to the underlying [`VlcStreamIoCallback`]
    /// (`matroska_iostream_c::I_O()`).
    pub fn i_o(&mut self) -> &mut VlcStreamIoCallback<S> {
        self.inner.io_mut()
    }

    /// Returns a shared reference to the underlying [`VlcStreamIoCallback`].
    pub fn i_o_ref(&self) -> &VlcStreamIoCallback<S> {
        self.inner.io()
    }

    /// Consumes `MatroskaIoStream` and returns the inner [`VlcStreamIoCallback`].
    pub fn into_inner(self) -> VlcStreamIoCallback<S> {
        self.inner.into_inner()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    struct TrackedStream {
        inner: MemoryStream,
        closed: Rc<Cell<bool>>,
    }

    impl TrackedStream {
        fn new(data: Vec<u8>, closed: Rc<Cell<bool>>) -> Self {
            Self {
                inner: MemoryStream::new(data),
                closed,
            }
        }
    }

    impl VlcStream for TrackedStream {
        fn stream_read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            self.inner.stream_read(buf)
        }

        fn stream_seek(&mut self, pos: u64) -> VlcResult<()> {
            self.inner.stream_seek(pos)
        }

        fn stream_tell(&self) -> u64 {
            self.inner.stream_tell()
        }

        fn stream_size(&self) -> u64 {
            self.inner.stream_size()
        }

        fn stream_close(&mut self) {
            self.closed.set(true);
        }
    }

    #[test]
    fn read_and_short_read_contract() {
        let stream = MemoryStream::new(vec![0x1A, 0x45, 0xDF, 0xA3, 0x9F]);
        let mut cb = VlcStreamIoCallback::new(stream, false);

        assert!(!cb.is_eof());
        assert_eq!(cb.get_file_pointer(), 0);

        let mut header = [0u8; 4];
        assert_eq!(cb.read(&mut header), 4);
        assert_eq!(header, [0x1A, 0x45, 0xDF, 0xA3]);
        assert_eq!(cb.get_file_pointer(), 4);

        // Empty read returns 0.
        assert_eq!(cb.read(&mut []), 0);

        // Requesting more bytes than remaining returns 0 per VLC's contract.
        let mut tail = [0u8; 4];
        assert_eq!(cb.read(&mut tail), 0);
    }

    #[test]
    fn seek_modes_and_eof_recovery() {
        let stream = MemoryStream::new(vec![10, 20, 30, 40, 50, 60]);
        let mut cb = VlcStreamIoCallback::new(stream, false);

        cb.set_file_pointer(2, SeekMode::SeekBeginning);
        assert!(!cb.is_eof());
        assert_eq!(cb.get_file_pointer(), 2);

        cb.set_file_pointer(2, SeekMode::SeekCurrent);
        assert!(!cb.is_eof());
        assert_eq!(cb.get_file_pointer(), 4);

        cb.set_file_pointer(3, SeekMode::SeekEnd);
        assert!(!cb.is_eof());
        assert_eq!(cb.get_file_pointer(), 3);

        // Out-of-bounds seek marks EOF without moving the underlying position.
        cb.set_file_pointer(6, SeekMode::SeekBeginning);
        assert!(cb.is_eof());
        assert_eq!(cb.get_file_pointer(), 3);

        // Seeking back to the current in-bounds position clears mb_eof.
        cb.set_file_pointer(3, SeekMode::SeekBeginning);
        assert!(!cb.is_eof());

        let mut one = [0u8; 1];
        assert_eq!(cb.read(&mut one), 1);
        assert_eq!(one, [40]);

        // Negative seek marks EOF and blocks reads.
        cb.set_file_pointer(-1, SeekMode::SeekBeginning);
        assert!(cb.is_eof());
        assert_eq!(cb.read(&mut one), 0);
    }

    #[test]
    fn write_returns_zero_and_close_is_noop() {
        let stream = MemoryStream::new(vec![1, 2, 3]);
        let mut cb = VlcStreamIoCallback::new(stream, false);
        cb.set_file_pointer_beginning(1);

        assert_eq!(cb.write(&[9, 8, 7]), 0);
        cb.close();
        assert_eq!(cb.get_file_pointer(), 1);
    }

    #[test]
    fn owner_drop_and_matroska_iostream() {
        let closed_owned = Rc::new(Cell::new(false));
        let closed_borrowed = Rc::new(Cell::new(false));

        {
            let borrowed = TrackedStream::new(vec![1, 2, 3, 4], Rc::clone(&closed_borrowed));
            let cb = VlcStreamIoCallback::new(borrowed, false);
            assert!(!cb.is_owner());
            let mut ios = MatroskaIoStream::new(cb);
            ios.i_o().set_file_pointer(2, SeekMode::SeekBeginning);
            assert_eq!(ios.i_o_ref().get_file_pointer(), 2);
        }
        assert!(!closed_borrowed.get());

        {
            let owned = TrackedStream::new(vec![5, 6, 7, 8], Rc::clone(&closed_owned));
            let cb = VlcStreamIoCallback::new(owned, true);
            assert!(cb.is_owner());
            let _ios = matroska_iostream_c::new(cb);
        }
        assert!(closed_owned.get());
    }
}
