//! Pure-Rust port of `videolan/vlc` `modules/demux/mkv/mkv.hpp`.
//!
//! Original C++ header:
//! - File: `modules/demux/mkv/mkv.hpp`
//! - Copyright (C) 2003-2005, 2008 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>, Steve Lhomme <steve.lhomme@free.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides core Matroska demuxer constants, EBML element inspection helpers,
//! stream/segment container types, and `MkvTrack` (`mkv_track_t`) definitions.

use std::any::Any;
use std::fmt;

use crate::prelude::*;

/// Matroska content compression algorithms (`MATROSKA_COMPRESSION_*`).
pub const MATROSKA_COMPRESSION_NONE: i32 = -1;
pub const MATROSKA_COMPRESSION_ZLIB: i32 = 0;
pub const MATROSKA_COMPRESSION_BLIB: i32 = 1;
pub const MATROSKA_COMPRESSION_LZOX: i32 = 2;
pub const MATROSKA_COMPRESSION_HEADER: i32 = 3;

/// Typed representation of Matroska content compression algorithms.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum MatroskaCompression {
    #[default]
    None = MATROSKA_COMPRESSION_NONE,
    Zlib = MATROSKA_COMPRESSION_ZLIB,
    Blib = MATROSKA_COMPRESSION_BLIB,
    Lzox = MATROSKA_COMPRESSION_LZOX,
    Header = MATROSKA_COMPRESSION_HEADER,
}

impl MatroskaCompression {
    /// Converts a raw Matroska compression code into `MatroskaCompression`.
    pub const fn from_raw(value: i32) -> Option<Self> {
        match value {
            MATROSKA_COMPRESSION_NONE => Some(Self::None),
            MATROSKA_COMPRESSION_ZLIB => Some(Self::Zlib),
            MATROSKA_COMPRESSION_BLIB => Some(Self::Blib),
            MATROSKA_COMPRESSION_LZOX => Some(Self::Lzox),
            MATROSKA_COMPRESSION_HEADER => Some(Self::Header),
            _ => None,
        }
    }

    /// Returns the raw integer compression constant.
    pub const fn as_raw(self) -> i32 {
        self as i32
    }
}

/// Matroska ContentEncodingScope bitmask values (`MATROSKA_ENCODING_SCOPE_*`).
pub const MATROSKA_ENCODING_SCOPE_ALL_FRAMES: u32 = 1;
pub const MATROSKA_ENCODING_SCOPE_PRIVATE: u32 = 2;
/// Unsupported in upstream VLC (`MATROSKA_ENCODING_SCOPE_NEXT`).
pub const MATROSKA_ENCODING_SCOPE_NEXT: u32 = 4;

/// Typed representation of Matroska ContentEncodingScope flags.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u32)]
pub enum MatroskaEncodingScope {
    AllFrames = MATROSKA_ENCODING_SCOPE_ALL_FRAMES,
    Private = MATROSKA_ENCODING_SCOPE_PRIVATE,
    Next = MATROSKA_ENCODING_SCOPE_NEXT,
}

impl MatroskaEncodingScope {
    /// Converts a raw scope value to a known `MatroskaEncodingScope`.
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            MATROSKA_ENCODING_SCOPE_ALL_FRAMES => Some(Self::AllFrames),
            MATROSKA_ENCODING_SCOPE_PRIVATE => Some(Self::Private),
            MATROSKA_ENCODING_SCOPE_NEXT => Some(Self::Next),
            _ => None,
        }
    }

    /// Returns the raw bitmask value.
    pub const fn as_raw(self) -> u32 {
        self as u32
    }
}

/// Chapter codec identifiers (`enum chapter_codec_id`).
pub const MATROSKA_CHAPTER_CODEC_NATIVE: u32 = 0;
pub const MATROSKA_CHAPTER_CODEC_DVD: u32 = 1;

/// Matroska chapter codec identifier (`chapter_codec_id`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum ChapterCodecId {
    #[default]
    Native = MATROSKA_CHAPTER_CODEC_NATIVE,
    Dvd = MATROSKA_CHAPTER_CODEC_DVD,
}

impl ChapterCodecId {
    /// Converts a raw chapter codec ID into `ChapterCodecId`.
    pub const fn from_raw(value: u32) -> Option<Self> {
        match value {
            MATROSKA_CHAPTER_CODEC_NATIVE => Some(Self::Native),
            MATROSKA_CHAPTER_CODEC_DVD => Some(Self::Dvd),
            _ => None,
        }
    }

    /// Returns the raw numeric chapter codec ID.
    pub const fn as_raw(self) -> u32 {
        self as u32
    }
}

/// Default Matroska TimecodeScale in nanoseconds (`MKVD_TIMECODESCALE`, 1 ms).
pub const MKVD_TIMECODESCALE: u64 = 1_000_000;

/// Maximum number of audio channels in VLC (`AOUT_CHAN_MAX` from `vlc_es.h`).
pub const AOUT_CHAN_MAX: usize = 15;

/// Track number type (`mkv_track_t::track_id_t`).
pub type TrackId = u32;

/// Chapter unique identifier (`chapter_uid`).
pub type ChapterUid = u64;

/// Opaque elementary stream output handle (`es_out_id_t *`).
pub type EsOutId = usize;

/// EBML element identifier wrapper (`EbmlId`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct EbmlId(pub u32);

impl EbmlId {
    pub const fn new(id: u32) -> Self {
        Self(id)
    }

    pub const fn value(self) -> u32 {
        self.0
    }
}

/// Error raised when a mandatory EBML child element without a default is missing
/// (`mkv::MissingMandatory`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MissingMandatory {
    pub type_name: String,
}

impl MissingMandatory {
    pub fn new(type_name: impl Into<String>) -> Self {
        Self {
            type_name: type_name.into(),
        }
    }
}

impl fmt::Display for MissingMandatory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "missing mandatory element without a default {}",
            self.type_name
        )
    }
}

impl std::error::Error for MissingMandatory {}

impl From<MissingMandatory> for VlcError {
    fn from(err: MissingMandatory) -> Self {
        Self::NotFound(err.to_string())
    }
}

/// Runtime EBML element interface for ID matching and checked downcasting.
pub trait EbmlElement {
    /// Returns this element's EBML ID.
    fn ebml_id(&self) -> EbmlId;

    /// Returns `true` if this element is a placeholder/dummy element (`IsDummy()`).
    fn is_dummy(&self) -> bool {
        false
    }

    /// Returns `&dyn Any` for checked downcasting.
    fn as_any(&self) -> &dyn Any;

    /// Returns `&mut dyn Any` for mutable checked downcasting.
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

/// Compile-time metadata associating a Rust type with its EBML ID and element name.
pub trait EbmlTyped: EbmlElement + 'static {
    const ID: EbmlId;
    const NAME: &'static str;
}

/// Container representing an `EbmlMaster` holding ordered child elements.
#[derive(Default)]
pub struct EbmlMaster {
    children: Vec<Box<dyn EbmlElement>>,
}

impl EbmlMaster {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, child: Box<dyn EbmlElement>) {
        self.children.push(child);
    }

    pub fn children(&self) -> &[Box<dyn EbmlElement>] {
        &self.children
    }

    pub fn len(&self) -> usize {
        self.children.len()
    }

    pub fn is_empty(&self) -> bool {
        self.children.is_empty()
    }

    /// Finds the first non-dummy child matching `id` (`FindFirstElt`).
    pub fn find_first_elt(&self, id: EbmlId) -> Option<(usize, &dyn EbmlElement)> {
        self.children
            .iter()
            .enumerate()
            .find(|(_, el)| el.ebml_id() == id && !el.is_dummy())
            .map(|(idx, el)| (idx, el.as_ref()))
    }

    /// Finds the next non-dummy child matching `id` strictly after `after_idx` (`FindNextElt`).
    pub fn find_next_elt(
        &self,
        id: EbmlId,
        after_idx: usize,
    ) -> Option<(usize, &dyn EbmlElement)> {
        let start = after_idx.saturating_add(1);
        if start >= self.children.len() {
            return None;
        }
        self.children
            .iter()
            .enumerate()
            .skip(start)
            .find(|(_, el)| el.ebml_id() == id && !el.is_dummy())
            .map(|(idx, el)| (idx, el.as_ref()))
    }
}

/// Equivalent of `MKV_IS_ID(el, C)`: checks non-null, matching EBML ID, and `!el.is_dummy()`.
pub fn mkv_is_id<T: EbmlTyped>(el: Option<&dyn EbmlElement>) -> bool {
    match el {
        Some(node) => node.ebml_id() == T::ID && !node.is_dummy(),
        None => false,
    }
}

/// Equivalent of `MKV_CHECKED_PTR_DECL_CONST(name, type, src)`.
pub fn mkv_checked_ref<T: EbmlTyped>(el: Option<&dyn EbmlElement>) -> Option<&T> {
    let node = el?;
    if node.ebml_id() == T::ID && !node.is_dummy() {
        node.as_any().downcast_ref::<T>()
    } else {
        None
    }
}

/// Equivalent of `MKV_CHECKED_PTR_DECL(name, type, src)`.
pub fn mkv_checked_mut<T: EbmlTyped>(el: Option<&mut dyn EbmlElement>) -> Option<&mut T> {
    let node = el?;
    if node.ebml_id() == T::ID && !node.is_dummy() {
        node.as_any_mut().downcast_mut::<T>()
    } else {
        None
    }
}

/// Equivalent of `GetMandatoryChild<Type>(Master)`.
pub fn get_mandatory_child<T: EbmlTyped>(master: &EbmlMaster) -> Result<&T, MissingMandatory> {
    find_child::<T>(master)
        .map(|(_, child)| child)
        .ok_or_else(|| MissingMandatory::new(T::NAME))
}

/// Equivalent of `FindChild<Type>(Master)`. Returns `(index, &T)` when found.
pub fn find_child<T: EbmlTyped>(master: &EbmlMaster) -> Option<(usize, &T)> {
    let (idx, el) = master.find_first_elt(T::ID)?;
    let typed = el.as_any().downcast_ref::<T>()?;
    Some((idx, typed))
}

/// Equivalent of `FindNextChild<Type>(Master, PastElt)`.
pub fn find_next_child<T: EbmlTyped>(
    master: &EbmlMaster,
    after_idx: usize,
) -> Option<(usize, &T)> {
    let (idx, el) = master.find_next_elt(T::ID, after_idx)?;
    let typed = el.as_any().downcast_ref::<T>()?;
    Some((idx, typed))
}

/// Self-contained stream I/O callback state (`vlc_stream_io_callback`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct StreamIoCallback {
    pub owner: bool,
    pub position: u64,
    pub size: Option<u64>,
}

impl StreamIoCallback {
    pub fn new(owner: bool) -> Self {
        Self {
            owner,
            position: 0,
            size: None,
        }
    }
}

/// Self-contained Matroska EBML stream wrapper (`matroska_iostream_c`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MatroskaIoStream {
    pub valid: bool,
}

impl MatroskaIoStream {
    pub fn new() -> Self {
        Self { valid: true }
    }
}

/// Lightweight handle representing a `matroska_segment_c` entry owned by `MatroskaStream`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MatroskaSegmentRef {
    pub uid: u64,
    pub b_preloaded: bool,
}

/// Matroska stream container (`matroska_stream_c`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MatroskaStream {
    pub io_callback: StreamIoCallback,
    pub estream: MatroskaIoStream,
    pub segments: Vec<MatroskaSegmentRef>,
}

impl MatroskaStream {
    /// Constructs a `MatroskaStream` (`matroska_stream_c(stream_t *s, bool owner)`).
    pub fn new(owner: bool) -> Self {
        Self {
            io_callback: StreamIoCallback::new(owner),
            estream: MatroskaIoStream::new(),
            segments: Vec::new(),
        }
    }

    /// Returns `true` if any attached segment is preloaded/in use (`matroska_stream_c::isUsed()`).
    pub fn is_used(&self) -> bool {
        self.segments.iter().any(|seg| seg.b_preloaded)
    }
}

/// Self-contained descriptor for chapter codec commands (`chapter_codec_cmds_c`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ChapterCodecCmds {
    pub codec_id: ChapterCodecId,
    pub private_data: Vec<u8>,
    pub commands: Vec<Vec<u8>>,
}

/// Predicate matching chapter codec commands (`chapter_cmd_match`).
pub type ChapterCmdMatch = Box<dyn Fn(&ChapterCodecCmds) -> bool>;

/// Track-private codec/container state interface (`mkv::PrivateTrackData`).
pub trait PrivateTrackData {
    /// Initializes private track state (`PrivateTrackData::Init()`).
    fn init(&mut self) -> bool {
        true
    }
}

/// Compression settings payload (`libmatroska::KaxContentCompSettings`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct KaxContentCompSettings {
    pub data: Vec<u8>,
}

impl KaxContentCompSettings {
    pub fn new(data: Vec<u8>) -> Self {
        Self { data }
    }
}

/// Elementary stream format descriptor (`es_format_t`) scoped to MKV track fields.
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub extra: Vec<u8>,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub language: Option<String>,
    pub description: Option<String>,
    pub video_width: u32,
    pub video_height: u32,
    pub audio_channels: u8,
    pub audio_rate: u32,
}

impl EsFormat {
    /// Initializes an `EsFormat` matching VLC's `es_format_Init` + `mkv_track_t` defaults.
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        let (audio_channels, audio_rate, language) = match cat {
            EsCategory::Audio => (1, 8000, Some("eng".to_string())),
            EsCategory::Video | EsCategory::Spu => (0, 0, Some("eng".to_string())),
            EsCategory::Unknown | EsCategory::Data => (0, 0, None),
        };
        Self {
            cat,
            codec,
            extra: Vec::new(),
            bitrate: 0,
            profile: -1,
            level: -1,
            language,
            description: None,
            video_width: 0,
            video_height: 0,
            audio_channels,
            audio_rate,
        }
    }
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::init(EsCategory::Unknown, VlcFourcc(0))
    }
}

/// Matroska track descriptor (`mkv::mkv_track_t`).
pub struct MkvTrack {
    pub b_default: bool,
    pub b_enabled: bool,
    pub b_forced: bool,
    pub i_number: TrackId,

    pub extra_data: Vec<u8>,

    pub codec: String,
    pub b_dts_only: bool,
    pub b_pts_only: bool,

    pub b_no_duration: bool,
    pub i_default_duration: VlcTick,
    pub f_timecodescale: f32,
    pub i_last_dts: VlcTick,
    /// Any block before this file position should be ignored.
    pub i_skip_until_fpos: u64,

    /* video */
    pub fmt: EsFormat,
    pub f_fps: f32,
    pub p_es: Option<EsOutId>,
    pub uncompressed_fourcc: VlcFourcc,

    /* audio */
    pub i_original_rate: u32,
    /// Number of channels requiring reordering.
    pub i_chans_to_reorder: u8,
    /// Channel mapping table (`pi_chan_table[AOUT_CHAN_MAX]`).
    pub pi_chan_table: [u8; AOUT_CHAN_MAX],

    /* Private track parameters */
    pub p_sys: Option<Box<dyn PrivateTrackData>>,

    pub b_discontinuity: bool,
    pub b_has_alpha: bool,

    /* informative */
    pub str_codec_name: String,

    /* encryption/compression */
    pub i_compression_type: i32,
    pub i_encoding_scope: u32,
    pub p_compression_data: Option<KaxContentCompSettings>,

    /* Matroska 4 new elements used by Opus */
    pub i_seek_preroll: VlcTick,
    pub i_codec_delay: VlcTick,
}

impl MkvTrack {
    /// Creates a new `MkvTrack` with defaults matching `mkv_track_t::mkv_track_t(es_cat)`.
    pub fn new(es_cat: EsCategory) -> Self {
        Self {
            b_default: true,
            b_enabled: true,
            b_forced: false,
            i_number: 0,
            extra_data: Vec::new(),
            codec: String::new(),
            b_dts_only: false,
            b_pts_only: false,
            b_no_duration: false,
            i_default_duration: 0,
            f_timecodescale: 1.0,
            i_last_dts: VLC_TICK_INVALID,
            i_skip_until_fpos: u64::MAX,
            fmt: EsFormat::init(es_cat, VlcFourcc(0)),
            f_fps: 0.0,
            p_es: None,
            uncompressed_fourcc: VlcFourcc(0),
            i_original_rate: 0,
            i_chans_to_reorder: 0,
            pi_chan_table: [0; AOUT_CHAN_MAX],
            p_sys: None,
            b_discontinuity: false,
            b_has_alpha: false,
            str_codec_name: String::new(),
            i_compression_type: MATROSKA_COMPRESSION_NONE,
            i_encoding_scope: MATROSKA_ENCODING_SCOPE_ALL_FRAMES,
            p_compression_data: None,
            i_seek_preroll: 0,
            i_codec_delay: 0,
        }
    }

    /// Returns the length of track extra data (`i_extra_data`).
    pub fn extra_data_len(&self) -> usize {
        self.extra_data.len()
    }

    /// Initializes `p_sys` if present, returning `true` if absent or initialization succeeded.
    pub fn init_private(&mut self) -> bool {
        match self.p_sys.as_mut() {
            Some(sys) => sys.init(),
            None => true,
        }
    }

    /// Returns the typed `MatroskaCompression` enum for `i_compression_type`, if recognized.
    pub const fn compression_type(&self) -> Option<MatroskaCompression> {
        MatroskaCompression::from_raw(self.i_compression_type)
    }
}

impl fmt::Debug for MkvTrack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MkvTrack")
            .field("b_default", &self.b_default)
            .field("b_enabled", &self.b_enabled)
            .field("b_forced", &self.b_forced)
            .field("i_number", &self.i_number)
            .field("extra_data_len", &self.extra_data.len())
            .field("codec", &self.codec)
            .field("b_dts_only", &self.b_dts_only)
            .field("b_pts_only", &self.b_pts_only)
            .field("b_no_duration", &self.b_no_duration)
            .field("i_default_duration", &self.i_default_duration)
            .field("f_timecodescale", &self.f_timecodescale)
            .field("i_last_dts", &self.i_last_dts)
            .field("i_skip_until_fpos", &self.i_skip_until_fpos)
            .field("fmt", &self.fmt)
            .field("f_fps", &self.f_fps)
            .field("p_es", &self.p_es)
            .field("uncompressed_fourcc", &self.uncompressed_fourcc)
            .field("i_original_rate", &self.i_original_rate)
            .field("i_chans_to_reorder", &self.i_chans_to_reorder)
            .field("pi_chan_table", &self.pi_chan_table)
            .field("has_private_data", &self.p_sys.is_some())
            .field("b_discontinuity", &self.b_discontinuity)
            .field("b_has_alpha", &self.b_has_alpha)
            .field("str_codec_name", &self.str_codec_name)
            .field("i_compression_type", &self.i_compression_type)
            .field("i_encoding_scope", &self.i_encoding_scope)
            .field("p_compression_data", &self.p_compression_data)
            .field("i_seek_preroll", &self.i_seek_preroll)
            .field("i_codec_delay", &self.i_codec_delay)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Eq)]
    struct DummyElt {
        id: EbmlId,
        dummy: bool,
        val: u32,
    }

    impl EbmlElement for DummyElt {
        fn ebml_id(&self) -> EbmlId {
            self.id
        }

        fn is_dummy(&self) -> bool {
            self.dummy
        }

        fn as_any(&self) -> &dyn Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
    }

    impl EbmlTyped for DummyElt {
        const ID: EbmlId = EbmlId::new(0xAE);
        const NAME: &'static str = "KaxTrackEntry";
    }

    struct OtherElt;

    impl EbmlElement for OtherElt {
        fn ebml_id(&self) -> EbmlId {
            Self::ID
        }

        fn as_any(&self) -> &dyn Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
    }

    impl EbmlTyped for OtherElt {
        const ID: EbmlId = EbmlId::new(0xD7);
        const NAME: &'static str = "KaxTrackNumber";
    }

    struct TestPrivate {
        ready: bool,
    }

    impl PrivateTrackData for TestPrivate {
        fn init(&mut self) -> bool {
            self.ready = true;
            true
        }
    }

    #[test]
    fn constants_and_enums_match_upstream() {
        assert_eq!(MKVD_TIMECODESCALE, 1_000_000);
        assert_eq!(AOUT_CHAN_MAX, 15);
        assert_eq!(
            MatroskaCompression::from_raw(MATROSKA_COMPRESSION_NONE),
            Some(MatroskaCompression::None)
        );
        assert_eq!(
            MatroskaCompression::from_raw(MATROSKA_COMPRESSION_HEADER),
            Some(MatroskaCompression::Header)
        );
        assert_eq!(MatroskaCompression::from_raw(99), None);
        assert_eq!(
            ChapterCodecId::from_raw(MATROSKA_CHAPTER_CODEC_DVD),
            Some(ChapterCodecId::Dvd)
        );
        assert_eq!(
            MatroskaEncodingScope::from_raw(MATROSKA_ENCODING_SCOPE_PRIVATE),
            Some(MatroskaEncodingScope::Private)
        );
    }

    #[test]
    fn track_defaults_match_vlc_constructor() {
        let audio = MkvTrack::new(EsCategory::Audio);
        assert!(audio.b_default);
        assert!(audio.b_enabled);
        assert!(!audio.b_forced);
        assert_eq!(audio.f_timecodescale, 1.0);
        assert_eq!(audio.i_last_dts, VLC_TICK_INVALID);
        assert_eq!(audio.i_skip_until_fpos, u64::MAX);
        assert_eq!(audio.i_compression_type, MATROSKA_COMPRESSION_NONE);
        assert_eq!(audio.i_encoding_scope, MATROSKA_ENCODING_SCOPE_ALL_FRAMES);
        assert_eq!(audio.fmt.audio_channels, 1);
        assert_eq!(audio.fmt.audio_rate, 8000);
        assert_eq!(audio.fmt.language.as_deref(), Some("eng"));

        let data = MkvTrack::new(EsCategory::Data);
        assert_eq!(data.fmt.language, None);
    }

    #[test]
    fn ebml_master_checked_lookup_and_mandatory_error() {
        let mut master = EbmlMaster::new();
        assert_eq!(
            get_mandatory_child::<DummyElt>(&master),
            Err(MissingMandatory::new("KaxTrackEntry"))
        );

        // Dummy element must be skipped by MKV_IS_ID / FindChild / GetMandatoryChild.
        master.push(Box::new(DummyElt {
            id: DummyElt::ID,
            dummy: true,
            val: 1,
        }));
        assert!(get_mandatory_child::<DummyElt>(&master).is_err());

        master.push(Box::new(OtherElt));
        master.push(Box::new(DummyElt {
            id: DummyElt::ID,
            dummy: false,
            val: 42,
        }));
        master.push(Box::new(DummyElt {
            id: DummyElt::ID,
            dummy: false,
            val: 84,
        }));

        let (idx1, first) = find_child::<DummyElt>(&master).expect("first real DummyElt");
        assert_eq!(first.val, 42);
        let (_, second) = find_next_child::<DummyElt>(&master, idx1).expect("second DummyElt");
        assert_eq!(second.val, 84);
        assert!(mkv_is_id::<OtherElt>(Some(master.children()[1].as_ref())));
        assert!(mkv_checked_ref::<DummyElt>(Some(master.children()[2].as_ref())).is_some());
    }

    #[test]
    fn matroska_stream_usage_and_private_track_init() {
        let mut stream = MatroskaStream::new(true);
        assert!(!stream.is_used());
        stream.segments.push(MatroskaSegmentRef {
            uid: 1,
            b_preloaded: false,
        });
        assert!(!stream.is_used());
        stream.segments.push(MatroskaSegmentRef {
            uid: 2,
            b_preloaded: true,
        });
        assert!(stream.is_used());

        let mut track = MkvTrack::new(EsCategory::Video);
        assert!(track.init_private());
        track.p_sys = Some(Box::new(TestPrivate { ready: false }));
        assert!(track.init_private());
    }
}
