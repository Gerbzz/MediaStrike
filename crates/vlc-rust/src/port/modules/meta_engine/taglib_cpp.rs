//! Pure-Rust port of `videolan/vlc` `modules/meta_engine/taglib.cpp`
//! (and accompanying `modules/meta_engine/ID3Pictures.h` cover-art score table).
//!
//! Copyright (C) 2003-2016 VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later), matching upstream `videolan/vlc` provenance.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::sync::{Mutex, OnceLock};

use crate::prelude::*;

/// Module capability string for metadata reader submodule.
pub const META_READER_CAPABILITY: &str = "meta reader";
/// Module capability priority for metadata reader submodule.
pub const META_READER_PRIORITY: i32 = 1000;
/// Module capability string for metadata writer submodule.
pub const META_WRITER_CAPABILITY: &str = "meta writer";
/// Module capability priority for metadata writer submodule.
pub const META_WRITER_PRIORITY: i32 = 50;

/// Maximum identifier payload stored from a MusicBrainz ID3v2 `UFID` frame
/// (`64`-byte C buffer minus trailing `'\0'`).
pub const MAX_ID3V2_UFID_LEN: usize = 63;

/// Maximum embedded artwork file size (`10 MiB`) accepted by `write_meta_to_id3v2`.
pub const MAX_ARTWORK_FILE_SIZE: usize = 10_485_760;

/// Fallback chunk size (`16 KiB`) when `VlcIoStream::read_block` is asked for
/// more than `u32::MAX` bytes.
pub const STREAM_READ_FALLBACK_CHUNK: usize = 1 << 14;

/// URI schemes supported by `is_scheme_compatible`.
pub const COMPATIBLE_SCHEMES: [&str; 2] = ["file", "smb"];

/// MusicBrainz Album ID extra metadata key (`VLC_META_EXTRA_MB_ALBUMID`).
pub const VLC_META_EXTRA_MB_ALBUMID: &str = "MusicBrainz Album Id";

/// Standard `VlcMeta` field keys matching `vlc_meta_type_t`.
pub const META_TITLE: &str = "Title";
pub const META_ARTIST: &str = "Artist";
pub const META_GENRE: &str = "Genre";
pub const META_COPYRIGHT: &str = "Copyright";
pub const META_ALBUM: &str = "Album";
pub const META_TRACK_NUMBER: &str = "TrackNumber";
pub const META_DESCRIPTION: &str = "Description";
pub const META_RATING: &str = "Rating";
pub const META_DATE: &str = "Date";
pub const META_LANGUAGE: &str = "Language";
pub const META_PUBLISHER: &str = "Publisher";
pub const META_ENCODED_BY: &str = "EncodedBy";
pub const META_ARTWORK_URL: &str = "ArtworkURL";
pub const META_TRACK_ID: &str = "TrackID";
pub const META_TRACK_TOTAL: &str = "TrackTotal";
pub const META_ALBUM_ARTIST: &str = "AlbumArtist";
pub const META_DISC_NUMBER: &str = "DiscNumber";
pub const META_DISC_TOTAL: &str = "DiscTotal";
pub const META_COMPILATION: &str = "Compilation";

/// ID3v2 picture types (`ID3_PICTURE_*` from `ID3Pictures.h`, ID3v2.4.0 APIC).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Id3PictureType {
    Other = 0x00,
    FileIcon = 0x01,
    OtherFileIcon = 0x02,
    FrontCover = 0x03,
    BackCover = 0x04,
    LeafletPage = 0x05,
    Media = 0x06,
    LeadArtist = 0x07,
    Artist = 0x08,
    Conductor = 0x09,
    Band = 0x0A,
    Composer = 0x0B,
    Lyricist = 0x0C,
    RecordingLocation = 0x0D,
    DuringRecording = 0x0E,
    DuringPerformance = 0x0F,
    MovieScreenCapture = 0x10,
    ColoredFish = 0x11,
    Illustration = 0x12,
    BandLogo = 0x13,
    PublisherLogo = 0x14,
}

/// Number of defined ID3 picture types (`ID3_PICTURE_COUNT`).
pub const ID3_PICTURE_COUNT: usize = 21;

/// Cover preference scoring table (`ID3v2_cover_scores` from `ID3Pictures.h`).
pub const ID3V2_COVER_SCORES: [u8; ID3_PICTURE_COUNT] = [
    0,  // ID3_PICTURE_OTHER
    1,  // ID3_PICTURE_FILE_ICON
    4,  // ID3_PICTURE_OTHER_FILE_ICON
    20, // ID3_PICTURE_FRONT_COVER
    19, // ID3_PICTURE_BACK_COVER
    13, // ID3_PICTURE_LEAFLET_PAGE
    18, // ID3_PICTURE_MEDIA
    17, // ID3_PICTURE_LEAD_ARTIST
    16, // ID3_PICTURE_ARTIST
    14, // ID3_PICTURE_CONDUCTOR
    15, // ID3_PICTURE_BAND
    9,  // ID3_PICTURE_COMPOSER
    8,  // ID3_PICTURE_LYRICIST
    7,  // ID3_PICTURE_RECORDING_LOCATION
    10, // ID3_PICTURE_DURING_RECORDING
    11, // ID3_PICTURE_DURING_PERFORMANCE
    6,  // ID3_PICTURE_MOVIE_SCREEN_CAPTURE
    1,  // ID3_PICTURE_COLORED_FISH
    12, // ID3_PICTURE_ILLUSTRATION
    3,  // ID3_PICTURE_BAND_LOGO
    2,  // ID3_PICTURE_PUBLISHER_LOGO
];

/// Returns the cover-art preference score for an ID3v2 / FLAC picture type.
pub const fn picture_cover_score(picture_type: u32) -> u8 {
    let idx = picture_type as usize;
    if idx >= ID3V2_COVER_SCORES.len() {
        0
    } else {
        ID3V2_COVER_SCORES[idx]
    }
}

/// Global mutex mirroring `vlc::threads::mutex taglib_lock` and extension registration state.
static TAGLIB_LOCK: OnceLock<Mutex<TaglibGlobalState>> = OnceLock::new();

#[derive(Debug, Default)]
struct TaglibGlobalState {
    extensions_registered: bool,
    registered_resolvers: Vec<ExtResolver>,
}

fn taglib_lock() -> &'static Mutex<TaglibGlobalState> {
    TAGLIB_LOCK.get_or_init(|| Mutex::new(TaglibGlobalState::default()))
}

/// Extension-based file resolver mirroring `VLCTagLib::ExtResolver`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExtResolver {
    ext_upper: String,
    target_kind: ResolvedFileKind,
}

/// Target TagLib file kind produced by `ExtResolver`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ResolvedFileKind {
    Mpeg,
}

impl ExtResolver {
    /// Creates a new case-insensitive extension resolver (e.g. `".aac"`).
    pub fn new(ext: &str, target_kind: ResolvedFileKind) -> Self {
        Self {
            ext_upper: ext.to_ascii_uppercase(),
            target_kind,
        }
    }

    /// Returns the uppercased extension pattern.
    pub fn extension(&self) -> &str {
        &self.ext_upper
    }

    /// Matches a file path or stream name against this resolver (`namesize > ext.len()`).
    pub fn matches(&self, file_name: &str) -> Option<ResolvedFileKind> {
        if self.ext_upper.is_empty() || file_name.len() <= self.ext_upper.len() {
            return None;
        }
        let start = file_name.len() - self.ext_upper.len();
        if !file_name.is_char_boundary(start) {
            return None;
        }
        if file_name[start..].eq_ignore_ascii_case(&self.ext_upper) {
            Some(self.target_kind)
        } else {
            None
        }
    }
}

/// Seek origin mirroring `TagLib::IOStream::Position`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum SeekPosition {
    Beginning,
    Current,
    End,
}

/// Abstract read/seek stream backing `VlcIoStream` (mirrors `stream_t`).
pub trait VlcStreamSource {
    fn url(&self) -> &str;
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn seek(&mut self, offset: u64) -> VlcResult<()>;
    fn size(&self) -> Option<u64>;
}

/// In-memory `VlcStreamSource` implementation over `std::io::Cursor<Vec<u8>>`.
#[derive(Debug, Clone)]
pub struct MemoryStreamSource {
    url: String,
    data: Vec<u8>,
    pos: usize,
    known_size: bool,
}

impl MemoryStreamSource {
    pub fn new(url: impl Into<String>, data: Vec<u8>) -> Self {
        Self {
            url: url.into(),
            data,
            pos: 0,
            known_size: true,
        }
    }

    pub fn with_unknown_size(mut self) -> Self {
        self.known_size = false;
        self
    }
}

impl VlcStreamSource for MemoryStreamSource {
    fn url(&self) -> &str {
        &self.url
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        if self.pos >= self.data.len() {
            return Ok(0);
        }
        let n = buf.len().min(self.data.len() - self.pos);
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        let off = usize::try_from(offset)
            .map_err(|_| VlcError::InvalidArg("seek offset overflow".into()))?;
        if off > self.data.len() {
            return Err(VlcError::Io("seek past end of stream".into()));
        }
        self.pos = off;
        Ok(())
    }

    fn size(&self) -> Option<u64> {
        if self.known_size {
            Some(self.data.len() as u64)
        } else {
            None
        }
    }
}

/// Adapter implementing `Read + Seek` on a generic `R: Read + Seek` stream.
#[derive(Debug)]
pub struct StdStreamSource<R> {
    url: String,
    inner: R,
    total_size: Option<u64>,
}

impl<R: Read + Seek> StdStreamSource<R> {
    pub fn new(url: impl Into<String>, mut inner: R) -> Self {
        let total_size = Self::probe_size(&mut inner);
        Self {
            url: url.into(),
            inner,
            total_size,
        }
    }

    fn probe_size(inner: &mut R) -> Option<u64> {
        let cur = inner.stream_position().ok()?;
        let end = inner.seek(SeekFrom::End(0)).ok()?;
        let _ = inner.seek(SeekFrom::Start(cur));
        Some(end)
    }
}

impl<R: Read + Seek> VlcStreamSource for StdStreamSource<R> {
    fn url(&self) -> &str {
        &self.url
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        self.inner
            .read(buf)
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        self.inner
            .seek(SeekFrom::Start(offset))
            .map(|_| ())
            .map_err(|e| VlcError::Io(e.to_string()))
    }

    fn size(&self) -> Option<u64> {
        self.total_size
    }
}

/// Read-only stream adapter mirroring `VlcIostream : public TagLib::IOStream`.
#[derive(Debug)]
pub struct VlcIoStream<S: VlcStreamSource> {
    stream: S,
    previous_pos: i64,
    borked: bool,
}

impl<S: VlcStreamSource> VlcIoStream<S> {
    pub fn new(stream: S) -> Self {
        Self {
            stream,
            previous_pos: 0,
            borked: false,
        }
    }

    pub fn name(&self) -> &str {
        self.stream.url()
    }

    pub fn read_block(&mut self, mut length: usize) -> Vec<u8> {
        if length > u32::MAX as usize {
            // ByteVector cannot hold more than unsigned int size; read 16 KiB so EOF is not falsely signaled.
            length = STREAM_READ_FALLBACK_CHUNK;
        }
        if self.borked {
            return Vec::new();
        }
        let mut res = vec![0u8; length];
        match self.stream.read(&mut res) {
            Ok(n) => {
                if n != length {
                    res.truncate(n);
                }
                self.previous_pos = self.previous_pos.saturating_add(n as i64);
                res
            }
            Err(_) => Vec::new(),
        }
    }

    pub fn write_block(&mut self, _data: &[u8]) {
        // Read-only for now, matching upstream VlcIostream::writeBlock.
    }

    pub fn insert(&mut self, _data: &[u8], _start: u64, _replace: usize) {}

    pub fn remove_block(&mut self, _start: u64, _len: usize) {}

    pub const fn read_only(&self) -> bool {
        true
    }

    pub const fn is_open(&self) -> bool {
        true
    }

    pub fn seek(&mut self, offset: i64, p: SeekPosition) {
        let base: i128 = match p {
            SeekPosition::Beginning => 0,
            SeekPosition::Current => self.previous_pos as i128,
            SeekPosition::End => {
                let len = self.length();
                if len > -1 {
                    len as i128
                } else {
                    self.borked = true;
                    return;
                }
            }
        };

        let target = base + offset as i128;
        if target < 0 || target > u64::MAX as i128 {
            self.borked = true;
            return;
        }
        let target_u64 = target as u64;
        self.borked = self.stream.seek(target_u64).is_err();
        if !self.borked {
            self.previous_pos = target.min(i64::MAX as i128) as i64;
        }
    }

    pub fn clear(&mut self) {}

    pub const fn tell(&self) -> i64 {
        self.previous_pos
    }

    pub fn length(&self) -> i64 {
        match self.stream.size() {
            Some(sz) => i64::try_from(sz).unwrap_or(-1),
            None => -1,
        }
    }

    pub fn truncate(&mut self, _length: i64) {}

    pub const fn is_borked(&self) -> bool {
        self.borked
    }
}

/// Embedded attachment extracted by metadata readers (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Demuxer metadata output (`demux_meta_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct DemuxMeta {
    pub meta: Option<VlcMeta>,
    pub attachments: Vec<InputAttachment>,
}

/// Input item metadata snapshot used when writing tags (`input_item_t` / `meta_export_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct InputItemMeta {
    pub uri: String,
    pub name: String,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub description: Option<String>,
    pub genre: Option<String>,
    pub date: Option<String>,
    pub track_num: Option<String>,
    pub track_total: Option<String>,
    pub copyright: Option<String>,
    pub language: Option<String>,
    pub publisher: Option<String>,
    pub encoded_by: Option<String>,
    pub rating: Option<String>,
    pub track_id: Option<String>,
    pub artwork_url: Option<String>,
}

impl InputItemMeta {
    /// Mirrors `input_item_GetTitleFbName`: returns `title` if present, else `name` if non-empty.
    pub fn title_fb_name(&self) -> Option<&str> {
        if let Some(t) = self.title.as_deref() {
            return Some(t);
        }
        if self.name.is_empty() {
            None
        } else {
            Some(self.name.as_str())
        }
    }
}

/// Common basic tag fields (`TagLib::Tag`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct BasicTag {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub comment: String,
    pub genre: String,
    pub year: u32,
    pub track: u32,
}

impl BasicTag {
    pub fn is_empty(&self) -> bool {
        self.title.is_empty()
            && self.artist.is_empty()
            && self.album.is_empty()
            && self.comment.is_empty()
            && self.genre.is_empty()
            && self.year == 0
            && self.track == 0
    }
}

/// APE tag item type (`TagLib::APE::Item::ItemTypes`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ApeItemType {
    Text,
    Binary,
    Locator,
}

/// Single APE tag entry (`TagLib::APE::Item`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ApeItem {
    pub item_type: ApeItemType,
    pub text: String,
    pub binary: Vec<u8>,
}

impl ApeItem {
    pub fn text(value: impl Into<String>) -> Self {
        Self {
            item_type: ApeItemType::Text,
            text: value.into(),
            binary: Vec::new(),
        }
    }

    pub fn binary(data: Vec<u8>) -> Self {
        Self {
            item_type: ApeItemType::Binary,
            text: String::new(),
            binary: data,
        }
    }

    pub fn is_empty(&self) -> bool {
        match self.item_type {
            ApeItemType::Text | ApeItemType::Locator => self.text.is_empty(),
            ApeItemType::Binary => self.binary.is_empty(),
        }
    }
}

/// APE tag container (`TagLib::APE::Tag`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ApeTag {
    pub basic: BasicTag,
    pub items: BTreeMap<String, ApeItem>,
}

impl ApeTag {
    pub fn add_value(&mut self, key: impl Into<String>, value: impl Into<String>, replace: bool) {
        let key = key.into();
        if replace || !self.items.contains_key(&key) {
            self.items.insert(key, ApeItem::text(value));
        }
    }
}

/// ASF embedded picture (`TagLib::ASF::Picture`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AsfPicture {
    pub picture_type: i32,
    pub mime_type: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// ASF attribute entry (`TagLib::ASF::Attribute`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum AsfAttribute {
    String(String),
    Bool(bool),
    Picture(AsfPicture),
}

/// ASF tag container (`TagLib::ASF::Tag`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct AsfTag {
    pub basic: BasicTag,
    pub attributes: BTreeMap<String, Vec<AsfAttribute>>,
}

/// ID3v2 UFID frame (`TagLib::ID3v2::UniqueFileIdentifierFrame`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Id3v2Ufid {
    pub owner: String,
    pub identifier: Vec<u8>,
}

/// ID3v2 TXXX frame (`TagLib::ID3v2::UserTextIdentificationFrame`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Id3v2UserText {
    pub description: String,
    pub values: Vec<String>,
}

/// ID3v2 APIC frame (`TagLib::ID3v2::AttachedPictureFrame`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Id3v2Picture {
    pub picture_type: u32,
    pub mime_type: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// ID3v2 tag container (`TagLib::ID3v2::Tag`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Id3v2Tag {
    pub basic: BasicTag,
    pub ufid_frames: Vec<Id3v2Ufid>,
    pub txxx_frames: Vec<Id3v2UserText>,
    pub text_frames: BTreeMap<String, Vec<String>>,
    pub apic_frames: Vec<Id3v2Picture>,
}

/// FLAC/Xiph picture (`TagLib::FLAC::Picture`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FlacPicture {
    pub picture_type: u32,
    pub mime_type: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Ogg XiphComment container (`TagLib::Ogg::XiphComment`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct XiphComment {
    pub basic: BasicTag,
    pub fields: BTreeMap<String, Vec<String>>,
    pub pictures: Vec<FlacPicture>,
}

impl XiphComment {
    pub fn add_field(&mut self, key: impl Into<String>, value: impl Into<String>, replace: bool) {
        let key = key.into();
        let value = value.into();
        if replace {
            self.fields.insert(key, vec![value]);
        } else {
            self.fields.entry(key).or_default().push(value);
        }
    }
}

/// MP4 cover art image format (`TagLib::MP4::CoverArt::Format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Mp4CoverFormat {
    Jpeg,
    Png,
    Bmp,
    Gif,
    Unknown,
}

/// MP4 cover art entry (`TagLib::MP4::CoverArt`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Mp4CoverArt {
    pub format: Mp4CoverFormat,
    pub data: Vec<u8>,
}

/// MP4 item value (`TagLib::MP4::Item`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum Mp4Item {
    StringList(Vec<String>),
    Bool(bool),
    CoverArtList(Vec<Mp4CoverArt>),
}

/// MP4 tag container (`TagLib::MP4::Tag`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Mp4Tag {
    pub basic: BasicTag,
    pub items: BTreeMap<String, Mp4Item>,
}

/// Container-level TagLib file abstraction mirroring `TagLib::FileRef` subclasses.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ContainerTagFile {
    Ape {
        ape: Option<ApeTag>,
        read_only: bool,
    },
    Asf {
        asf: Option<AsfTag>,
        read_only: bool,
    },
    Flac {
        basic: BasicTag,
        id3v2: Option<Id3v2Tag>,
        xiph: Option<XiphComment>,
        pictures: Vec<FlacPicture>,
        read_only: bool,
    },
    Mp4 {
        mp4: Option<Mp4Tag>,
        read_only: bool,
    },
    Mpc {
        ape: Option<ApeTag>,
        read_only: bool,
    },
    Mpeg {
        basic: BasicTag,
        ape: Option<ApeTag>,
        id3v2: Option<Id3v2Tag>,
        read_only: bool,
    },
    OggFlac {
        xiph: XiphComment,
        read_only: bool,
    },
    OggSpeex {
        xiph: XiphComment,
        read_only: bool,
    },
    OggVorbis {
        xiph: XiphComment,
        read_only: bool,
    },
    OggOpus {
        xiph: XiphComment,
        read_only: bool,
    },
    RiffAiff {
        id3v2: Id3v2Tag,
        read_only: bool,
    },
    RiffWav {
        info: Option<BasicTag>,
        id3v2: Option<Id3v2Tag>,
        read_only: bool,
    },
    TrueAudio {
        basic: BasicTag,
        id3v2: Option<Id3v2Tag>,
        read_only: bool,
    },
    WavPack {
        ape: Option<ApeTag>,
        read_only: bool,
    },
    Generic {
        basic: BasicTag,
        read_only: bool,
    },
}

impl ContainerTagFile {
    pub fn is_read_only(&self) -> bool {
        match self {
            Self::Ape { read_only, .. }
            | Self::Asf { read_only, .. }
            | Self::Flac { read_only, .. }
            | Self::Mp4 { read_only, .. }
            | Self::Mpc { read_only, .. }
            | Self::Mpeg { read_only, .. }
            | Self::OggFlac { read_only, .. }
            | Self::OggSpeex { read_only, .. }
            | Self::OggVorbis { read_only, .. }
            | Self::OggOpus { read_only, .. }
            | Self::RiffAiff { read_only, .. }
            | Self::RiffWav { read_only, .. }
            | Self::TrueAudio { read_only, .. }
            | Self::WavPack { read_only, .. }
            | Self::Generic { read_only, .. } => *read_only,
        }
    }

    /// Returns the primary `BasicTag` view corresponding to `TagLib::FileRef::tag()`.
    pub fn basic_tag(&self) -> Option<&BasicTag> {
        match self {
            Self::Ape { ape, .. } | Self::Mpc { ape, .. } | Self::WavPack { ape, .. } => {
                ape.as_ref().map(|t| &t.basic)
            }
            Self::Asf { asf, .. } => asf.as_ref().map(|t| &t.basic),
            Self::Flac { basic, .. }
            | Self::Mpeg { basic, .. }
            | Self::TrueAudio { basic, .. }
            | Self::Generic { basic, .. } => Some(basic),
            Self::Mp4 { mp4, .. } => mp4.as_ref().map(|t| &t.basic),
            Self::OggFlac { xiph, .. }
            | Self::OggSpeex { xiph, .. }
            | Self::OggVorbis { xiph, .. }
            | Self::OggOpus { xiph, .. } => Some(&xiph.basic),
            Self::RiffAiff { id3v2, .. } => Some(&id3v2.basic),
            Self::RiffWav { id3v2, info, .. } => {
                id3v2.as_ref().map(|t| &t.basic).or(info.as_ref())
            }
        }
    }

    /// Returns mutable access to the primary `BasicTag` view.
    pub fn basic_tag_mut(&mut self) -> Option<&mut BasicTag> {
        match self {
            Self::Ape { ape, .. } | Self::Mpc { ape, .. } | Self::WavPack { ape, .. } => {
                ape.as_mut().map(|t| &mut t.basic)
            }
            Self::Asf { asf, .. } => asf.as_mut().map(|t| &mut t.basic),
            Self::Flac { basic, .. }
            | Self::Mpeg { basic, .. }
            | Self::TrueAudio { basic, .. }
            | Self::Generic { basic, .. } => Some(basic),
            Self::Mp4 { mp4, .. } => mp4.as_mut().map(|t| &mut t.basic),
            Self::OggFlac { xiph, .. }
            | Self::OggSpeex { xiph, .. }
            | Self::OggVorbis { xiph, .. }
            | Self::OggOpus { xiph, .. } => Some(&mut xiph.basic),
            Self::RiffAiff { id3v2, .. } => Some(&mut id3v2.basic),
            Self::RiffWav { id3v2, info, .. } => {
                id3v2.as_mut().map(|t| &mut t.basic).or(info.as_mut())
            }
        }
    }
}

/// Parses `"<uint>"` or `"<uint>/<uint>"` into `first` and optional `second` meta keys.
/// Mirrors `ExtractCoupleNumberValues`.
pub fn extract_couple_number_values(
    meta: &mut VlcMeta,
    value: &str,
    first: &str,
    second: &str,
) -> usize {
    let s = value.trim_start();
    let (first_num, rest) = match parse_leading_uint(s) {
        Some(parsed) => parsed,
        None => return 0,
    };
    meta.set(first, first_num.to_string());

    let rest = rest.trim_start();
    if let Some(after_slash) = rest.strip_prefix('/') {
        let after_slash = after_slash.trim_start();
        if let Some((second_num, _)) = parse_leading_uint(after_slash) {
            meta.set(second, second_num.to_string());
            return 2;
        }
    }
    1
}

fn parse_leading_uint(s: &str) -> Option<(u32, &str)> {
    let bytes = s.as_bytes();
    let mut end = 0;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    if end == 0 {
        return None;
    }
    let val = s[..end].parse::<u32>().ok()?;
    Some((val, &s[end..]))
}

fn parse_c_atoi(s: &str) -> u32 {
    let s = s.trim_start();
    let signed = s.parse::<i32>().ok().or_else(|| {
        let bytes = s.as_bytes();
        let mut end = 0;
        if end < bytes.len() && (bytes[end] == b'+' || bytes[end] == b'-') {
            end += 1;
        }
        let digit_start = end;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
        }
        if end > digit_start {
            s[..end].parse::<i32>().ok()
        } else {
            None
        }
    });
    match signed {
        Some(v) if v > 0 => v as u32,
        _ => 0,
    }
}

/// Checks whether a URI uses one of the supported schemes (`"file"`, `"smb"`).
/// Mirrors `isSchemeCompatible`.
pub fn is_scheme_compatible(uri: &str) -> bool {
    let sep = match uri.find("://") {
        Some(idx) => idx,
        None => return false,
    };
    let scheme = &uri[..sep];
    COMPATIBLE_SCHEMES
        .iter()
        .any(|s| scheme.eq_ignore_ascii_case(s))
}

/// Maps a filename extension to a MIME type (mirrors `vlc_mime_Ext2Mime` for embedded art).
pub fn mime_from_extension(path: &str) -> &'static str {
    let ext = match path.rsplit('.').next() {
        Some(e) if path.contains('.') => e,
        _ => return "application/octet-stream",
    };
    if ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg") {
        "image/jpeg"
    } else if ext.eq_ignore_ascii_case("png") {
        "image/png"
    } else if ext.eq_ignore_ascii_case("gif") {
        "image/gif"
    } else if ext.eq_ignore_ascii_case("bmp") {
        "image/bmp"
    } else if ext.eq_ignore_ascii_case("webp") {
        "image/webp"
    } else if ext.eq_ignore_ascii_case("svg") {
        "image/svg+xml"
    } else if ext.eq_ignore_ascii_case("tif") || ext.eq_ignore_ascii_case("tiff") {
        "image/tiff"
    } else {
        "application/octet-stream"
    }
}

/// Converts a `file://` URI into a local path (mirrors `vlc_uri2path` for `WriteMetaToId3v2`).
pub fn uri_to_local_path(uri: &str) -> Option<String> {
    let rest = uri.strip_prefix("file://").or_else(|| {
        if uri.len() >= 7 && uri[..7].eq_ignore_ascii_case("file://") {
            Some(&uri[7..])
        } else {
            None
        }
    })?;

    let path_part = if let Some(after_local) = rest.strip_prefix("localhost/") {
        format!("/{after_local}")
    } else if rest.starts_with('/') {
        rest.to_owned()
    } else {
        return None;
    };

    let decoded = percent_decode(&path_part)?;
    let bytes = decoded.as_bytes();
    if bytes.len() >= 3
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':'
    {
        Some(decoded[1..].to_owned())
    } else {
        Some(decoded)
    }
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h1 = (bytes[i + 1] as char).to_digit(16);
            let h2 = (bytes[i + 2] as char).to_digit(16);
            if let (Some(a), Some(b)) = (h1, h2) {
                out.push(((a << 4) | b) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// Reads metadata from an APE tag (`ReadMetaFromAPE`).
pub fn read_meta_from_ape(tag: &ApeTag, demux_meta: &mut DemuxMeta, meta: &mut VlcMeta) {
    let mut fields = tag.items.clone();

    if let Some(cover) = fields.get("COVER ART (FRONT)") {
        if !cover.is_empty() && cover.item_type == ApeItemType::Binary {
            let raw = &cover.binary;
            if let Some(nul_pos) = raw.iter().position(|&b| b == 0) {
                if nul_pos < raw.len() {
                    if let Ok(name) = std::str::from_utf8(&raw[..nul_pos]) {
                        let mime = mime_from_extension(name);
                        let img_data = raw[nul_pos + 1..].to_vec();
                        let attachment = InputAttachment {
                            name: name.to_owned(),
                            mime: mime.to_owned(),
                            description: name.to_owned(),
                            data: img_data,
                        };
                        meta.set(META_ARTWORK_URL, format!("attachment://{}", attachment.name));
                        demux_meta.attachments.push(attachment);
                    }
                }
            }
        }
        fields.remove("COVER ART (FRONT)");
    }

    const APE_MAPPINGS: [(&str, &str); 11] = [
        ("ALBUM", META_ALBUM),
        ("ARTIST", META_ARTIST),
        ("COMMENT", META_DESCRIPTION),
        ("GENRE", META_GENRE),
        ("TITLE", META_TITLE),
        ("COPYRIGHT", META_COPYRIGHT),
        ("LANGUAGE", META_LANGUAGE),
        ("PUBLISHER", META_PUBLISHER),
        ("MUSICBRAINZ_TRACKID", META_TRACK_ID),
        ("COMPILATION", META_COMPILATION),
        ("MUSICBRAINZ_ALBUMID", VLC_META_EXTRA_MB_ALBUMID),
    ];

    for (ape_key, meta_key) in APE_MAPPINGS {
        if let Some(item) = fields.remove(ape_key) {
            if !item.is_empty() {
                meta.set(meta_key, item.text);
            }
        }
    }

    if let Some(track) = fields.remove("TRACK") {
        if !track.is_empty() {
            extract_couple_number_values(meta, &track.text, META_TRACK_NUMBER, META_TRACK_TOTAL);
        }
    }

    for (key, item) in fields {
        if item.is_empty() || item.item_type != ApeItemType::Text {
            continue;
        }
        meta.set(key, item.text);
    }
}

/// Reads metadata from an ASF tag (`ReadMetaFromASF`).
pub fn read_meta_from_asf(tag: &AsfTag, demux_meta: &mut DemuxMeta, meta: &mut VlcMeta) {
    if let Some(list) = tag.attributes.get("MusicBrainz/Track Id") {
        if let Some(AsfAttribute::String(val)) = list.first() {
            meta.set(META_TRACK_ID, val.clone());
        }
    }
    if let Some(list) = tag.attributes.get("MusicBrainz/Album Id") {
        if let Some(AsfAttribute::String(val)) = list.first() {
            meta.set(VLC_META_EXTRA_MB_ALBUMID, val.clone());
        }
    }

    if let Some(list) = tag.attributes.get("WM/IsCompilation") {
        if let Some(first) = list.first() {
            let is_comp = match first {
                AsfAttribute::Bool(b) => *b,
                AsfAttribute::String(s) => s == "1" || s.eq_ignore_ascii_case("true"),
                AsfAttribute::Picture(_) => false,
            };
            meta.set(META_COMPILATION, if is_comp { "1" } else { "0" });
        }
    }

    if let Some(pictures) = tag.attributes.get("WM/Picture") {
        for attr in pictures {
            if let AsfAttribute::Picture(pic) = attr {
                let name = if !pic.description.is_empty() {
                    pic.description.clone()
                } else {
                    pic.picture_type.to_string()
                };
                let attachment = InputAttachment {
                    name: name.clone(),
                    mime: pic.mime_type.clone(),
                    description: name.clone(),
                    data: pic.data.clone(),
                };
                demux_meta.attachments.push(attachment);
                meta.set(META_ARTWORK_URL, format!("attachment://{name}"));
            }
        }
    }
}

/// Adds an embedded picture attachment and optionally marks it as the default artwork URL
/// (`AddAPICToAttachments`).
pub fn add_apic_to_attachments(
    demux_meta: &mut DemuxMeta,
    meta: &mut VlcMeta,
    mime_type: &str,
    description: &str,
    data: &[u8],
    is_default: bool,
) {
    let name = demux_meta.attachments.len().to_string();
    let attachment = InputAttachment {
        name: name.clone(),
        mime: mime_type.to_owned(),
        description: description.to_owned(),
        data: data.to_vec(),
    };
    demux_meta.attachments.push(attachment);
    if is_default {
        meta.set(META_ARTWORK_URL, format!("attachment://{name}"));
    }
}

/// Selects the index of the highest-scoring picture (`getDefaultPic`).
pub fn select_default_picture_index<I>(types: I) -> Option<usize>
where
    I: IntoIterator<Item = u32>,
{
    let mut best_idx: Option<usize> = None;
    let mut best_score: u8 = 0;

    for (idx, pic_type) in types.into_iter().enumerate() {
        let score = picture_cover_score(pic_type);
        if best_idx.is_none() || score > best_score {
            best_idx = Some(idx);
            best_score = score;
        }
    }

    best_idx
}

/// Extracts ID3v2 APIC picture frames into attachments (`ProcessAPICListFromId3v2`).
pub fn process_apic_list_from_id3v2(
    pictures: &[Id3v2Picture],
    demux_meta: &mut DemuxMeta,
    meta: &mut VlcMeta,
) {
    let default_idx = select_default_picture_index(pictures.iter().map(|p| p.picture_type));

    for (idx, pic) in pictures.iter().enumerate() {
        // Broken iTunes embeds use mime "PNG" or description starting with "\xC2\x89PNG" (UTF-8 of 0x89 + "PNG").
        if pic.mime_type == "PNG" || pic.description == "\u{0089}PNG" {
            continue;
        }
        add_apic_to_attachments(
            demux_meta,
            meta,
            &pic.mime_type,
            &pic.description,
            &pic.data,
            Some(idx) == default_idx,
        );
    }
}

/// Extracts FLAC/Xiph pictures into attachments (`ProcessAPICListFromFLAC`).
pub fn process_apic_list_from_flac(
    pictures: &[FlacPicture],
    demux_meta: &mut DemuxMeta,
    meta: &mut VlcMeta,
) {
    let default_idx = select_default_picture_index(pictures.iter().map(|p| p.picture_type));

    for (idx, pic) in pictures.iter().enumerate() {
        add_apic_to_attachments(
            demux_meta,
            meta,
            &pic.mime_type,
            &pic.description,
            &pic.data,
            Some(idx) == default_idx,
        );
    }
}

/// Reads basic TagLib tag properties into `VlcMeta` (`ReadMetaFromBasicTag`).
pub fn read_meta_from_basic_tag(tag: &BasicTag, dest: &mut VlcMeta) {
    if !tag.title.is_empty() {
        dest.set(META_TITLE, tag.title.clone());
    }
    if !tag.artist.is_empty() {
        dest.set(META_ARTIST, tag.artist.clone());
    }
    if !tag.album.is_empty() {
        dest.set(META_ALBUM, tag.album.clone());
    }
    if !tag.comment.is_empty() {
        dest.set(META_DESCRIPTION, tag.comment.clone());
    }
    if !tag.genre.is_empty() {
        dest.set(META_GENRE, tag.genre.clone());
    }
    if tag.year != 0 {
        dest.set(META_DATE, tag.year.to_string());
    }
    if tag.track != 0 {
        dest.set(META_TRACK_NUMBER, tag.track.to_string());
    }
}

/// Reads metadata from an ID3v2 tag (`ReadMetaFromId3v2`).
pub fn read_meta_from_id3v2(tag: &Id3v2Tag, demux_meta: &mut DemuxMeta, meta: &mut VlcMeta) {
    for ufid in &tag.ufid_frames {
        if ufid.owner == "http://musicbrainz.org" {
            let max_size = ufid.identifier.len().min(MAX_ID3V2_UFID_LEN);
            let slice = &ufid.identifier[..max_size];
            let end = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
            let track_id = String::from_utf8_lossy(&slice[..end]).into_owned();
            meta.set(META_TRACK_ID, track_id);
        }
    }

    for txxx in &tag.txxx_frames {
        let Some(val) = txxx.values.last() else {
            continue;
        };
        if txxx.description == "TRACKTOTAL" {
            meta.set(META_TRACK_TOTAL, val.clone());
            continue;
        }
        if txxx.description == "MusicBrainz Album Id" {
            meta.set(VLC_META_EXTRA_MB_ALBUMID, val.clone());
            continue;
        }
        meta.set(txxx.description.clone(), val.clone());
    }

    const ID3_MAPPINGS: [(&str, &str); 7] = [
        ("TCOP", META_COPYRIGHT),
        ("TENC", META_ENCODED_BY),
        ("TLAN", META_LANGUAGE),
        ("TPUB", META_PUBLISHER),
        ("TPE2", META_ALBUM_ARTIST),
        ("TCMP", META_COMPILATION),
        ("USLT", "Lyrics"),
    ];

    for (frame_id, meta_key) in ID3_MAPPINGS {
        if let Some(vals) = tag.text_frames.get(frame_id) {
            if let Some(first) = vals.first() {
                meta.set(meta_key, first.clone());
            }
        }
    }

    if let Some(vals) = tag.text_frames.get("TRCK") {
        if let Some(first) = vals.first() {
            extract_couple_number_values(meta, first, META_TRACK_NUMBER, META_TRACK_TOTAL);
        }
    }

    if let Some(vals) = tag.text_frames.get("TPOS") {
        if let Some(first) = vals.first() {
            extract_couple_number_values(meta, first, META_DISC_NUMBER, META_DISC_TOTAL);
        }
    }

    if !tag.apic_frames.is_empty() {
        process_apic_list_from_id3v2(&tag.apic_frames, demux_meta, meta);
    }
}

/// Reads metadata from an Ogg XiphComment tag (`ReadMetaFromXiph`).
pub fn read_meta_from_xiph(tag: &XiphComment, demux_meta: &mut DemuxMeta, meta: &mut VlcMeta) {
    const XIPH_MAPPINGS: [(&str, &str); 11] = [
        ("COPYRIGHT", META_COPYRIGHT),
        ("ORGANIZATION", META_PUBLISHER),
        ("DATE", META_DATE),
        ("ENCODER", META_ENCODED_BY),
        ("RATING", META_RATING),
        ("LANGUAGE", META_LANGUAGE),
        ("MUSICBRAINZ_TRACKID", META_TRACK_ID),
        ("ALBUMARTIST", META_ALBUM_ARTIST),
        ("DISCNUMBER", META_DISC_NUMBER),
        ("COMPILATION", META_COMPILATION),
        ("MUSICBRAINZ_ALBUMID", "MUSICBRAINZ_ALBUMID"),
    ];

    for (xiph_key, meta_key) in XIPH_MAPPINGS {
        if let Some(vals) = tag.fields.get(xiph_key) {
            if let Some(first) = vals.first() {
                meta.set(meta_key, first.clone());
            }
        }
    }

    let mut has_track_total = false;
    if let Some(vals) = tag.fields.get("TRACKNUMBER") {
        if let Some(first) = vals.first() {
            let count =
                extract_couple_number_values(meta, first, META_TRACK_NUMBER, META_TRACK_TOTAL);
            has_track_total = count == 2;
        }
    }

    if !has_track_total {
        if let Some(first) = tag.fields.get("TRACKTOTAL").and_then(|v| v.first()) {
            meta.set(META_TRACK_TOTAL, first.clone());
        } else if let Some(first) = tag.fields.get("TOTALTRACKS").and_then(|v| v.first()) {
            meta.set(META_TRACK_TOTAL, first.clone());
        }
    }

    process_apic_list_from_flac(&tag.pictures, demux_meta, meta);
}

/// Reads metadata from an MP4 tag (`ReadMetaFromMP4`).
pub fn read_meta_from_mp4(tag: &Mp4Tag, demux_meta: &mut DemuxMeta, meta: &mut VlcMeta) {
    if let Some(Mp4Item::StringList(list)) =
        tag.items.get("----:com.apple.iTunes:MusicBrainz Track Id")
    {
        if let Some(first) = list.first() {
            meta.set(META_TRACK_ID, first.clone());
        }
    }
    if let Some(Mp4Item::StringList(list)) =
        tag.items.get("----:com.apple.iTunes:MusicBrainz Album Id")
    {
        if let Some(first) = list.first() {
            meta.set(VLC_META_EXTRA_MB_ALBUMID, first.clone());
        }
    }

    if let Some(Mp4Item::Bool(is_comp)) = tag.items.get("cpil") {
        meta.set(META_COMPILATION, if *is_comp { "1" } else { "0" });
    }

    if let Some(Mp4Item::CoverArtList(covers)) = tag.items.get("covr") {
        if let Some(first) = covers.first() {
            let mime = match first.format {
                Mp4CoverFormat::Png => "image/png",
                _ => "image/jpeg",
            };
            let attachment = InputAttachment {
                name: "cover".to_owned(),
                mime: mime.to_owned(),
                description: "cover".to_owned(),
                data: first.data.clone(),
            };
            demux_meta.attachments.push(attachment);
            meta.set(META_ARTWORK_URL, "attachment://cover");
        }
    }
}

/// Reads WAV metadata, prioritizing ID3v2 tags over RIFF INFO tags (`ReadWAVMeta`).
pub fn read_wav_meta(
    info_tag: Option<&BasicTag>,
    id3v2_tag: Option<&Id3v2Tag>,
) -> VlcResult<DemuxMeta> {
    if id3v2_tag.is_none() && info_tag.is_none() {
        return Err(VlcError::Generic("WAV file has no INFO or ID3v2 tags".into()));
    }

    let mut demux_meta = DemuxMeta::default();
    let mut meta = VlcMeta::new();

    if let Some(info) = info_tag {
        read_meta_from_basic_tag(info, &mut meta);
    }
    if let Some(id3) = id3v2_tag {
        read_meta_from_basic_tag(&id3.basic, &mut meta);
        read_meta_from_id3v2(id3, &mut demux_meta, &mut meta);
    }

    demux_meta.meta = Some(meta);
    Ok(demux_meta)
}

fn ensure_extensions_registered(state: &mut TaglibGlobalState) {
    if !state.extensions_registered {
        state
            .registered_resolvers
            .push(ExtResolver::new(".aac", ResolvedFileKind::Mpeg));
        state.extensions_registered = true;
    }
}

/// Entry point for reading metadata from a `ContainerTagFile` (`ReadMeta`).
pub fn read_meta(file: &ContainerTagFile, uri: &str) -> VlcResult<DemuxMeta> {
    let mut guard = taglib_lock()
        .lock()
        .map_err(|_| VlcError::Generic("taglib lock poisoned".into()))?;
    if !is_scheme_compatible(uri) {
        return Err(VlcError::Unsupported(format!(
            "incompatible URI scheme for taglib: {uri}"
        )));
    }
    ensure_extensions_registered(&mut guard);
    drop(guard);

    if let ContainerTagFile::RiffWav { info, id3v2, .. } = file {
        return read_wav_meta(info.as_ref(), id3v2.as_ref());
    }

    let basic = file
        .basic_tag()
        .filter(|b| !b.is_empty())
        .ok_or_else(|| VlcError::NotFound("empty or missing basic tag".into()))?;

    let mut demux_meta = DemuxMeta::default();
    let mut meta = VlcMeta::new();

    read_meta_from_basic_tag(basic, &mut meta);

    match file {
        ContainerTagFile::Ape { ape: Some(ape), .. }
        | ContainerTagFile::Mpc { ape: Some(ape), .. }
        | ContainerTagFile::WavPack { ape: Some(ape), .. } => {
            read_meta_from_ape(ape, &mut demux_meta, &mut meta);
        }
        ContainerTagFile::Asf { asf: Some(asf), .. } => {
            read_meta_from_asf(asf, &mut demux_meta, &mut meta);
        }
        ContainerTagFile::Flac {
            id3v2,
            xiph,
            pictures,
            ..
        } => {
            if let Some(id3) = id3v2 {
                read_meta_from_id3v2(id3, &mut demux_meta, &mut meta);
            } else if let Some(xc) = xiph {
                read_meta_from_xiph(xc, &mut demux_meta, &mut meta);
            }
            process_apic_list_from_flac(pictures, &mut demux_meta, &mut meta);
        }
        ContainerTagFile::Mp4 { mp4: Some(mp4), .. } => {
            read_meta_from_mp4(mp4, &mut demux_meta, &mut meta);
        }
        ContainerTagFile::Mpeg { ape, id3v2, .. } => {
            if let Some(ape_tag) = ape {
                read_meta_from_ape(ape_tag, &mut demux_meta, &mut meta);
            }
            if let Some(id3_tag) = id3v2 {
                read_meta_from_id3v2(id3_tag, &mut demux_meta, &mut meta);
            }
        }
        ContainerTagFile::OggFlac { xiph, .. }
        | ContainerTagFile::OggSpeex { xiph, .. }
        | ContainerTagFile::OggVorbis { xiph, .. }
        | ContainerTagFile::OggOpus { xiph, .. } => {
            read_meta_from_xiph(xiph, &mut demux_meta, &mut meta);
        }
        ContainerTagFile::RiffAiff { id3v2, .. } => {
            read_meta_from_id3v2(id3v2, &mut demux_meta, &mut meta);
        }
        ContainerTagFile::TrueAudio {
            id3v2: Some(id3v2), ..
        } => {
            read_meta_from_id3v2(id3v2, &mut demux_meta, &mut meta);
        }
        _ => {}
    }

    demux_meta.meta = Some(meta);
    Ok(demux_meta)
}

/// Writes metadata fields into an APE tag (`WriteMetaToAPE`).
pub fn write_meta_to_ape(tag: &mut ApeTag, item: &InputItemMeta) {
    if let Some(v) = item.copyright.as_deref() {
        tag.add_value("COPYRIGHT", v, true);
    }
    if let Some(v) = item.language.as_deref() {
        tag.add_value("LANGUAGE", v, true);
    }
    if let Some(v) = item.publisher.as_deref() {
        tag.add_value("PUBLISHER", v, true);
    }
    if let Some(v) = item.track_id.as_deref() {
        tag.add_value("MUSICBRAINZ_TRACKID", v, true);
    }
}

/// Writes metadata fields and optional local cover art into an ID3v2 tag (`WriteMetaToId3v2`).
pub fn write_meta_to_id3v2(tag: &mut Id3v2Tag, item: &InputItemMeta) {
    let text_fields = [
        ("TCOP", item.copyright.as_deref()),
        ("TENC", item.encoded_by.as_deref()),
        ("TLAN", item.language.as_deref()),
        ("TPUB", item.publisher.as_deref()),
    ];

    for (frame_id, maybe_val) in text_fields {
        if let Some(val) = maybe_val {
            tag.text_frames
                .insert(frame_id.to_owned(), vec![val.to_owned()]);
        }
    }

    if let Some(track_total) = item.track_total.as_deref() {
        if let Some(existing) = tag
            .txxx_frames
            .iter_mut()
            .find(|f| f.description == "TRACKTOTAL")
        {
            existing.values = vec![track_total.to_owned()];
        } else {
            tag.txxx_frames.push(Id3v2UserText {
                description: "TRACKTOTAL".to_owned(),
                values: vec![track_total.to_owned()],
            });
        }
    }

    let Some(artwork_url) = item.artwork_url.as_deref() else {
        return;
    };
    let Some(path) = uri_to_local_path(artwork_url) else {
        return;
    };
    let mime = mime_from_extension(&path);

    let Ok(meta) = fs::metadata(&path) else {
        return;
    };
    if meta.len() > MAX_ARTWORK_FILE_SIZE as u64 {
        return;
    }
    let Ok(data) = fs::read(&path) else {
        return;
    };
    if data.len() > MAX_ARTWORK_FILE_SIZE {
        return;
    }

    if let Some(last) = tag.apic_frames.last_mut() {
        last.data = data;
        last.mime_type = mime.to_owned();
    } else {
        tag.apic_frames.push(Id3v2Picture {
            picture_type: Id3PictureType::FrontCover as u32,
            mime_type: mime.to_owned(),
            description: String::new(),
            data,
        });
    }
}

/// Writes metadata fields into an Ogg XiphComment (`WriteMetaToXiph`).
pub fn write_meta_to_xiph(tag: &mut XiphComment, item: &InputItemMeta) {
    let mappings = [
        ("TRACKNUMBER", item.track_num.as_deref()),
        ("TRACKTOTAL", item.track_total.as_deref()),
        ("COPYRIGHT", item.copyright.as_deref()),
        ("ORGANIZATION", item.publisher.as_deref()),
        ("DATE", item.date.as_deref()),
        ("ENCODER", item.encoded_by.as_deref()),
        ("RATING", item.rating.as_deref()),
        ("LANGUAGE", item.language.as_deref()),
        ("MUSICBRAINZ_TRACKID", item.track_id.as_deref()),
    ];

    for (key, maybe_val) in mappings {
        if let Some(val) = maybe_val {
            tag.add_field(key, val, true);
        }
    }
}

/// Writes metadata from an `InputItemMeta` into a writable `ContainerTagFile` (`WriteMeta`).
pub fn write_meta(file: &mut ContainerTagFile, item: &InputItemMeta) -> VlcResult<()> {
    let _guard = taglib_lock()
        .lock()
        .map_err(|_| VlcError::Generic("taglib lock poisoned".into()))?;

    if file.is_read_only() {
        return Err(VlcError::Unsupported(
            "file can't be opened for tag writing".into(),
        ));
    }

    let basic = file.basic_tag_mut().ok_or_else(|| {
        VlcError::Generic("file has no writable tag".into())
    })?;

    if let Some(v) = item.title_fb_name() {
        basic.title = v.to_owned();
    }
    if let Some(v) = item.artist.as_deref() {
        basic.artist = v.to_owned();
    }
    if let Some(v) = item.album.as_deref() {
        basic.album = v.to_owned();
    }
    if let Some(v) = item.description.as_deref() {
        basic.comment = v.to_owned();
    }
    if let Some(v) = item.genre.as_deref() {
        basic.genre = v.to_owned();
    }

    basic.year = match item.date.as_deref() {
        Some(s) if !s.is_empty() => parse_c_atoi(s),
        _ => 0,
    };
    basic.track = match item.track_num.as_deref() {
        Some(s) if !s.is_empty() => parse_c_atoi(s),
        _ => 0,
    };

    match file {
        ContainerTagFile::Ape { ape: Some(ape), .. }
        | ContainerTagFile::Mpc { ape: Some(ape), .. }
        | ContainerTagFile::WavPack { ape: Some(ape), .. } => {
            write_meta_to_ape(ape, item);
        }
        ContainerTagFile::Flac { id3v2, xiph, .. } => {
            if let Some(id3) = id3v2 {
                write_meta_to_id3v2(id3, item);
            } else if let Some(xc) = xiph {
                write_meta_to_xiph(xc, item);
            }
        }
        ContainerTagFile::Mpeg { id3v2, ape, .. } => {
            if let Some(id3) = id3v2 {
                write_meta_to_id3v2(id3, item);
            } else if let Some(ape_tag) = ape {
                write_meta_to_ape(ape_tag, item);
            }
        }
        ContainerTagFile::OggFlac { xiph, .. }
        | ContainerTagFile::OggSpeex { xiph, .. }
        | ContainerTagFile::OggVorbis { xiph, .. }
        | ContainerTagFile::OggOpus { xiph, .. } => {
            write_meta_to_xiph(xiph, item);
        }
        ContainerTagFile::RiffAiff { id3v2, .. } => {
            write_meta_to_id3v2(id3v2, item);
        }
        ContainerTagFile::RiffWav {
            id3v2: Some(id3v2), ..
        } => {
            write_meta_to_id3v2(id3v2, item);
        }
        ContainerTagFile::TrueAudio {
            id3v2: Some(id3v2), ..
        } => {
            write_meta_to_id3v2(id3v2, item);
        }
        _ => {}
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_scheme_ext_resolver_and_couple_numbers() {
        assert!(is_scheme_compatible("file:///music/song.mp3"));
        assert!(is_scheme_compatible("SMB://server/share/track.flac"));
        assert!(!is_scheme_compatible("https://example.com/track.mp3"));
        assert!(!is_scheme_compatible("/local/path/only.mp3"));

        let resolver = ExtResolver::new(".aac", ResolvedFileKind::Mpeg);
        assert_eq!(resolver.matches("song.AAC"), Some(ResolvedFileKind::Mpeg));
        assert_eq!(resolver.matches(".aac"), None);
        assert_eq!(resolver.matches("song.mp3"), None);

        let mut meta = VlcMeta::new();
        assert_eq!(
            extract_couple_number_values(&mut meta, "7/12", META_TRACK_NUMBER, META_TRACK_TOTAL),
            2
        );
        assert_eq!(meta.get(META_TRACK_NUMBER), Some("7"));
        assert_eq!(meta.get(META_TRACK_TOTAL), Some("12"));

        let mut single_meta = VlcMeta::new();
        assert_eq!(
            extract_couple_number_values(&mut single_meta, "3", META_DISC_NUMBER, META_DISC_TOTAL),
            1
        );
        assert_eq!(single_meta.get(META_DISC_NUMBER), Some("3"));
        assert_eq!(single_meta.get(META_DISC_TOTAL), None);
    }

    #[test]
    fn test_vlc_iostream_read_and_seek() {
        let src = MemoryStreamSource::new("file:///test.mp3", b"HelloTagLib!".to_vec());
        let mut io = VlcIoStream::new(src);

        assert!(io.read_only());
        assert!(io.is_open());
        assert_eq!(io.length(), 12);
        assert_eq!(io.tell(), 0);

        assert_eq!(io.read_block(5), b"Hello");
        assert_eq!(io.tell(), 5);

        io.seek(-3, SeekPosition::End);
        assert!(!io.is_borked());
        assert_eq!(io.tell(), 9);
        assert_eq!(io.read_block(10), b"ib!");
        assert_eq!(io.tell(), 12);

        let unknown_src =
            MemoryStreamSource::new("file:///stream.aac", vec![1, 2, 3]).with_unknown_size();
        let mut unknown_io = VlcIoStream::new(unknown_src);
        assert_eq!(unknown_io.length(), -1);
        unknown_io.seek(0, SeekPosition::End);
        assert!(unknown_io.is_borked());
    }

    #[test]
    fn test_id3_cover_scoring_and_broken_itunes_filter() {
        assert_eq!(picture_cover_score(Id3PictureType::FrontCover as u32), 20);
        assert_eq!(picture_cover_score(Id3PictureType::BackCover as u32), 19);
        assert_eq!(picture_cover_score(99), 0);

        let pics = vec![
            Id3v2Picture {
                picture_type: Id3PictureType::BackCover as u32,
                mime_type: "image/jpeg".into(),
                description: "back".into(),
                data: vec![1, 2],
            },
            Id3v2Picture {
                picture_type: Id3PictureType::Other as u32,
                mime_type: "PNG".into(),
                description: "broken".into(),
                data: vec![3, 4],
            },
            Id3v2Picture {
                picture_type: Id3PictureType::FrontCover as u32,
                mime_type: "image/png".into(),
                description: "front".into(),
                data: vec![5, 6, 7],
            },
        ];

        let mut demux = DemuxMeta::default();
        let mut meta = VlcMeta::new();
        process_apic_list_from_id3v2(&pics, &mut demux, &mut meta);

        assert_eq!(demux.attachments.len(), 2);
        assert_eq!(demux.attachments[0].name, "0");
        assert_eq!(demux.attachments[1].name, "1");
        assert_eq!(meta.get(META_ARTWORK_URL), Some("attachment://1"));
    }

    #[test]
    fn test_read_wav_prioritizes_id3_over_info_and_ape_cover() {
        let info = BasicTag {
            title: "Info Title".into(),
            artist: "Info Artist".into(),
            ..Default::default()
        };
        let mut id3 = Id3v2Tag {
            basic: BasicTag {
                title: "ID3 Title".into(),
                year: 2024,
                ..Default::default()
            },
            ..Default::default()
        };
        id3.ufid_frames.push(Id3v2Ufid {
            owner: "http://musicbrainz.org".into(),
            identifier: b"mbid-12345".to_vec(),
        });

        let wav = ContainerTagFile::RiffWav {
            info: Some(info),
            id3v2: Some(id3),
            read_only: false,
        };
        let res = read_meta(&wav, "file:///audio.wav").expect("WAV read should succeed");
        let meta = res.meta.expect("meta must be populated");
        assert_eq!(meta.get(META_TITLE), Some("ID3 Title"));
        assert_eq!(meta.get(META_ARTIST), Some("Info Artist"));
        assert_eq!(meta.get(META_DATE), Some("2024"));
        assert_eq!(meta.get(META_TRACK_ID), Some("mbid-12345"));

        let mut ape_tag = ApeTag {
            basic: BasicTag {
                title: "APE Song".into(),
                ..Default::default()
            },
            items: BTreeMap::new(),
        };
        let mut cover_bytes = b"cover.png\0".to_vec();
        cover_bytes.extend_from_slice(&[0x89, 0x50, 0x4E, 0x47]);
        ape_tag
            .items
            .insert("COVER ART (FRONT)".into(), ApeItem::binary(cover_bytes));
        ape_tag
            .items
            .insert("CUSTOM_KEY".into(), ApeItem::text("custom_val"));

        let ape_file = ContainerTagFile::Ape {
            ape: Some(ape_tag),
            read_only: false,
        };
        let ape_res = read_meta(&ape_file, "file:///song.ape").expect("APE read should succeed");
        assert_eq!(ape_res.attachments.len(), 1);
        assert_eq!(ape_res.attachments[0].mime, "image/png");
        let ape_meta = ape_res.meta.expect("APE meta must exist");
        assert_eq!(ape_meta.get(META_ARTWORK_URL), Some("attachment://cover.png"));
        assert_eq!(ape_meta.get("CUSTOM_KEY"), Some("custom_val"));
    }

    #[test]
    fn test_write_meta_updates_basic_and_xiph_fields() {
        let mut ogg = ContainerTagFile::OggVorbis {
            xiph: XiphComment::default(),
            read_only: false,
        };
        let item = InputItemMeta {
            name: "Fallback Name".into(),
            artist: Some("Artist".into()),
            date: Some("2025".into()),
            track_num: Some("4".into()),
            track_total: Some("10".into()),
            copyright: Some("CC-BY".into()),
            ..Default::default()
        };

        write_meta(&mut ogg, &item).expect("write_meta should succeed");
        match &ogg {
            ContainerTagFile::OggVorbis { xiph, .. } => {
                assert_eq!(xiph.basic.title, "Fallback Name");
                assert_eq!(xiph.basic.artist, "Artist");
                assert_eq!(xiph.basic.year, 2025);
                assert_eq!(xiph.basic.track, 4);
                assert_eq!(
                    xiph.fields.get("TRACKTOTAL").map(Vec::as_slice),
                    Some(&["10".to_string()][..])
                );
                assert_eq!(
                    xiph.fields.get("COPYRIGHT").map(Vec::as_slice),
                    Some(&["CC-BY".to_string()][..])
                );
            }
            _ => unreachable!(),
        }
    }
}
