//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/stream_io_callback.cpp`.
//!
//! Matroska demuxer stream I/O callback adapter bridging VLC's `stream_t`
//! interface to libebml's `IOCallback` contract.
//!
//! Upstream provenance:
//! - Source: `modules/demux/mkv/stream_io_callback.cpp` (with interface
//!   declarations from `modules/demux/mkv/stream_io_callback.hpp`)
//! - Copyright (C) 2003-2004, 2010 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>,
//!            Steve Lhomme <steve.lhomme@free.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Seek origin matching `libebml::seek_mode`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SeekMode {
    /// Offset relative to the start of the stream (`seek_beginning`).
    #[default]
    Beginning,
    /// Offset relative to the current stream position (`seek_current`).
    Current,
    /// Offset subtracted from the total stream size (`seek_end`).
    End,
}

/// Safe Rust abstraction over VLC's `stream_t` operations required by
/// `vlc_stream_io_callback`.
pub trait VlcStream {
    /// Equivalent to `vlc_stream_Read(s, p_buffer, i_size)`.
    ///
    /// Returns the number of bytes read into `buf`, or an error on I/O failure.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Equivalent to `vlc_stream_Tell(s)`.
    fn tell(&self) -> u64;

    /// Equivalent to `stream_Size(s)`.
    ///
    /// Returns `0` when the total stream size is unknown.
    fn size(&self) -> u64;

    /// Equivalent to `vlc_stream_Seek(s, i_pos)`.
    fn seek(&mut self, pos: u64) -> VlcResult<()>;

    /// Equivalent to `vlc_stream_Delete(s)`, invoked on drop when `owner == true`.
    fn delete(&mut self) {}
}

impl<T: VlcStream + ?Sized> VlcStream for &mut T {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        (**self).read(buf)
    }

    fn tell(&self) -> u64 {
        (**self).tell()
    }

    fn size(&self) -> u64 {
        (**self).size()
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        (**self).seek(pos)
    }

    fn delete(&mut self) {
        (**self).delete();
    }
}

impl<T: VlcStream + ?Sized> VlcStream for Box<T> {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        (**self).read(buf)
    }

    fn tell(&self) -> u64 {
        (**self).tell()
    }

    fn size(&self) -> u64 {
        (**self).size()
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        (**self).seek(pos)
    }

    fn delete(&mut self) {
        (**self).delete();
    }
}

/// Pure-Rust representation of `libebml::IOCallback`.
pub trait IoCallback {
    /// Reads up to `buffer.len()` bytes into `buffer`.
    fn read(&mut self, buffer: &mut [u8]) -> u32;

    /// Repositions the stream cursor according to `offset` and `mode`.
    fn set_file_pointer(&mut self, offset: i64, mode: SeekMode);

    /// Writes `buffer` to the stream (unsupported for read-only demuxer streams).
    fn write(&mut self, buffer: &[u8]) -> usize;

    /// Returns the current stream byte offset.
    fn get_file_pointer(&self) -> u64;

    /// Closes the I/O callback.
    fn close(&mut self);
}

/// Pure-Rust port of `mkv::vlc_stream_io_callback`.
#[derive(Debug)]
pub struct VlcStreamIoCallback<S: VlcStream> {
    stream: Option<S>,
    mb_eof: bool,
    b_owner: bool,
}

impl<S: VlcStream> VlcStreamIoCallback<S> {
    /// Constructs a new `VlcStreamIoCallback` wrapping `stream`.
    ///
    /// Mirrors `vlc_stream_io_callback::vlc_stream_io_callback(stream_t *s_, bool b_owner_)`.
    pub fn new(stream: S, owner: bool) -> Self {
        Self {
            stream: Some(stream),
            mb_eof: false,
            b_owner: owner,
        }
    }

    /// Constructs a `VlcStreamIoCallback` from an optional stream, allowing
    /// representation of a null `stream_t *` handle.
    pub fn from_option(stream: Option<S>, owner: bool) -> Self {
        Self {
            stream,
            mb_eof: false,
            b_owner: owner,
        }
    }

    /// Returns whether the stream callback is currently in an EOF/failed-seek state (`IsEOF()`).
    pub fn is_eof(&self) -> bool {
        self.mb_eof
    }

    /// Returns whether this callback owns the underlying stream (`b_owner`).
    pub fn is_owner(&self) -> bool {
        self.b_owner
    }

    /// Returns an immutable reference to the wrapped stream, if present.
    pub fn stream(&self) -> Option<&S> {
        self.stream.as_ref()
    }

    /// Returns a mutable reference to the wrapped stream, if present.
    pub fn stream_mut(&mut self) -> Option<&mut S> {
        self.stream.as_mut()
    }

    /// Detaches and returns the wrapped stream without running `delete()` on drop.
    pub fn take_stream(&mut self) -> Option<S> {
        self.stream.take()
    }

    /// Reads `buffer.len()` bytes from the underlying VLC stream.
    ///
    /// Mirrors `vlc_stream_io_callback::read`: returns `0` if `buffer.is_empty()`,
    /// if `mb_eof` is set, on stream error, or if fewer than `buffer.len()` bytes
    /// were read; otherwise returns `buffer.len() as u32`.
    pub fn read(&mut self, buffer: &mut [u8]) -> u32 {
        let size = buffer.len();
        assert!(size <= u32::MAX as usize);

        if size == 0 || self.mb_eof {
            return 0;
        }

        let Some(s) = self.stream.as_mut() else {
            return 0;
        };

        match s.read(buffer) {
            Ok(read_bytes) if read_bytes >= size => size as u32,
            _ => 0,
        }
    }

    /// Repositions the stream pointer according to `offset` and `mode`.
    ///
    /// Mirrors `vlc_stream_io_callback::setFilePointer`.
    pub fn set_file_pointer(&mut self, offset: i64, mode: SeekMode) {
        let Some(s) = self.stream.as_mut() else {
            self.mb_eof = true;
            return;
        };

        let current = s.tell() as i64;
        let pos_opt = match mode {
            SeekMode::Beginning => Some(offset),
            SeekMode::End => (s.size() as i64).checked_sub(offset),
            SeekMode::Current => current.checked_add(offset),
        };

        let Some(pos) = pos_opt else {
            self.mb_eof = true;
            return;
        };

        if pos == current {
            if self.mb_eof {
                // If previous set_file_pointer() failed we may be back in the available data.
                let size = s.size() as i64;
                if size != 0 && pos < size {
                    self.mb_eof = pos < 0 || s.seek(pos as u64).is_err();
                }
            }
            return;
        }

        if pos < 0 {
            self.mb_eof = true;
            return;
        }

        let size = s.size() as i64;
        if size != 0 && pos >= size {
            self.mb_eof = true;
            return;
        }

        self.mb_eof = false;
        if s.seek(pos as u64).is_err() {
            self.mb_eof = true;
        }
    }

    /// Returns the current stream offset, or `0` if the underlying stream is absent.
    ///
    /// Mirrors `vlc_stream_io_callback::getFilePointer`.
    pub fn get_file_pointer(&self) -> u64 {
        match self.stream.as_ref() {
            None => 0,
            Some(s) => s.tell(),
        }
    }

    /// Read-only demuxer stream callback; always returns `0`.
    ///
    /// Mirrors `vlc_stream_io_callback::write`.
    pub fn write(&mut self, _buffer: &[u8]) -> usize {
        0
    }

    /// No-op close hook matching `vlc_stream_io_callback::close`.
    pub fn close(&mut self) {}
}

impl<S: VlcStream> IoCallback for VlcStreamIoCallback<S> {
    fn read(&mut self, buffer: &mut [u8]) -> u32 {
        Self::read(self, buffer)
    }

    fn set_file_pointer(&mut self, offset: i64, mode: SeekMode) {
        Self::set_file_pointer(self, offset, mode);
    }

    fn write(&mut self, buffer: &[u8]) -> usize {
        Self::write(self, buffer)
    }

    fn get_file_pointer(&self) -> u64 {
        Self::get_file_pointer(self)
    }

    fn close(&mut self) {
        Self::close(self);
    }
}

impl<S: VlcStream> Drop for VlcStreamIoCallback<S> {
    fn drop(&mut self) {
        if self.b_owner {
            if let Some(mut stream) = self.stream.take() {
                stream.delete();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    struct MockStream {
        data: Vec<u8>,
        pos: u64,
        reported_size: Option<u64>,
        fail_read: bool,
        fail_seek: bool,
        seek_calls: usize,
        read_calls: usize,
        delete_count: Rc<Cell<usize>>,
    }

    impl MockStream {
        fn new(data: Vec<u8>) -> Self {
            Self {
                data,
                pos: 0,
                reported_size: None,
                fail_read: false,
                fail_seek: false,
                seek_calls: 0,
                read_calls: 0,
                delete_count: Rc::new(Cell::new(0)),
            }
        }

        fn with_delete_counter(mut self, counter: Rc<Cell<usize>>) -> Self {
            self.delete_count = counter;
            self
        }
    }

    impl VlcStream for MockStream {
        fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
            self.read_calls += 1;
            if self.fail_read {
                return Err(VlcError::Io("mock read error".to_owned()));
            }
            let start = self.pos as usize;
            if start >= self.data.len() {
                return Ok(0);
            }
            let avail = self.data.len() - start;
            let count = avail.min(buf.len());
            buf[..count].copy_from_slice(&self.data[start..start + count]);
            self.pos += count as u64;
            Ok(count)
        }

        fn tell(&self) -> u64 {
            self.pos
        }

        fn size(&self) -> u64 {
            self.reported_size.unwrap_or(self.data.len() as u64)
        }

        fn seek(&mut self, pos: u64) -> VlcResult<()> {
            self.seek_calls += 1;
            if self.fail_seek {
                return Err(VlcError::Io("mock seek error".to_owned()));
            }
            self.pos = pos;
            Ok(())
        }

        fn delete(&mut self) {
            self.delete_count.set(self.delete_count.get() + 1);
        }
    }

    #[test]
    fn test_read_full_short_zero_and_eof() {
        let stream = MockStream::new(b"ABCDEF".to_vec());
        let mut cb = VlcStreamIoCallback::new(stream, false);

        // Zero-length read returns 0 without touching the underlying stream.
        assert_eq!(cb.read(&mut []), 0);
        assert_eq!(cb.stream().unwrap().read_calls, 0);

        // Exact read succeeds and advances file pointer.
        let mut buf = [0u8; 4];
        assert_eq!(cb.read(&mut buf), 4);
        assert_eq!(&buf, b"ABCD");
        assert_eq!(cb.get_file_pointer(), 4);

        // Short read (2 bytes left vs 4 requested) returns 0 per VLC semantics.
        let mut buf2 = [0u8; 4];
        assert_eq!(cb.read(&mut buf2), 0);

        // Underlying read error also returns 0.
        cb.set_file_pointer(0, SeekMode::Beginning);
        cb.stream_mut().unwrap().fail_read = true;
        assert_eq!(cb.read(&mut buf), 0);

        // When mb_eof is set, read short-circuits without calling stream.read.
        cb.stream_mut().unwrap().fail_read = false;
        let calls_before = cb.stream().unwrap().read_calls;
        cb.set_file_pointer(100, SeekMode::Beginning);
        assert!(cb.is_eof());
        assert_eq!(cb.read(&mut buf), 0);
        assert_eq!(cb.stream().unwrap().read_calls, calls_before);
    }

    #[test]
    fn test_set_file_pointer_modes_and_bounds() {
        let stream = MockStream::new(vec![0u8; 16]);
        let mut cb = VlcStreamIoCallback::new(stream, false);

        cb.set_file_pointer(5, SeekMode::Beginning);
        assert!(!cb.is_eof());
        assert_eq!(cb.get_file_pointer(), 5);

        cb.set_file_pointer(3, SeekMode::Current);
        assert!(!cb.is_eof());
        assert_eq!(cb.get_file_pointer(), 8);

        cb.set_file_pointer(4, SeekMode::End);
        assert!(!cb.is_eof());
        assert_eq!(cb.get_file_pointer(), 12);

        // Out-of-bounds negative and >= size positions set EOF without seeking.
        let seeks_before = cb.stream().unwrap().seek_calls;
        cb.set_file_pointer(-1, SeekMode::Beginning);
        assert!(cb.is_eof());
        assert_eq!(cb.stream().unwrap().seek_calls, seeks_before);

        cb.set_file_pointer(16, SeekMode::Beginning);
        assert!(cb.is_eof());
        assert_eq!(cb.stream().unwrap().seek_calls, seeks_before);

        // Unknown stream size (0) allows seeking >= 0 and reflects seek errors in mb_eof.
        cb.stream_mut().unwrap().reported_size = Some(0);
        cb.set_file_pointer(4, SeekMode::Beginning);
        assert!(!cb.is_eof());
        assert_eq!(cb.get_file_pointer(), 4);

        cb.stream_mut().unwrap().fail_seek = true;
        cb.set_file_pointer(8, SeekMode::Beginning);
        assert!(cb.is_eof());
    }

    #[test]
    fn test_set_file_pointer_same_position_recovers_eof() {
        let stream = MockStream::new(vec![0u8; 10]);
        let mut cb = VlcStreamIoCallback::new(stream, false);

        // Seeking to the current offset when not at EOF is a no-op.
        cb.set_file_pointer(0, SeekMode::Beginning);
        assert_eq!(cb.stream().unwrap().seek_calls, 0);

        // Force EOF via failed out-of-range seek, then seek back to current offset (0).
        cb.set_file_pointer(10, SeekMode::Beginning);
        assert!(cb.is_eof());

        cb.set_file_pointer(0, SeekMode::Beginning);
        assert!(!cb.is_eof());
        assert_eq!(cb.stream().unwrap().seek_calls, 1);

        // If re-seek at same offset fails, EOF stays set.
        cb.set_file_pointer(20, SeekMode::Beginning);
        assert!(cb.is_eof());
        cb.stream_mut().unwrap().fail_seek = true;
        cb.set_file_pointer(0, SeekMode::Beginning);
        assert!(cb.is_eof());
    }

    #[test]
    fn test_null_stream_and_write_noop() {
        let mut cb: VlcStreamIoCallback<MockStream> = VlcStreamIoCallback::from_option(None, false);
        assert_eq!(cb.get_file_pointer(), 0);
        assert_eq!(cb.write(b"hello"), 0);
        let mut buf = [0u8; 4];
        assert_eq!(cb.read(&mut buf), 0);
        cb.close();
    }

    #[test]
    fn test_drop_owner_calls_delete_only_when_owner() {
        let counter = Rc::new(Cell::new(0));

        {
            let non_owner_stream = MockStream::new(vec![1, 2, 3]).with_delete_counter(Rc::clone(&counter));
            let cb = VlcStreamIoCallback::new(non_owner_stream, false);
            assert!(!cb.is_owner());
        }
        assert_eq!(counter.get(), 0);

        {
            let owner_stream = MockStream::new(vec![1, 2, 3]).with_delete_counter(Rc::clone(&counter));
            let cb = VlcStreamIoCallback::new(owner_stream, true);
            assert!(cb.is_owner());
        }
        assert_eq!(counter.get(), 1);
    }
}
