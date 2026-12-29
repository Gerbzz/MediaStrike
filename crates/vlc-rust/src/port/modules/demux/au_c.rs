//! Pure-Rust port of `videolan/vlc` `modules/demux/au.c` (`AU demuxer`).
//!
//! Original C module:
//! - Upstream path: `modules/demux/au.c`
//! - Copyright (C) 2001-2007 VLC authors and VideoLAN (Laurent Aimar)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::io::{Cursor, Read, Seek, SeekFrom};

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin ()` in `modules/demux/au.c`.
pub const MODULE_DESCRIPTION: &str = "AU demuxer";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 10;
pub const MODULE_SHORTCUT: &str = "au";
pub const MODULE_FILE_EXTENSION: &str = "au";

/// Magic signature at byte offset 0 of a Sun/NeXT `.au` file.
pub const AU_MAGIC: &[u8; 4] = b".snd";

/// Minimum `.au` header size in bytes (4-byte magic + 20-byte fixed header).
pub const AU_MIN_HEADER_SIZE: u32 = 24;

/// FourCC codec constants matching `vlc_fourcc.h` and `modules/demux/au.c`.
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");

/// Constructs a FourCC matching `VLC_FOURCC('a', 'u', 0, code)`.
pub const fn au_fourcc(code: u8) -> VlcFourcc {
    VlcFourcc::from_bytes([b'a', b'u', 0, code])
}

/// Sun/NeXT `.au` encoding identifier (`enum AuType_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum AuType {
    /// Unknown / unspecified encoding (`AU_UNKNOWN`).
    Unknown = 0,
    /// 8-bit ISDN u-law (`AU_MULAW_8`).
    Mulaw8 = 1,
    /// 8-bit linear PCM (`AU_LINEAR_8`).
    Linear8 = 2,
    /// 16-bit linear PCM (`AU_LINEAR_16`).
    Linear16 = 3,
    /// 24-bit linear PCM (`AU_LINEAR_24`).
    Linear24 = 4,
    /// 32-bit linear PCM (`AU_LINEAR_32`).
    Linear32 = 5,
    /// 32-bit IEEE floating point (`AU_FLOAT`).
    Float = 6,
    /// 64-bit IEEE floating point (`AU_DOUBLE`).
    Double = 7,
    /// 4-bit CCITT G.721 ADPCM (`AU_ADPCM_G721`).
    AdpcmG721 = 23,
    /// CCITT G.722 ADPCM (`AU_ADPCM_G722`).
    AdpcmG722 = 24,
    /// CCITT G.723 3-bit ADPCM (`AU_ADPCM_G723_3`).
    AdpcmG723_3 = 25,
    /// CCITT G.723 5-bit ADPCM (`AU_ADPCM_G723_5`).
    AdpcmG723_5 = 26,
    /// 8-bit ISDN A-law (`AU_ALAW_8`).
    Alaw8 = 27,
}

impl AuType {
    /// Converts a raw big-endian header encoding value into an `AuType`.
    pub const fn from_u32(value: u32) -> Option<Self> {
        match value {
            0 => Some(Self::Unknown),
            1 => Some(Self::Mulaw8),
            2 => Some(Self::Linear8),
            3 => Some(Self::Linear16),
            4 => Some(Self::Linear24),
            5 => Some(Self::Linear32),
            6 => Some(Self::Float),
            7 => Some(Self::Double),
            23 => Some(Self::AdpcmG721),
            24 => Some(Self::AdpcmG722),
            25 => Some(Self::AdpcmG723_3),
            26 => Some(Self::AdpcmG723_5),
            27 => Some(Self::Alaw8),
            _ => None,
        }
    }

    /// Returns the numeric `.au` encoding code.
    pub const fn as_u32(self) -> u32 {
        self as u32
    }
}

/// High-level codec family (`enum AuCat_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum AuCat {
    #[default]
    Unknown = 0,
    Pcm = 1,
    Adpcm = 2,
}

/// Parsed 24-byte Sun/NeXT `.au` header.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AuHeader {
    pub header_size: u32,
    pub data_size: u32,
    pub encoding: u32,
    pub sample_rate: u32,
    pub channels: u32,
}

impl AuHeader {
    /// Parses the 20 header bytes following the 4-byte `.snd` magic signature.
    pub fn parse_after_magic(hdr: &[u8; 20]) -> Self {
        Self {
            header_size: u32::from_be_bytes([hdr[0], hdr[1], hdr[2], hdr[3]]),
            data_size: u32::from_be_bytes([hdr[4], hdr[5], hdr[6], hdr[7]]),
            encoding: u32::from_be_bytes([hdr[8], hdr[9], hdr[10], hdr[11]]),
            sample_rate: u32::from_be_bytes([hdr[12], hdr[13], hdr[14], hdr[15]]),
            channels: u32::from_be_bytes([hdr[16], hdr[17], hdr[18], hdr[19]]),
        }
    }
}

/// Audio elementary stream format derived by `Open` (`es_format_t` subset).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AuAudioFormat {
    pub category: AuCat,
    pub es_category: EsCategory,
    pub id: i32,
    pub codec: VlcFourcc,
    pub rate: u32,
    pub channels: u32,
    pub bits_per_sample: u32,
    pub block_align: u32,
    pub bitrate: u64,
}

/// Internal demuxer state mirroring `demux_sys_t` in `modules/demux/au.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AuDemuxSys {
    pub fmt: AuAudioFormat,
    pub time: VlcTick,
    pub frame_size: usize,
    pub frame_length: VlcTick,
    pub header_size: u32,
}

/// Demuxer step status (`VLC_DEMUXER_SUCCESS` / `VLC_DEMUXER_EOF`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
}

/// Output emitted by a single `Demux` step.
#[derive(Debug, Clone, PartialEq)]
pub struct DemuxStep {
    pub status: DemuxStatus,
    pub pcr: VlcTick,
    pub frame: Option<VlcFrame>,
}

/// Control queries handled via `demux_vaControlHelper` in `Control`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlQuery {
    CanSeek,
    GetLength,
    GetTime,
    GetPosition,
    SetPosition(f64),
    SetTime(VlcTick),
    GetNormalTime,
}

/// Control query responses.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlResponse {
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
    Ack,
}

/// Stream abstraction mirroring VLC's `stream_t` operations used by `au.c`.
pub trait AuStream {
    /// Peeks up to `buf.len()` bytes without advancing the stream position.
    fn peek(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    /// Reads up to `buf.len()` bytes, returning the number of bytes read (`0` on EOF).
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    /// Skips exactly `len` bytes forward, returning `Err` if EOF or I/O failure occurs first.
    fn skip_exact(&mut self, len: usize) -> VlcResult<()>;
    /// Current byte offset from start of stream.
    fn tell(&mut self) -> VlcResult<u64>;
    /// Total stream byte size, if known.
    fn size(&mut self) -> VlcResult<Option<u64>>;
    /// Whether the underlying stream supports seeking.
    fn can_seek(&self) -> bool;
    /// Seeks to an absolute byte offset from the start of stream.
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
}

/// Seekable `AuStream` adapter over any `std::io::Read + std::io::Seek`.
#[derive(Debug)]
pub struct IoAuStream<R> {
    inner: R,
    seekable: bool,
    known_size: Option<u64>,
}

impl<R: Read + Seek> IoAuStream<R> {
    /// Wraps a `Read + Seek` stream. Probes total stream size on construction.
    pub fn new(mut inner: R, seekable: bool) -> VlcResult<Self> {
        let cur = inner
            .stream_position()
            .map_err(|e| VlcError::Io(e.to_string()))?;
        let end = inner
            .seek(SeekFrom::End(0))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        inner
            .seek(SeekFrom::Start(cur))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(Self {
            inner,
            seekable,
            known_size: Some(end),
        })
    }

    /// Returns a reference to the wrapped reader.
    pub fn inner(&self) -> &R {
        &self.inner
    }

    /// Consumes the adapter and returns the wrapped reader.
    pub fn into_inner(self) -> R {
        self.inner
    }
}

impl<R: Read + Seek> AuStream for IoAuStream<R> {
    fn peek(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let pos = self
            .inner
            .stream_position()
            .map_err(|e| VlcError::Io(e.to_string()))?;
        let n = read_up_to(&mut self.inner, buf)?;
        self.inner
            .seek(SeekFrom::Start(pos))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(n)
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        read_up_to(&mut self.inner, buf)
    }

    fn skip_exact(&mut self, mut len: usize) -> VlcResult<()> {
        let mut scratch = [0u8; 256];
        while len > 0 {
            let chunk = len.min(scratch.len());
            let n = self
                .inner
                .read(&mut scratch[..chunk])
                .map_err(|e| VlcError::Io(e.to_string()))?;
            if n == 0 {
                return Err(VlcError::Eof);
            }
            len -= n;
        }
        Ok(())
    }

    fn tell(&mut self) -> VlcResult<u64> {
        self.inner
            .stream_position()
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn size(&mut self) -> VlcResult<Option<u64>> {
        Ok(self.known_size)
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }
        self.inner
            .seek(SeekFrom::Start(pos))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(())
    }
}

/// Convenience in-memory `AuStream` backed by a byte slice.
pub type SliceAuStream<'a> = IoAuStream<Cursor<&'a [u8]>>;

impl<'a> SliceAuStream<'a> {
    /// Creates a seekable in-memory stream over `bytes`.
    pub fn from_slice(bytes: &'a [u8]) -> Self {
        Self {
            inner: Cursor::new(bytes),
            seekable: true,
            known_size: Some(bytes.len() as u64),
        }
    }
}

fn read_up_to<R: Read>(reader: &mut R, buf: &mut [u8]) -> VlcResult<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        match reader.read(&mut buf[filled..]) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(ref e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(VlcError::Io(e.to_string())),
        }
    }
    Ok(filled)
}

/// Computes `CLOCK_FREQ * samples / samp_rate` matching `vlc_tick_from_samples` in `vlc_tick.h`.
pub fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128 * samples as i128) / samp_rate as i128) as VlcTick
}

/// Computes `samples_from_vlc_tick` (`t * samp_rate / CLOCK_FREQ`) matching `vlc_tick.h`.
pub fn samples_from_vlc_tick(t: VlcTick, samp_rate: u32) -> i64 {
    ((t as i128 * samp_rate as i128) / CLOCK_FREQ as i128) as i64
}

/// Maps a parsed `AuHeader` to its `AuAudioFormat`, checking codec support and sample rate.
pub fn resolve_au_format(hdr: &AuHeader) -> VlcResult<AuAudioFormat> {
    let (codec, bits_per_sample, bytes_per_sample, cat) = match AuType::from_u32(hdr.encoding) {
        Some(AuType::Alaw8) => (VLC_CODEC_ALAW, 8, 1u32, AuCat::Pcm),
        Some(AuType::Mulaw8) => (VLC_CODEC_MULAW, 8, 1u32, AuCat::Pcm),
        Some(AuType::Linear8) => (VLC_CODEC_S8, 8, 1u32, AuCat::Pcm),
        Some(AuType::Linear16) => (VLC_CODEC_S16B, 16, 2u32, AuCat::Pcm),
        Some(AuType::Linear24) => (VLC_CODEC_S24B, 24, 3u32, AuCat::Pcm),
        Some(AuType::Linear32) => (VLC_CODEC_S32B, 32, 4u32, AuCat::Pcm),
        Some(AuType::Float) => (au_fourcc(AuType::Float.as_u32() as u8), 32, 4u32, AuCat::Pcm),
        Some(AuType::Double) => (au_fourcc(AuType::Double.as_u32() as u8), 64, 8u32, AuCat::Pcm),
        Some(AuType::AdpcmG721) => (au_fourcc(AuType::AdpcmG721.as_u32() as u8), 0, 0u32, AuCat::Adpcm),
        Some(AuType::AdpcmG722) => (au_fourcc(AuType::AdpcmG722.as_u32() as u8), 0, 0u32, AuCat::Adpcm),
        Some(AuType::AdpcmG723_3) => (au_fourcc(AuType::AdpcmG723_3.as_u32() as u8), 0, 0u32, AuCat::Adpcm),
        Some(AuType::AdpcmG723_5) => (au_fourcc(AuType::AdpcmG723_5.as_u32() as u8), 0, 0u32, AuCat::Adpcm),
        Some(AuType::Unknown) | None => (VlcFourcc::default(), 0, 0u32, AuCat::Unknown),
    };

    let block_align = bytes_per_sample
        .checked_mul(hdr.channels)
        .ok_or_else(|| VlcError::InvalidArg("channel count overflow".into()))?;
    let bitrate = (hdr.sample_rate as u64)
        .checked_mul(hdr.channels as u64)
        .and_then(|v| v.checked_mul(bits_per_sample as u64))
        .ok_or_else(|| VlcError::InvalidArg("bitrate overflow".into()))?;

    if cat == AuCat::Unknown || cat == AuCat::Adpcm {
        return Err(VlcError::Unsupported(format!(
            "unsupported codec/type (encoding=0x{:x})",
            hdr.encoding
        )));
    }

    if hdr.sample_rate == 0 {
        return Err(VlcError::InvalidArg("invalid samplerate: 0".into()));
    }

    Ok(AuAudioFormat {
        category: cat,
        es_category: EsCategory::Audio,
        id: 0,
        codec,
        rate: hdr.sample_rate,
        channels: hdr.channels,
        bits_per_sample,
        block_align,
        bitrate,
    })
}

/// Sun/NeXT `.au` demuxer porting `Open`, `Demux`, and `Control` from `modules/demux/au.c`.
#[derive(Debug)]
pub struct AuDemuxer<S> {
    stream: S,
    sys: AuDemuxSys,
}

impl<S: AuStream> AuDemuxer<S> {
    /// Opens and validates an `.au` stream (ports `Open()` in `modules/demux/au.c`).
    pub fn open(mut stream: S) -> VlcResult<Self> {
        let mut magic = [0u8; 4];
        if stream.peek(&mut magic)? < 4 {
            return Err(VlcError::Generic("cannot peek AU signature".into()));
        }
        if &magic != AU_MAGIC {
            return Err(VlcError::Generic("invalid AU signature".into()));
        }

        // Skip signature
        stream.skip_exact(4)?;

        // Read 20-byte fixed header
        let mut hdr_bytes = [0u8; 20];
        if stream.read(&mut hdr_bytes)? < 20 {
            return Err(VlcError::Generic("cannot read AU header".into()));
        }

        let hdr = AuHeader::parse_after_magic(&hdr_bytes);
        if hdr.header_size < AU_MIN_HEADER_SIZE {
            return Err(VlcError::Generic("invalid file: header size < 24".into()));
        }

        // Skip extra header data (e.g. annotation string)
        if hdr.header_size > AU_MIN_HEADER_SIZE {
            let skip = (hdr.header_size - AU_MIN_HEADER_SIZE) as usize;
            stream.skip_exact(skip)?;
        }

        let fmt = resolve_au_format(&hdr)?;

        // Calculate 50ms frame size/time
        let samples = (fmt.rate / 20).max(1);
        let bytes_per_sample = (fmt.bits_per_sample + 7) / 8;
        let mut frame_size = (samples as u64)
            .checked_mul(fmt.channels as u64)
            .and_then(|v| v.checked_mul(bytes_per_sample as u64))
            .ok_or_else(|| VlcError::InvalidArg("frame size overflow".into()))?;

        if fmt.block_align > 0 {
            let align = fmt.block_align as u64;
            let rem = frame_size % align;
            if rem != 0 {
                frame_size = frame_size
                    .checked_add(align - rem)
                    .ok_or_else(|| VlcError::InvalidArg("aligned frame size overflow".into()))?;
            }
        }

        let frame_size = usize::try_from(frame_size)
            .map_err(|_| VlcError::InvalidArg("frame size exceeds usize".into()))?;
        let frame_length = vlc_tick_from_samples(samples as i64, fmt.rate);

        let sys = AuDemuxSys {
            fmt,
            time: 0,
            frame_size,
            frame_length,
            header_size: hdr.header_size,
        };

        Ok(Self { stream, sys })
    }

    /// Returns an immutable reference to `demux_sys_t`.
    pub fn sys(&self) -> &AuDemuxSys {
        &self.sys
    }

    /// Returns the resolved audio elementary stream format.
    pub fn format(&self) -> &AuAudioFormat {
        &self.sys.fmt
    }

    /// Reads the next audio block and updates PCR/PTS/DTS (ports `Demux()` in `modules/demux/au.c`).
    pub fn demux(&mut self) -> VlcResult<DemuxStep> {
        let pcr = VLC_TICK_0 + self.sys.time;
        if self.sys.frame_size == 0 {
            return Ok(DemuxStep {
                status: DemuxStatus::Eof,
                pcr,
                frame: None,
            });
        }

        let mut buf = vec![0u8; self.sys.frame_size];
        let n = self.stream.read(&mut buf)?;
        if n == 0 {
            return Ok(DemuxStep {
                status: DemuxStatus::Eof,
                pcr,
                frame: None,
            });
        }
        buf.truncate(n);

        let mut frame = VlcFrame::new(buf);
        frame.dts = pcr;
        frame.pts = pcr;

        self.sys.time += self.sys.frame_length;

        Ok(DemuxStep {
            status: DemuxStatus::Success,
            pcr,
            frame: Some(frame),
        })
    }

    /// Dispatches demux control queries (ports `Control()` + `demux_vaControlHelper()`).
    pub fn control(&mut self, query: DemuxControlQuery) -> VlcResult<DemuxControlResponse> {
        let start = self.sys.header_size as i64;
        let end = match self.stream.size()? {
            Some(sz) => i64::try_from(sz).unwrap_or(i64::MAX),
            None => -1,
        };
        let bitrate = self.sys.fmt.bitrate.min(u32::MAX as u64) as u32;
        let bitrate_i64 = self.sys.fmt.bitrate as i64;
        let align = if self.sys.fmt.block_align == 0 {
            1i64
        } else {
            self.sys.fmt.block_align as i64
        };
        let tell = i64::try_from(self.stream.tell()?).unwrap_or(i64::MAX);

        match query {
            DemuxControlQuery::CanSeek => {
                let cant = (bitrate_i64 <= 0 && start >= end) || !self.stream.can_seek();
                Ok(DemuxControlResponse::Bool(!cant))
            }
            DemuxControlQuery::GetLength => {
                if bitrate > 0 && end > start {
                    let bits = (end - start).saturating_mul(8);
                    Ok(DemuxControlResponse::Tick(vlc_tick_from_samples(bits, bitrate)))
                } else {
                    Err(VlcError::Generic("cannot compute AU length".into()))
                }
            }
            DemuxControlQuery::GetTime => {
                if bitrate > 0 && tell >= start {
                    let bits = (tell - start).saturating_mul(8);
                    Ok(DemuxControlResponse::Tick(vlc_tick_from_samples(bits, bitrate)))
                } else {
                    Err(VlcError::Generic("cannot compute AU time".into()))
                }
            }
            DemuxControlQuery::GetPosition => {
                if start < end {
                    let pos = (tell - start) as f64 / (end - start) as f64;
                    Ok(DemuxControlResponse::Position(pos))
                } else {
                    Err(VlcError::Generic("cannot compute AU position".into()))
                }
            }
            DemuxControlQuery::SetPosition(f) => {
                if start < end && (0.0..=1.0).contains(&f) {
                    let block = ((f * (end - start) as f64) as i64) / align;
                    let target = (start + block * align) as u64;
                    self.stream.seek(target)?;
                    Ok(DemuxControlResponse::Ack)
                } else {
                    Err(VlcError::Generic("invalid seek position".into()))
                }
            }
            DemuxControlQuery::SetTime(t) => {
                if bitrate > 0 && t >= 0 {
                    let block = samples_from_vlc_tick(t, bitrate) / (8 * align);
                    let target = (start + block * align) as u64;
                    self.stream.seek(target)?;
                    Ok(DemuxControlResponse::Ack)
                } else {
                    Err(VlcError::Generic("invalid seek time".into()))
                }
            }
            DemuxControlQuery::GetNormalTime => {
                Err(VlcError::Generic("DEMUX_GET_NORMAL_TIME unsupported".into()))
            }
        }
    }

    /// Consumes the demuxer and returns the underlying stream.
    pub fn into_stream(self) -> S {
        self.stream
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_au_bytes(
        header_size: u32,
        data_size: u32,
        encoding: u32,
        sample_rate: u32,
        channels: u32,
        extra_header: &[u8],
        payload: &[u8],
    ) -> Vec<u8> {
        let mut out = Vec::with_capacity(header_size as usize + payload.len());
        out.extend_from_slice(AU_MAGIC);
        out.extend_from_slice(&header_size.to_be_bytes());
        out.extend_from_slice(&data_size.to_be_bytes());
        out.extend_from_slice(&encoding.to_be_bytes());
        out.extend_from_slice(&sample_rate.to_be_bytes());
        out.extend_from_slice(&channels.to_be_bytes());
        out.extend_from_slice(extra_header);
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn open_and_demux_pcm16_stereo() {
        // 8000 Hz stereo 16-bit PCM: 50ms = 400 samples, block_align = 4, frame_size = 1600 bytes.
        let payload = vec![0xAAu8; 2000];
        let extra = b"test";
        let bytes = build_au_bytes(
            28,
            2000,
            AuType::Linear16.as_u32(),
            8000,
            2,
            extra,
            &payload,
        );
        let stream = SliceAuStream::from_slice(&bytes);
        let mut demuxer = AuDemuxer::open(stream).expect("valid AU stream should open");

        assert_eq!(demuxer.format().codec, VLC_CODEC_S16B);
        assert_eq!(demuxer.format().bits_per_sample, 16);
        assert_eq!(demuxer.format().block_align, 4);
        assert_eq!(demuxer.format().bitrate, 256_000);
        assert_eq!(demuxer.sys().frame_size, 1600);
        assert_eq!(demuxer.sys().frame_length, 50_000);

        let step1 = demuxer.demux().expect("first demux step");
        assert_eq!(step1.status, DemuxStatus::Success);
        let f1 = step1.frame.expect("first frame present");
        assert_eq!(f1.data.len(), 1600);
        assert_eq!(f1.pts, VLC_TICK_0);
        assert_eq!(f1.dts, VLC_TICK_0);

        let step2 = demuxer.demux().expect("second demux step");
        assert_eq!(step2.status, DemuxStatus::Success);
        let f2 = step2.frame.expect("second frame present");
        assert_eq!(f2.data.len(), 400);
        assert_eq!(f2.pts, VLC_TICK_0 + 50_000);

        let step3 = demuxer.demux().expect("EOF demux step");
        assert_eq!(step3.status, DemuxStatus::Eof);
        assert!(step3.frame.is_none());
    }

    #[test]
    fn reject_invalid_headers_and_adpcm() {
        let bad_magic = b"RIFF\x00\x00\x00\x18\x00\x00\x00\x00\x00\x00\x00\x03\x00\x00\x1f\x40\x00\x00\x00\x01";
        assert!(AuDemuxer::open(SliceAuStream::from_slice(bad_magic)).is_err());

        let small_hdr = build_au_bytes(20, 0, AuType::Linear8.as_u32(), 8000, 1, &[], &[]);
        assert!(AuDemuxer::open(SliceAuStream::from_slice(&small_hdr)).is_err());

        let zero_rate = build_au_bytes(24, 0, AuType::Mulaw8.as_u32(), 0, 1, &[], &[]);
        assert!(AuDemuxer::open(SliceAuStream::from_slice(&zero_rate)).is_err());

        let adpcm = build_au_bytes(24, 0, AuType::AdpcmG721.as_u32(), 8000, 1, &[], &[]);
        assert!(matches!(
            AuDemuxer::open(SliceAuStream::from_slice(&adpcm)),
            Err(VlcError::Unsupported(_))
        ));
    }

    #[test]
    fn control_length_position_and_seek() {
        // 8000 Hz mono 8-bit u-law => 64_000 bps => 8000 bytes/sec. 8000 bytes payload = 1.0s.
        let payload = vec![0x55u8; 8000];
        let bytes = build_au_bytes(24, 8000, AuType::Mulaw8.as_u32(), 8000, 1, &[], &payload);
        let mut demuxer = AuDemuxer::open(SliceAuStream::from_slice(&bytes)).unwrap();

        assert_eq!(
            demuxer.control(DemuxControlQuery::CanSeek).unwrap(),
            DemuxControlResponse::Bool(true)
        );
        assert_eq!(
            demuxer.control(DemuxControlQuery::GetLength).unwrap(),
            DemuxControlResponse::Tick(CLOCK_FREQ)
        );
        assert_eq!(
            demuxer.control(DemuxControlQuery::SetPosition(0.5)).unwrap(),
            DemuxControlResponse::Ack
        );
        assert_eq!(
            demuxer.control(DemuxControlQuery::GetTime).unwrap(),
            DemuxControlResponse::Tick(CLOCK_FREQ / 2)
        );
    }

    #[test]
    fn float_and_double_fourccs_match_upstream() {
        let f32_hdr = AuHeader {
            header_size: 24,
            data_size: 0,
            encoding: AuType::Float.as_u32(),
            sample_rate: 44_100,
            channels: 2,
        };
        let f32_fmt = resolve_au_format(&f32_hdr).unwrap();
        assert_eq!(f32_fmt.codec, au_fourcc(6));
        assert_eq!(f32_fmt.bits_per_sample, 32);
        assert_eq!(f32_fmt.block_align, 8);

        let f64_hdr = AuHeader {
            header_size: 24,
            data_size: 0,
            encoding: AuType::Double.as_u32(),
            sample_rate: 48_000,
            channels: 1,
        };
        let f64_fmt = resolve_au_format(&f64_hdr).unwrap();
        assert_eq!(f64_fmt.codec, au_fourcc(7));
        assert_eq!(f64_fmt.bits_per_sample, 64);
        assert_eq!(f64_fmt.block_align, 8);
    }
}
