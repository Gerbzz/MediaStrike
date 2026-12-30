//! Pure-Rust port of `videolan/vlc` `modules/stream_filter/skiptags.c`.
//!
//! Upstream provenance:
//! - Source: `modules/stream_filter/skiptags.c`
//! - Copyright (C) 2005-2008 VLC authors and VideoLAN
//! - Copyright (C) 2016-2017 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Stream filter that detects and skips leading ID3v2 and APEv1/APEv2 tags,
//! preserving up to `MAX_TAGS` tags (each up to `MAX_TAG_SIZE` bytes) for
//! `STREAM_GET_TAGS` queries and adjusting `STREAM_GET_SIZE` and `Seek` offsets
//! by `header_skip`.

use crate::prelude::*;

/// Maximum number of leading tag blocks retained in memory (`MAX_TAGS`).
pub const MAX_TAGS: usize = 16;

/// Maximum individual tag size retained in memory (`MAX_TAG_SIZE = 1 << 21`, 2 MiB).
/// Larger tags are skipped without buffering.
pub const MAX_TAG_SIZE: usize = 1 << 21;

/// VLC module capability string.
pub const MODULE_CAPABILITY: &str = "stream_filter";

/// VLC module priority score (`set_capability("stream_filter", 330)`).
pub const MODULE_SCORE: i32 = 330;

/// VLC module description.
pub const MODULE_DESCRIPTION: &str = "APE/ID3 tags-skipping filter";

/// Fixed size of an ID3v2 header in bytes.
pub const ID3_HEADER_SIZE: usize = 10;

/// Fixed size of an ID3v2 footer in bytes.
pub const ID3_FOOTER_SIZE: usize = 10;

/// Fixed size of an APE tag header/footer in bytes.
pub const APE_HEADER_SIZE: usize = 32;

/// APEv2 flags bit 29: indicates the structure is a header (rather than a footer).
pub const APE_FLAG_IS_HEADER: u32 = 1 << 29;

/// APEv2 flags bit 30: indicates the tag contains a 32-byte header.
pub const APE_FLAG_HAS_HEADER: u32 = 1 << 30;

/// Parsed ID3v2 tag header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Id3Header {
    pub version: u8,
    pub revision: u8,
    pub has_footer: bool,
    pub total_size: u32,
}

/// Parsed APEv1/APEv2 tag header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApeHeader {
    pub version: u32,
    pub flags: u32,
    pub total_size: u32,
}

/// Control queries corresponding to VLC `stream_query_e` handled by `skiptags`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamQuery {
    GetTags,
    GetSize,
    CanSeek,
    CanFastSeek,
    Custom(u32),
}

/// Control replies returned by [`SkiptagsFilter::control`] and [`StreamSource::control`].
#[derive(Debug, Clone, PartialEq)]
pub enum StreamReply<'a> {
    Tags(&'a [VlcFrame]),
    Size(u64),
    Bool(bool),
    Unsupported,
}

/// Minimal stream interface mirroring `stream_t` operations used by `skiptags.c`.
pub trait StreamSource {
    /// Peeks up to `buf.len()` bytes without advancing the stream position.
    fn peek(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Returns the current byte offset (`vlc_stream_Tell`).
    fn tell(&self) -> u64;

    /// Seeks to an absolute byte offset (`vlc_stream_Seek`).
    fn seek(&mut self, offset: u64) -> VlcResult<()>;

    /// Reads up to `buf.len()` bytes, returning `0` on EOF (`vlc_stream_Read`).
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Returns the total byte size of the stream (`vlc_stream_GetSize`).
    fn get_size(&self) -> VlcResult<u64>;

    /// Reads a block of up to `size` bytes (`vlc_stream_Block`).
    fn read_block(&mut self, size: usize) -> VlcResult<VlcFrame> {
        let mut data = vec![0u8; size];
        let mut total = 0usize;
        while total < size {
            let n = self.read(&mut data[total..])?;
            if n == 0 {
                break;
            }
            total += n;
        }
        data.truncate(total);
        Ok(VlcFrame::new(data))
    }

    /// Skips up to `size` bytes by reading and discarding (`vlc_stream_Read(s, NULL, skip)`).
    /// Returns the number of bytes actually skipped (may be `< size` on EOF).
    fn skip(&mut self, size: usize) -> VlcResult<usize> {
        let mut scratch = [0u8; 4096];
        let mut skipped = 0usize;
        while skipped < size {
            let chunk = (size - skipped).min(scratch.len());
            let n = self.read(&mut scratch[..chunk])?;
            if n == 0 {
                break;
            }
            skipped += n;
        }
        Ok(skipped)
    }

    /// Handles stream control queries (`vlc_stream_vaControl`).
    fn control(&mut self, query: StreamQuery) -> VlcResult<StreamReply<'_>> {
        match query {
            StreamQuery::GetSize => self.get_size().map(StreamReply::Size),
            _ => Err(VlcError::Unsupported(format!("unsupported stream query: {query:?}"))),
        }
    }
}

/// In-memory [`StreamSource`] implementation backed by a byte slice/vector.
#[derive(Debug, Clone)]
pub struct MemoryStream {
    data: Vec<u8>,
    pos: usize,
    can_seek: bool,
}

impl MemoryStream {
    /// Creates a seekable in-memory stream from bytes.
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            can_seek: true,
        }
    }

    /// Creates an in-memory stream with explicit seek capability.
    pub fn with_seekable(data: Vec<u8>, can_seek: bool) -> Self {
        Self {
            data,
            pos: 0,
            can_seek,
        }
    }
}

impl StreamSource for MemoryStream {
    fn peek(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let avail = self.data.len().saturating_sub(self.pos);
        let n = avail.min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        Ok(n)
    }

    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        if !self.can_seek {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }
        let target = usize::try_from(offset)
            .map_err(|_| VlcError::InvalidArg("seek offset out of range".into()))?;
        if target > self.data.len() {
            return Err(VlcError::Io("seek past end of stream".into()));
        }
        self.pos = target;
        Ok(())
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let avail = self.data.len().saturating_sub(self.pos);
        let n = avail.min(buf.len());
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }

    fn get_size(&self) -> VlcResult<u64> {
        Ok(self.data.len() as u64)
    }

    fn control(&mut self, query: StreamQuery) -> VlcResult<StreamReply<'_>> {
        match query {
            StreamQuery::GetSize => Ok(StreamReply::Size(self.data.len() as u64)),
            StreamQuery::CanSeek | StreamQuery::CanFastSeek => Ok(StreamReply::Bool(self.can_seek)),
            _ => Err(VlcError::Unsupported(format!("unsupported stream query: {query:?}"))),
        }
    }
}

/// Parses a 10-byte ID3v2 header, returning its metadata and total tag size in bytes.
///
/// Mirrors `SkipID3Tag` in `modules/stream_filter/skiptags.c`.
pub fn parse_id3_header(header: &[u8]) -> Option<Id3Header> {
    if header.len() < ID3_HEADER_SIZE || &header[..3] != b"ID3" {
        return None;
    }

    let version = header[3];
    let revision = header[4];
    let has_footer = (header[5] & 0x10) != 0;
    let payload_size = ((header[6] as u32) << 21)
        .checked_add((header[7] as u32) << 14)?
        .checked_add((header[8] as u32) << 7)?
        .checked_add(header[9] as u32)?;
    let overhead = (ID3_HEADER_SIZE as u32) + if has_footer { ID3_FOOTER_SIZE as u32 } else { 0 };
    let total_size = overhead.checked_add(payload_size)?;

    Some(Id3Header {
        version,
        revision,
        has_footer,
        total_size,
    })
}

/// Parses a 32-byte APEv1/APEv2 header, returning its metadata and total tag size in bytes.
///
/// Mirrors `SkipAPETag` in `modules/stream_filter/skiptags.c`.
pub fn parse_ape_header(header: &[u8]) -> Option<ApeHeader> {
    if header.len() < APE_HEADER_SIZE || &header[..8] != b"APETAGEX" {
        return None;
    }

    let version = u32::from_le_bytes(header[8..12].try_into().ok()?);
    if version != 1000 && version != 2000 {
        return None;
    }

    let mut size = u32::from_le_bytes(header[12..16].try_into().ok()?);
    let flags = u32::from_le_bytes(header[16..20].try_into().ok()?);

    if version >= 2000 {
        if (flags & APE_FLAG_IS_HEADER) == 0 {
            return None;
        }
        if (flags & APE_FLAG_HAS_HEADER) != 0 {
            if size > u32::MAX - (APE_HEADER_SIZE as u32) {
                return None;
            }
            size += APE_HEADER_SIZE as u32;
        }
    }

    Some(ApeHeader {
        version,
        flags,
        total_size: size,
    })
}

/// Peeks an ID3v2 header at the current stream position and returns its total byte length,
/// or `0` if no valid ID3v2 tag is present.
pub fn skip_id3_tag<S: StreamSource>(stream: &mut S) -> u32 {
    let mut peek = [0u8; ID3_HEADER_SIZE];
    match stream.peek(&mut peek) {
        Ok(n) if n >= ID3_HEADER_SIZE => parse_id3_header(&peek).map_or(0, |h| h.total_size),
        _ => 0,
    }
}

/// Peeks an APE header at the current stream position and returns its total byte length,
/// or `0` if no valid APE tag is present.
pub fn skip_ape_tag<S: StreamSource>(stream: &mut S) -> u32 {
    let mut peek = [0u8; APE_HEADER_SIZE];
    match stream.peek(&mut peek) {
        Ok(n) if n >= APE_HEADER_SIZE => parse_ape_header(&peek).map_or(0, |h| h.total_size),
        _ => 0,
    }
}

/// Attempts to skip one tag detected by `skipper`, buffering it into `out_block` if within
/// `MAX_TAGS` and `MAX_TAG_SIZE`.
///
/// Mirrors `SkipTag` in `modules/stream_filter/skiptags.c`.
pub fn skip_tag<S, F>(
    stream: &mut S,
    mut skipper: F,
    out_block: &mut Option<VlcFrame>,
    tags_count: &mut usize,
) -> bool
where
    S: StreamSource,
    F: FnMut(&mut S) -> u32,
{
    let offset = stream.tell();
    let size = skipper(stream) as usize;
    if size == 0 {
        return false;
    }

    if *tags_count < MAX_TAGS && size <= MAX_TAG_SIZE {
        match stream.read_block(size) {
            Ok(block) => {
                if block.data.len() < size {
                    *out_block = None;
                    return false;
                }
                *out_block = Some(block);
                *tags_count += 1;
                return true;
            }
            Err(_) => {
                let _ = stream.seek(offset);
                return false;
            }
        }
    }

    let mut remaining = size;
    while remaining > 0 {
        match stream.skip(remaining) {
            Ok(read) => {
                if read < remaining {
                    // Unexpected EOF.
                    return false;
                }
                remaining -= read;
            }
            Err(_) => {
                let _ = stream.seek(offset);
                return false;
            }
        }
    }

    true
}

/// Internal state mirroring `struct skiptags_sys_t`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SkiptagsSys {
    /// Total byte offset skipped at the start of the underlying stream.
    pub header_skip: u64,
    /// Skipped tag blocks (stored in prepend order matching `p_tags` in `skiptags.c`).
    pub tags: Vec<VlcFrame>,
}

/// APE/ID3 tags-skipping stream filter (`modules/stream_filter/skiptags.c`).
#[derive(Debug)]
pub struct SkiptagsFilter<S: StreamSource> {
    inner: S,
    sys: SkiptagsSys,
}

impl<S: StreamSource> SkiptagsFilter<S> {
    /// Opens the filter on `inner`, skipping all leading ID3v2 and APE tags.
    ///
    /// Returns `Err(VlcError::Generic(_))` if no leading tags were skipped (`offset == 0`),
    /// matching `Open()` returning `VLC_EGENERIC` when there is nothing to do.
    pub fn open(mut inner: S) -> VlcResult<Self> {
        let mut tags: Vec<VlcFrame> = Vec::new();
        let mut tag_block: Option<VlcFrame> = None;
        let mut tags_count: usize = 0;

        while skip_tag(&mut inner, skip_id3_tag, &mut tag_block, &mut tags_count)
            || skip_tag(&mut inner, skip_ape_tag, &mut tag_block, &mut tags_count)
        {
            if let Some(block) = tag_block.take() {
                tags.insert(0, block);
            }
        }

        let offset = inner.tell();
        if offset == 0 {
            return Err(VlcError::Generic("no leading tags to skip".into()));
        }

        Ok(Self {
            inner,
            sys: SkiptagsSys {
                header_skip: offset,
                tags,
            },
        })
    }

    /// Reads payload bytes past the skipped tags (`Read`).
    pub fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        self.inner.read(buf)
    }

    /// Seeks relative to the post-tag stream start (`Seek`).
    pub fn seek(&mut self, offset: u64) -> VlcResult<()> {
        let target = offset
            .checked_add(self.sys.header_skip)
            .ok_or_else(|| VlcError::InvalidArg("seek offset overflow".into()))?;
        self.inner.seek(target)
    }

    /// Returns the current logical offset relative to `header_skip`.
    pub fn tell(&self) -> u64 {
        self.inner.tell().saturating_sub(self.sys.header_skip)
    }

    /// Returns the logical stream size with `header_skip` subtracted (`STREAM_GET_SIZE`).
    pub fn get_size(&self) -> VlcResult<u64> {
        self.inner
            .get_size()
            .map(|size| size.saturating_sub(self.sys.header_skip))
    }

    /// Handles stream control queries (`Control`).
    pub fn control(&mut self, query: StreamQuery) -> VlcResult<StreamReply<'_>> {
        match query {
            StreamQuery::GetTags if !self.sys.tags.is_empty() => Ok(StreamReply::Tags(&self.sys.tags)),
            StreamQuery::GetSize => self.get_size().map(StreamReply::Size),
            other => self.inner.control(other),
        }
    }

    /// Returns the number of leading bytes skipped at open.
    pub fn header_skip(&self) -> u64 {
        self.sys.header_skip
    }

    /// Returns the retained tag blocks.
    pub fn tags(&self) -> &[VlcFrame] {
        &self.sys.tags
    }

    /// Returns a reference to the underlying stream.
    pub fn inner(&self) -> &S {
        &self.inner
    }

    /// Returns a mutable reference to the underlying stream.
    pub fn inner_mut(&mut self) -> &mut S {
        &mut self.inner
    }

    /// Closes the filter and returns the underlying stream (`Close`).
    pub fn close(self) -> S {
        self.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_id3v2_tag(payload_len: usize, footer: bool, fill: u8) -> Vec<u8> {
        assert!(payload_len < (1 << 28));
        let mut tag = Vec::with_capacity(ID3_HEADER_SIZE + payload_len + if footer { ID3_FOOTER_SIZE } else { 0 });
        tag.extend_from_slice(b"ID3");
        tag.push(3); // ID3v2.3
        tag.push(0); // revision 0
        tag.push(if footer { 0x10 } else { 0x00 });
        tag.push(((payload_len >> 21) & 0x7f) as u8);
        tag.push(((payload_len >> 14) & 0x7f) as u8);
        tag.push(((payload_len >> 7) & 0x7f) as u8);
        tag.push((payload_len & 0x7f) as u8);
        tag.resize(tag.len() + payload_len, fill);
        if footer {
            tag.resize(tag.len() + ID3_FOOTER_SIZE, fill);
        }
        tag
    }

    fn make_apev2_tag(body_plus_footer_len: usize, has_header: bool, is_header: bool, fill: u8) -> Vec<u8> {
        let flags = (if is_header { APE_FLAG_IS_HEADER } else { 0 })
            | (if has_header { APE_FLAG_HAS_HEADER } else { 0 });
        let total = body_plus_footer_len + if has_header { APE_HEADER_SIZE } else { 0 };
        let mut tag = vec![fill; total];
        tag[..8].copy_from_slice(b"APETAGEX");
        tag[8..12].copy_from_slice(&2000u32.to_le_bytes());
        tag[12..16].copy_from_slice(&(body_plus_footer_len as u32).to_le_bytes());
        tag[16..20].copy_from_slice(&flags.to_le_bytes());
        tag
    }

    #[test]
    fn skips_chained_id3_and_ape_tags_and_adjusts_io() {
        let mut raw = Vec::new();
        let id3 = make_id3v2_tag(18, true, 0xAA);
        let ape = make_apev2_tag(40, true, true, 0xBB);
        let payload = b"MP3_AUDIO_FRAMES";
        raw.extend_from_slice(&id3);
        raw.extend_from_slice(&ape);
        raw.extend_from_slice(payload);

        let expected_skip = (id3.len() + ape.len()) as u64;
        let mut filter = SkiptagsFilter::open(MemoryStream::new(raw)).expect("tags should be skipped");
        assert_eq!(filter.header_skip(), expected_skip);
        assert_eq!(filter.tell(), 0);
        assert_eq!(filter.get_size().unwrap(), payload.len() as u64);

        match filter.control(StreamQuery::GetSize).unwrap() {
            StreamReply::Size(sz) => assert_eq!(sz, payload.len() as u64),
            other => panic!("unexpected reply: {other:?}"),
        }
        match filter.control(StreamQuery::GetTags).unwrap() {
            StreamReply::Tags(tags) => {
                assert_eq!(tags.len(), 2);
                assert_eq!(tags[0].data, ape);
                assert_eq!(tags[1].data, id3);
            }
            other => panic!("unexpected reply: {other:?}"),
        }

        let mut buf = [0u8; 32];
        let n = filter.read(&mut buf).unwrap();
        assert_eq!(&buf[..n], payload);

        filter.seek(4).unwrap();
        assert_eq!(filter.tell(), 4);
        let mut sub = [0u8; 5];
        let m = filter.read(&mut sub).unwrap();
        assert_eq!(&sub[..m], b"AUDIO");
    }

    #[test]
    fn open_fails_when_no_tags_present() {
        let stream = MemoryStream::new(b"fLaC\x00\x00\x00\x22".to_vec());
        let err = SkiptagsFilter::open(stream).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn large_tag_is_skipped_without_buffering_and_max_tags_capped() {
        // Test > MAX_TAG_SIZE tag is skipped without being stored in `tags`.
        let oversized_id3 = make_id3v2_tag(MAX_TAG_SIZE + 16, false, 0x11);
        let mut raw = oversized_id3.clone();
        raw.extend_from_slice(b"PAYLOAD");

        let mut filter = SkiptagsFilter::open(MemoryStream::new(raw)).expect("oversized tag skipped");
        assert_eq!(filter.header_skip(), oversized_id3.len() as u64);
        assert!(filter.tags().is_empty());
        assert!(matches!(
            filter.control(StreamQuery::GetTags),
            Err(VlcError::Unsupported(_))
        ));

        let mut out = [0u8; 7];
        assert_eq!(filter.read(&mut out).unwrap(), 7);
        assert_eq!(&out, b"PAYLOAD");

        // Test > MAX_TAGS small tags: all skipped, only first MAX_TAGS retained.
        let mut many = Vec::new();
        for i in 0..(MAX_TAGS + 3) {
            many.extend_from_slice(&make_id3v2_tag(4, false, i as u8));
        }
        many.extend_from_slice(b"END");
        let filter_many = SkiptagsFilter::open(MemoryStream::new(many)).expect("all tags skipped");
        assert_eq!(filter_many.tags().len(), MAX_TAGS);
        assert_eq!(filter_many.get_size().unwrap(), 3);
    }

    #[test]
    fn ape_header_validation_and_overflow_guards() {
        // Missing APE_FLAG_IS_HEADER (bit 29) -> rejected.
        let no_hdr_flag = make_apev2_tag(32, true, false, 0);
        assert!(parse_ape_header(&no_hdr_flag).is_none());

        // u32 overflow guard when APE_FLAG_HAS_HEADER is set.
        let mut overflow_ape = vec![0u8; APE_HEADER_SIZE];
        overflow_ape[..8].copy_from_slice(b"APETAGEX");
        overflow_ape[8..12].copy_from_slice(&2000u32.to_le_bytes());
        overflow_ape[12..16].copy_from_slice(&(u32::MAX - 10).to_le_bytes());
        overflow_ape[16..20].copy_from_slice(&(APE_FLAG_IS_HEADER | APE_FLAG_HAS_HEADER).to_le_bytes());
        assert!(parse_ape_header(&overflow_ape).is_none());

        // Seek overflow guard on SkiptagsFilter.
        let mut raw = make_id3v2_tag(4, false, 0x55);
        raw.extend_from_slice(b"DATA");
        let mut filter = SkiptagsFilter::open(MemoryStream::new(raw)).unwrap();
        assert!(matches!(filter.seek(u64::MAX), Err(VlcError::InvalidArg(_))));
    }
}
