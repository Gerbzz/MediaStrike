//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/os-integration/iTunes.h`.
//!
//! Copyright (C) 2013-2014 VLC authors and VideoLAN
//!
//! This program is free software; you can redistribute it and/or modify
//! it under the terms of the GNU General Public License as published by
//! the Free Software Foundation; either version 2 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
//! GNU General Public License for more details.
//!
//! You should have received a copy of the GNU General Public License
//! along with this program; if not, write to the Free Software
//! Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.
//!
//! Upstream file: `modules/gui/macosx/os-integration/iTunes.h`

use std::fmt;

use crate::prelude::*;

/// Encodes an Apple Carbon `FourCharCode` / `OSType` (big-endian 4-byte literal) as a `u32`.
pub const fn apple_fourcc(bytes: [u8; 4]) -> u32 {
    u32::from_be_bytes(bytes)
}

/// Decodes a big-endian Apple `FourCharCode` into its 4-byte ASCII representation.
pub const fn apple_fourcc_bytes(code: u32) -> [u8; 4] {
    code.to_be_bytes()
}

/// Converts a big-endian Apple `FourCharCode` into a [`VlcFourcc`].
pub const fn vlc_fourcc_from_apple(code: u32) -> VlcFourcc {
    VlcFourcc::from_bytes(code.to_be_bytes())
}

/// Converts a [`VlcFourcc`] into a big-endian Apple `FourCharCode`.
pub const fn apple_from_vlc_fourcc(fourcc: VlcFourcc) -> u32 {
    u32::from_be_bytes(fourcc.to_bytes())
}

/// Lightweight pure-Rust representation of AppKit `NSPoint`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// Lightweight pure-Rust representation of AppKit `NSSize`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Lightweight pure-Rust representation of AppKit `NSRect`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }
}

/// Lightweight pure-Rust representation of Foundation `NSDate` (seconds since Unix epoch).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct NsDate {
    pub timestamp_sec: f64,
}

impl NsDate {
    pub const fn from_unix_seconds(timestamp_sec: f64) -> Self {
        Self { timestamp_sec }
    }
}

/// Lightweight reference placeholder for ScriptingBridge `SBObject` targets.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SbObjectRef {
    pub object_id: Option<isize>,
    pub persistent_id: Option<String>,
    pub class_name: String,
}

impl SbObjectRef {
    pub fn new(class_name: impl Into<String>) -> Self {
        Self {
            object_id: None,
            persistent_id: None,
            class_name: class_name.into(),
        }
    }

    pub fn with_id(class_name: impl Into<String>, object_id: isize) -> Self {
        Self {
            object_id: Some(object_id),
            persistent_id: None,
            class_name: class_name.into(),
        }
    }
}

/// Print kind (`enum iTunesEKnd`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum ITunesEKnd {
    /// A basic listing of tracks within a playlist (`'kTrk'`).
    TrackListing = apple_fourcc(*b"kTrk"),
    /// A listing of a playlist grouped by album (`'kAlb'`).
    AlbumListing = apple_fourcc(*b"kAlb"),
    /// A printout of the playlist for jewel case inserts (`'kCDi'`).
    CdInsert = apple_fourcc(*b"kCDi"),
}

impl ITunesEKnd {
    pub const fn code(self) -> u32 {
        self as u32
    }

    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            x if x == Self::TrackListing as u32 => Some(Self::TrackListing),
            x if x == Self::AlbumListing as u32 => Some(Self::AlbumListing),
            x if x == Self::CdInsert as u32 => Some(Self::CdInsert),
            _ => None,
        }
    }
}

impl TryFrom<u32> for ITunesEKnd {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_code(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid iTunesEKnd code: 0x{value:08x}")))
    }
}

/// PostScript error handling mode (`enum iTunesEnum`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum ITunesEnum {
    /// Standard PostScript error handling (`'lwst'`).
    Standard = apple_fourcc(*b"lwst"),
    /// Print a detailed report of PostScript errors (`'lwdt'`).
    Detailed = apple_fourcc(*b"lwdt"),
}

impl ITunesEnum {
    pub const fn code(self) -> u32 {
        self as u32
    }

    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            x if x == Self::Standard as u32 => Some(Self::Standard),
            x if x == Self::Detailed as u32 => Some(Self::Detailed),
            _ => None,
        }
    }
}

impl TryFrom<u32> for ITunesEnum {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_code(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid iTunesEnum code: 0x{value:08x}")))
    }
}

/// Player playback state (`enum iTunesEPlS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u32)]
pub enum ITunesEPlS {
    /// Playback stopped (`'kPSS'`).
    #[default]
    Stopped = apple_fourcc(*b"kPSS"),
    /// Playing (`'kPSP'`).
    Playing = apple_fourcc(*b"kPSP"),
    /// Paused (`'kPSp'`).
    Paused = apple_fourcc(*b"kPSp"),
    /// Fast-forwarding (`'kPSF'`).
    FastForwarding = apple_fourcc(*b"kPSF"),
    /// Rewinding (`'kPSR'`).
    Rewinding = apple_fourcc(*b"kPSR"),
}

impl ITunesEPlS {
    pub const fn code(self) -> u32 {
        self as u32
    }

    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            x if x == Self::Stopped as u32 => Some(Self::Stopped),
            x if x == Self::Playing as u32 => Some(Self::Playing),
            x if x == Self::Paused as u32 => Some(Self::Paused),
            x if x == Self::FastForwarding as u32 => Some(Self::FastForwarding),
            x if x == Self::Rewinding as u32 => Some(Self::Rewinding),
            _ => None,
        }
    }
}

impl TryFrom<u32> for ITunesEPlS {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_code(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid iTunesEPlS code: 0x{value:08x}")))
    }
}

/// Playback repeat mode (`enum iTunesERpt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u32)]
pub enum ITunesERpt {
    /// Repeat off (`'kRpO'`).
    #[default]
    Off = apple_fourcc(*b"kRpO"),
    /// Repeat one (`'kRp1'`).
    One = apple_fourcc(*b"kRp1"),
    /// Repeat all (`'kAll'`).
    All = apple_fourcc(*b"kAll"),
}

impl ITunesERpt {
    pub const fn code(self) -> u32 {
        self as u32
    }

    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            x if x == Self::Off as u32 => Some(Self::Off),
            x if x == Self::One as u32 => Some(Self::One),
            x if x == Self::All as u32 => Some(Self::All),
            _ => None,
        }
    }
}

impl TryFrom<u32> for ITunesERpt {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_code(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid iTunesERpt code: 0x{value:08x}")))
    }
}

/// Visual plug-in display size (`enum iTunesEVSz`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u32)]
pub enum ITunesEVSz {
    /// Small visual size (`'kVSS'`).
    Small = apple_fourcc(*b"kVSS"),
    /// Medium visual size (`'kVSM'`).
    #[default]
    Medium = apple_fourcc(*b"kVSM"),
    /// Large visual size (`'kVSL'`).
    Large = apple_fourcc(*b"kVSL"),
}

impl ITunesEVSz {
    pub const fn code(self) -> u32 {
        self as u32
    }

    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            x if x == Self::Small as u32 => Some(Self::Small),
            x if x == Self::Medium as u32 => Some(Self::Medium),
            x if x == Self::Large as u32 => Some(Self::Large),
            _ => None,
        }
    }
}

impl TryFrom<u32> for ITunesEVSz {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_code(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid iTunesEVSz code: 0x{value:08x}")))
    }
}

/// Music source kind (`enum iTunesESrc`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u32)]
pub enum ITunesESrc {
    /// Local library (`'kLib'`).
    Library = apple_fourcc(*b"kLib"),
    /// iPod device (`'kPod'`).
    IPod = apple_fourcc(*b"kPod"),
    /// Audio CD (`'kACD'`).
    AudioCD = apple_fourcc(*b"kACD"),
    /// MP3 CD (`'kMCD'`).
    MP3CD = apple_fourcc(*b"kMCD"),
    /// Radio tuner (`'kTun'`).
    RadioTuner = apple_fourcc(*b"kTun"),
    /// Shared library (`'kShd'`).
    SharedLibrary = apple_fourcc(*b"kShd"),
    /// Unknown source (`'kUnk'`).
    #[default]
    Unknown = apple_fourcc(*b"kUnk"),
}

impl ITunesESrc {
    pub const fn code(self) -> u32 {
        self as u32
    }

    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            x if x == Self::Library as u32 => Some(Self::Library),
            x if x == Self::IPod as u32 => Some(Self::IPod),
            x if x == Self::AudioCD as u32 => Some(Self::AudioCD),
            x if x == Self::MP3CD as u32 => Some(Self::MP3CD),
            x if x == Self::RadioTuner as u32 => Some(Self::RadioTuner),
            x if x == Self::SharedLibrary as u32 => Some(Self::SharedLibrary),
            x if x == Self::Unknown as u32 => Some(Self::Unknown),
            _ => None,
        }
    }
}

impl TryFrom<u32> for ITunesESrc {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_code(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid iTunesESrc code: 0x{value:08x}")))
    }
}

/// Playlist search scope (`enum iTunesESrA`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u32)]
pub enum ITunesESrA {
    /// Albums only (`'kSrL'`).
    Albums = apple_fourcc(*b"kSrL"),
    /// All text fields (`'kAll'`).
    #[default]
    All = apple_fourcc(*b"kAll"),
    /// Artists only (`'kSrR'`).
    Artists = apple_fourcc(*b"kSrR"),
    /// Composers only (`'kSrC'`).
    Composers = apple_fourcc(*b"kSrC"),
    /// Visible text fields (`'kSrV'`).
    Displayed = apple_fourcc(*b"kSrV"),
    /// Song names only (`'kSrS'`).
    Songs = apple_fourcc(*b"kSrS"),
}

impl ITunesESrA {
    pub const fn code(self) -> u32 {
        self as u32
    }

    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            x if x == Self::Albums as u32 => Some(Self::Albums),
            x if x == Self::All as u32 => Some(Self::All),
            x if x == Self::Artists as u32 => Some(Self::Artists),
            x if x == Self::Composers as u32 => Some(Self::Composers),
            x if x == Self::Displayed as u32 => Some(Self::Displayed),
            x if x == Self::Songs as u32 => Some(Self::Songs),
            _ => None,
        }
    }
}

impl TryFrom<u32> for ITunesESrA {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_code(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid iTunesESrA code: 0x{value:08x}")))
    }
}

/// Special playlist kind (`enum iTunesESpK`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u32)]
pub enum ITunesESpK {
    #[default]
    None = apple_fourcc(*b"kNon"),
    Books = apple_fourcc(*b"kSpA"),
    Folder = apple_fourcc(*b"kSpF"),
    Genius = apple_fourcc(*b"kSpG"),
    ITunesU = apple_fourcc(*b"kSpU"),
    Library = apple_fourcc(*b"kSpL"),
    Movies = apple_fourcc(*b"kSpI"),
    Music = apple_fourcc(*b"kSpZ"),
    Podcasts = apple_fourcc(*b"kSpP"),
    PurchasedMusic = apple_fourcc(*b"kSpM"),
    TVShows = apple_fourcc(*b"kSpT"),
}

impl ITunesESpK {
    pub const fn code(self) -> u32 {
        self as u32
    }

    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            x if x == Self::None as u32 => Some(Self::None),
            x if x == Self::Books as u32 => Some(Self::Books),
            x if x == Self::Folder as u32 => Some(Self::Folder),
            x if x == Self::Genius as u32 => Some(Self::Genius),
            x if x == Self::ITunesU as u32 => Some(Self::ITunesU),
            x if x == Self::Library as u32 => Some(Self::Library),
            x if x == Self::Movies as u32 => Some(Self::Movies),
            x if x == Self::Music as u32 => Some(Self::Music),
            x if x == Self::Podcasts as u32 => Some(Self::Podcasts),
            x if x == Self::PurchasedMusic as u32 => Some(Self::PurchasedMusic),
            x if x == Self::TVShows as u32 => Some(Self::TVShows),
            _ => None,
        }
    }
}

impl TryFrom<u32> for ITunesESpK {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_code(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid iTunesESpK code: 0x{value:08x}")))
    }
}

/// Video track kind (`enum iTunesEVdK`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u32)]
pub enum ITunesEVdK {
    /// Not a video or unknown video kind (`'kNon'`).
    #[default]
    None = apple_fourcc(*b"kNon"),
    /// Movie track (`'kVdM'`).
    Movie = apple_fourcc(*b"kVdM"),
    /// Music video track (`'kVdV'`).
    MusicVideo = apple_fourcc(*b"kVdV"),
    /// TV show track (`'kVdT'`).
    TVShow = apple_fourcc(*b"kVdT"),
}

impl ITunesEVdK {
    pub const fn code(self) -> u32 {
        self as u32
    }

    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            x if x == Self::None as u32 => Some(Self::None),
            x if x == Self::Movie as u32 => Some(Self::Movie),
            x if x == Self::MusicVideo as u32 => Some(Self::MusicVideo),
            x if x == Self::TVShow as u32 => Some(Self::TVShow),
            _ => None,
        }
    }
}

impl TryFrom<u32> for ITunesEVdK {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_code(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid iTunesEVdK code: 0x{value:08x}")))
    }
}

/// Rating kind (`enum iTunesERtK`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[repr(u32)]
pub enum ITunesERtK {
    /// User-specified rating (`'kRtU'`).
    #[default]
    User = apple_fourcc(*b"kRtU"),
    /// iTunes-computed rating (`'kRtC'`).
    Computed = apple_fourcc(*b"kRtC"),
}

impl ITunesERtK {
    pub const fn code(self) -> u32 {
        self as u32
    }

    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            x if x == Self::User as u32 => Some(Self::User),
            x if x == Self::Computed as u32 => Some(Self::Computed),
            _ => None,
        }
    }
}

impl TryFrom<u32> for ITunesERtK {
    type Error = VlcError;

    fn try_from(value: u32) -> VlcResult<Self> {
        Self::from_code(value)
            .ok_or_else(|| VlcError::InvalidArg(format!("invalid iTunesERtK code: 0x{value:08x}")))
    }
}

impl fmt::Display for ITunesEPlS {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Stopped => "stopped",
            Self::Playing => "playing",
            Self::Paused => "paused",
            Self::FastForwarding => "fast-forwarding",
            Self::Rewinding => "rewinding",
        };
        f.write_str(label)
    }
}

/// Common ScriptingBridge `SBObject` lifecycle commands shared by iTunes objects.
pub trait ITunesSbObject {
    fn print_print_dialog(
        &self,
        _print_dialog: bool,
        _with_properties: Option<&ITunesPrintSettings>,
        _kind: ITunesEKnd,
        _theme: &str,
    ) -> VlcResult<()> {
        Ok(())
    }

    fn close(&mut self) -> VlcResult<()> {
        Ok(())
    }

    fn delete(&mut self) -> VlcResult<()> {
        Ok(())
    }

    fn duplicate_to(&self, to: &SbObjectRef) -> VlcResult<SbObjectRef> {
        Ok(to.clone())
    }

    fn exists(&self) -> bool {
        true
    }

    fn open(&mut self) -> VlcResult<()> {
        Ok(())
    }

    fn play_once(&mut self, _once: bool) -> VlcResult<()> {
        Ok(())
    }
}

/// Standard Suite print settings (`@interface iTunesPrintSettings : SBObject`).
#[derive(Debug, Clone, PartialEq)]
pub struct ITunesPrintSettings {
    /// The number of copies of a document to be printed.
    pub copies: isize,
    /// Should printed copies be collated?
    pub collating: bool,
    /// The first page of the document to be printed.
    pub starting_page: isize,
    /// The last page of the document to be printed.
    pub ending_page: isize,
    /// Number of logical pages laid across a physical page.
    pub pages_across: isize,
    /// Number of logical pages laid out down a physical page.
    pub pages_down: isize,
    /// How errors are handled.
    pub error_handling: ITunesEnum,
    /// The time at which the desktop printer should print the document.
    pub requested_print_time: Option<NsDate>,
    /// Printer-specific options.
    pub printer_features: Vec<String>,
    /// For fax number.
    pub fax_number: String,
    /// For target printer.
    pub target_printer: String,
    pub exists_flag: bool,
}

impl Default for ITunesPrintSettings {
    fn default() -> Self {
        Self {
            copies: 1,
            collating: true,
            starting_page: 1,
            ending_page: 1,
            pages_across: 1,
            pages_down: 1,
            error_handling: ITunesEnum::Standard,
            requested_print_time: None,
            printer_features: Vec::new(),
            fax_number: String::new(),
            target_printer: String::new(),
            exists_flag: true,
        }
    }
}

impl ITunesSbObject for ITunesPrintSettings {
    fn exists(&self) -> bool {
        self.exists_flag
    }
}

/// Base iTunes item (`@interface iTunesItem : SBObject`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesItem {
    /// The container of the item.
    pub container: Option<SbObjectRef>,
    /// The id of the item (`- (NSInteger) id`).
    pub id: isize,
    /// The index of the item in internal application order.
    pub index: isize,
    /// The name of the item.
    pub name: String,
    /// The id of the item as a hexadecimal string. Does not change over time.
    pub persistent_id: String,
    pub exists_flag: bool,
    pub revealed: bool,
}

impl ITunesItem {
    pub fn new(id: isize, index: isize, name: impl Into<String>, persistent_id: impl Into<String>) -> Self {
        Self {
            container: None,
            id,
            index,
            name: name.into(),
            persistent_id: persistent_id.into(),
            exists_flag: true,
            revealed: false,
        }
    }

    /// Reveal and select a track or playlist (`- (void) reveal`).
    pub fn reveal(&mut self) {
        self.revealed = true;
    }
}

impl ITunesSbObject for ITunesItem {
    fn exists(&self) -> bool {
        self.exists_flag
    }
}

/// A piece of art within a track (`@interface iTunesArtwork : iTunesItem`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesArtwork {
    pub item: ITunesItem,
    /// Data for this artwork, in the form of a picture (`NSImage *`).
    pub data: Vec<u8>,
    /// Description of artwork as a string (`objectDescription`).
    pub object_description: String,
    /// Was this artwork downloaded by iTunes?
    pub downloaded: bool,
    /// The data format for this piece of artwork (`NSNumber *`).
    pub format: Option<u32>,
    /// Kind or purpose of this piece of artwork.
    pub kind: isize,
    /// Data for this artwork, in original format (`NSData *`).
    pub raw_data: Vec<u8>,
}

/// Converts a track to a specific file format (`@interface iTunesEncoder : iTunesItem`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesEncoder {
    pub item: ITunesItem,
    /// The data format created by the encoder.
    pub format: String,
}

/// Equalizer preset configuration (`@interface iTunesEQPreset : iTunesItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct ITunesEQPreset {
    pub item: ITunesItem,
    /// Equalizer 32 Hz band level (-12.0 dB to +12.0 dB).
    pub band1: f64,
    /// Equalizer 64 Hz band level (-12.0 dB to +12.0 dB).
    pub band2: f64,
    /// Equalizer 125 Hz band level (-12.0 dB to +12.0 dB).
    pub band3: f64,
    /// Equalizer 250 Hz band level (-12.0 dB to +12.0 dB).
    pub band4: f64,
    /// Equalizer 500 Hz band level (-12.0 dB to +12.0 dB).
    pub band5: f64,
    /// Equalizer 1 kHz band level (-12.0 dB to +12.0 dB).
    pub band6: f64,
    /// Equalizer 2 kHz band level (-12.0 dB to +12.0 dB).
    pub band7: f64,
    /// Equalizer 4 kHz band level (-12.0 dB to +12.0 dB).
    pub band8: f64,
    /// Equalizer 8 kHz band level (-12.0 dB to +12.0 dB).
    pub band9: f64,
    /// Equalizer 16 kHz band level (-12.0 dB to +12.0 dB).
    pub band10: f64,
    /// Can this preset be modified?
    pub modifiable: bool,
    /// Equalizer preamp level (-12.0 dB to +12.0 dB).
    pub preamp: f64,
    /// Should tracks which refer to this preset be updated when renamed or deleted?
    pub update_tracks: bool,
}

impl Default for ITunesEQPreset {
    fn default() -> Self {
        Self {
            item: ITunesItem::default(),
            band1: 0.0,
            band2: 0.0,
            band3: 0.0,
            band4: 0.0,
            band5: 0.0,
            band6: 0.0,
            band7: 0.0,
            band8: 0.0,
            band9: 0.0,
            band10: 0.0,
            modifiable: true,
            preamp: 0.0,
            update_tracks: true,
        }
    }
}

impl ITunesEQPreset {
    pub const MIN_DB: f64 = -12.0;
    pub const MAX_DB: f64 = 12.0;

    /// Clamps a band or preamp gain in decibels to `[-12.0, +12.0]`.
    pub fn clamp_db(value: f64) -> f64 {
        if value.is_nan() {
            0.0
        } else {
            value.clamp(Self::MIN_DB, Self::MAX_DB)
        }
    }

    /// Returns all 10 equalizer band levels from 32 Hz to 16 kHz.
    pub const fn bands(&self) -> [f64; 10] {
        [
            self.band1,
            self.band2,
            self.band3,
            self.band4,
            self.band5,
            self.band6,
            self.band7,
            self.band8,
            self.band9,
            self.band10,
        ]
    }

    /// Sets all 10 equalizer band levels, clamping each to `[-12.0, +12.0]`, if `modifiable`.
    pub fn set_bands(&mut self, gains: [f64; 10]) -> VlcResult<()> {
        if !self.modifiable {
            return Err(VlcError::Unsupported("EQ preset is read-only".into()));
        }
        self.band1 = Self::clamp_db(gains[0]);
        self.band2 = Self::clamp_db(gains[1]);
        self.band3 = Self::clamp_db(gains[2]);
        self.band4 = Self::clamp_db(gains[3]);
        self.band5 = Self::clamp_db(gains[4]);
        self.band6 = Self::clamp_db(gains[5]);
        self.band7 = Self::clamp_db(gains[6]);
        self.band8 = Self::clamp_db(gains[7]);
        self.band9 = Self::clamp_db(gains[8]);
        self.band10 = Self::clamp_db(gains[9]);
        Ok(())
    }

    /// Sets the preamp level, clamping to `[-12.0, +12.0]`, if `modifiable`.
    pub fn set_preamp(&mut self, db: f64) -> VlcResult<()> {
        if !self.modifiable {
            return Err(VlcError::Unsupported("EQ preset is read-only".into()));
        }
        self.preamp = Self::clamp_db(db);
        Ok(())
    }
}

/// Playable audio/video track (`@interface iTunesTrack : iTunesItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct ITunesTrack {
    pub item: ITunesItem,
    pub artworks: Vec<ITunesArtwork>,
    pub album: String,
    pub album_artist: String,
    /// Album rating (0 to 100).
    pub album_rating: isize,
    pub album_rating_kind: ITunesERtK,
    pub artist: String,
    /// Bit rate in kbps.
    pub bit_rate: isize,
    /// Bookmark time in seconds.
    pub bookmark: f64,
    pub bookmarkable: bool,
    /// Tempo in beats per minute.
    pub bpm: isize,
    pub category: String,
    pub comment: String,
    pub compilation: bool,
    pub composer: String,
    /// Common unique database ID shared across playlists.
    pub database_id: isize,
    pub date_added: Option<NsDate>,
    pub object_description: String,
    pub disc_count: isize,
    pub disc_number: isize,
    /// Length of the track in seconds.
    pub duration: f64,
    /// Is this track checked for playback?
    pub enabled: bool,
    pub episode_id: String,
    pub episode_number: isize,
    /// Name of the EQ preset for this track.
    pub eq: String,
    /// Stop time in seconds.
    pub finish: f64,
    pub gapless: bool,
    pub genre: String,
    pub grouping: String,
    /// Text description of the track kind.
    pub kind: String,
    pub long_description: String,
    pub lyrics: String,
    pub modification_date: Option<NsDate>,
    pub played_count: isize,
    pub played_date: Option<NsDate>,
    pub podcast: bool,
    /// Track rating (0 to 100).
    pub rating: isize,
    pub rating_kind: ITunesERtK,
    pub release_date: Option<NsDate>,
    /// Sample rate in Hz.
    pub sample_rate: isize,
    pub season_number: isize,
    pub shufflable: bool,
    pub skipped_count: isize,
    pub skipped_date: Option<NsDate>,
    pub show: String,
    pub sort_album: String,
    pub sort_artist: String,
    pub sort_album_artist: String,
    pub sort_name: String,
    pub sort_composer: String,
    pub sort_show: String,
    /// Size of the track in bytes.
    pub size: isize,
    /// Start time in seconds.
    pub start: f64,
    /// Length of the track in `MM:SS` format.
    pub time: String,
    pub track_count: isize,
    pub track_number: isize,
    pub unplayed: bool,
    pub video_kind: ITunesEVdK,
    /// Relative volume adjustment (`-100` to `100` percent).
    pub volume_adjustment: isize,
    pub year: isize,
}

impl Default for ITunesTrack {
    fn default() -> Self {
        Self {
            item: ITunesItem::default(),
            artworks: Vec::new(),
            album: String::new(),
            album_artist: String::new(),
            album_rating: 0,
            album_rating_kind: ITunesERtK::User,
            artist: String::new(),
            bit_rate: 0,
            bookmark: 0.0,
            bookmarkable: false,
            bpm: 0,
            category: String::new(),
            comment: String::new(),
            compilation: false,
            composer: String::new(),
            database_id: 0,
            date_added: None,
            object_description: String::new(),
            disc_count: 0,
            disc_number: 0,
            duration: 0.0,
            enabled: true,
            episode_id: String::new(),
            episode_number: 0,
            eq: String::new(),
            finish: 0.0,
            gapless: false,
            genre: String::new(),
            grouping: String::new(),
            kind: String::new(),
            long_description: String::new(),
            lyrics: String::new(),
            modification_date: None,
            played_count: 0,
            played_date: None,
            podcast: false,
            rating: 0,
            rating_kind: ITunesERtK::User,
            release_date: None,
            sample_rate: 0,
            season_number: 0,
            shufflable: true,
            skipped_count: 0,
            skipped_date: None,
            show: String::new(),
            sort_album: String::new(),
            sort_artist: String::new(),
            sort_album_artist: String::new(),
            sort_name: String::new(),
            sort_composer: String::new(),
            sort_show: String::new(),
            size: 0,
            start: 0.0,
            time: String::from("0:00"),
            track_count: 0,
            track_number: 0,
            unplayed: true,
            video_kind: ITunesEVdK::None,
            volume_adjustment: 0,
            year: 0,
        }
    }
}

impl ITunesTrack {
    /// Converts `duration` (in seconds) to a [`VlcTick`] (`CLOCK_FREQ = 1_000_000`).
    pub fn duration_tick(&self) -> VlcTick {
        if !self.duration.is_finite() || self.duration <= 0.0 {
            VLC_TICK_INVALID
        } else {
            (self.duration * CLOCK_FREQ as f64).round() as VlcTick
        }
    }

    /// Exports core track tags into a [`VlcMeta`] map.
    pub fn to_vlc_meta(&self) -> VlcMeta {
        let mut meta = VlcMeta::new();
        if !self.item.name.is_empty() {
            meta.set("title", self.item.name.as_str());
        }
        if !self.artist.is_empty() {
            meta.set("artist", self.artist.as_str());
        }
        if !self.album.is_empty() {
            meta.set("album", self.album.as_str());
        }
        if !self.album_artist.is_empty() {
            meta.set("album_artist", self.album_artist.as_str());
        }
        if !self.genre.is_empty() {
            meta.set("genre", self.genre.as_str());
        }
        if !self.comment.is_empty() {
            meta.set("description", self.comment.as_str());
        }
        if self.track_number > 0 {
            meta.set("track_number", self.track_number.to_string());
        }
        if self.track_count > 0 {
            meta.set("track_total", self.track_count.to_string());
        }
        if self.disc_number > 0 {
            meta.set("disc_number", self.disc_number.to_string());
        }
        if self.disc_count > 0 {
            meta.set("disc_total", self.disc_count.to_string());
        }
        if self.year > 0 {
            meta.set("date", self.year.to_string());
        }
        meta
    }

    fn matches_query(&self, needle_lower: &str, scope: ITunesESrA) -> bool {
        let contains = |haystack: &str| haystack.to_ascii_lowercase().contains(needle_lower);
        match scope {
            ITunesESrA::Songs => contains(&self.item.name),
            ITunesESrA::Artists => contains(&self.artist) || contains(&self.album_artist),
            ITunesESrA::Albums => contains(&self.album),
            ITunesESrA::Composers => contains(&self.composer),
            ITunesESrA::Displayed => {
                contains(&self.item.name)
                    || contains(&self.artist)
                    || contains(&self.album)
                    || contains(&self.genre)
            }
            ITunesESrA::All => {
                contains(&self.item.name)
                    || contains(&self.artist)
                    || contains(&self.album_artist)
                    || contains(&self.album)
                    || contains(&self.composer)
                    || contains(&self.genre)
                    || contains(&self.comment)
                    || contains(&self.show)
                    || contains(&self.grouping)
                    || contains(&self.category)
                    || contains(&self.object_description)
            }
        }
    }
}

/// A track on an audio CD (`@interface iTunesAudioCDTrack : iTunesTrack`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesAudioCDTrack {
    pub track: ITunesTrack,
    /// Location of the file represented by this track (`NSURL *`, readonly).
    pub location: Option<String>,
}

/// A track representing an audio file (`@interface iTunesFileTrack : iTunesTrack`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesFileTrack {
    pub track: ITunesTrack,
    /// Location of the file represented by this track (`NSURL *`).
    pub location: Option<String>,
    pub refreshed_count: usize,
}

impl ITunesFileTrack {
    /// Update file track information from the current information in the track's file (`- (void) refresh`).
    pub fn refresh(&mut self) {
        self.refreshed_count += 1;
    }
}

/// A track residing in a shared library (`@interface iTunesSharedTrack : iTunesTrack`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesSharedTrack {
    pub track: ITunesTrack,
}

/// A track representing a network stream (`@interface iTunesURLTrack : iTunesTrack`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesURLTrack {
    pub track: ITunesTrack,
    /// The URL for this track.
    pub address: String,
    pub download_requested: bool,
}

impl ITunesURLTrack {
    /// Download podcast episode (`- (void) download`).
    pub fn download(&mut self) {
        self.download_requested = true;
    }
}

/// A list of songs/streams (`@interface iTunesPlaylist : iTunesItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct ITunesPlaylist {
    pub item: ITunesItem,
    pub tracks: Vec<ITunesTrack>,
    /// Total length of all songs (in seconds).
    pub duration: isize,
    /// Folder which contains this playlist (if any).
    pub parent: Option<Box<ITunesPlaylist>>,
    /// Play the songs in this playlist in random order?
    pub shuffle: bool,
    /// Total size of all songs (in bytes).
    pub size: i64,
    /// Playback repeat mode.
    pub song_repeat: ITunesERpt,
    /// Special playlist kind.
    pub special_kind: ITunesESpK,
    /// Length of all songs in `MM:SS` format.
    pub time: String,
    /// Is this playlist visible in the Source list?
    pub visible: bool,
}

impl Default for ITunesPlaylist {
    fn default() -> Self {
        Self {
            item: ITunesItem::default(),
            tracks: Vec::new(),
            duration: 0,
            parent: None,
            shuffle: false,
            size: 0,
            song_repeat: ITunesERpt::Off,
            special_kind: ITunesESpK::None,
            time: String::from("0:00"),
            visible: true,
        }
    }
}

impl ITunesPlaylist {
    /// Formats a duration in seconds into iTunes `MM:SS` (or `M:SS`) string representation.
    pub fn format_mm_ss(duration_sec: isize) -> String {
        let clamped = duration_sec.max(0);
        let mins = clamped / 60;
        let secs = clamped % 60;
        format!("{mins}:{secs:02}")
    }

    /// Recomputes `duration`, `size`, and `time` from `tracks`.
    pub fn recompute_totals(&mut self) {
        let total_sec: f64 = self.tracks.iter().map(|t| t.duration.max(0.0)).sum();
        self.duration = total_sec.round() as isize;
        self.size = self.tracks.iter().map(|t| t.size.max(0) as i64).sum();
        self.time = Self::format_mm_ss(self.duration);
    }

    /// Move playlist to a new location (`- (void) moveTo:(SBObject *)to`).
    pub fn move_to(&mut self, to: &SbObjectRef) {
        self.item.container = Some(to.clone());
    }

    /// Search a playlist for tracks matching `query` (`- (iTunesTrack *) searchFor:(NSString *)for_ only:(iTunesESrA)only`).
    pub fn search_for(&self, query: &str, only: ITunesESrA) -> Option<&ITunesTrack> {
        let needle = query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return self.tracks.first();
        }
        self.tracks.iter().find(|track| track.matches_query(&needle, only))
    }

    /// Returns all tracks matching `query` within the given search scope.
    pub fn search_all(&self, query: &str, only: ITunesESrA) -> Vec<&ITunesTrack> {
        let needle = query.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return self.tracks.iter().collect();
        }
        self.tracks
            .iter()
            .filter(|track| track.matches_query(&needle, only))
            .collect()
    }
}

/// A playlist representing an audio CD (`@interface iTunesAudioCDPlaylist : iTunesPlaylist`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesAudioCDPlaylist {
    pub playlist: ITunesPlaylist,
    pub audio_cd_tracks: Vec<ITunesAudioCDTrack>,
    pub artist: String,
    pub compilation: bool,
    pub composer: String,
    pub disc_count: isize,
    pub disc_number: isize,
    pub genre: String,
    pub year: isize,
}

/// The master music library playlist (`@interface iTunesLibraryPlaylist : iTunesPlaylist`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesLibraryPlaylist {
    pub playlist: ITunesPlaylist,
    pub file_tracks: Vec<ITunesFileTrack>,
    pub url_tracks: Vec<ITunesURLTrack>,
    pub shared_tracks: Vec<ITunesSharedTrack>,
}

/// The radio tuner playlist (`@interface iTunesRadioTunerPlaylist : iTunesPlaylist`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesRadioTunerPlaylist {
    pub playlist: ITunesPlaylist,
    pub url_tracks: Vec<ITunesURLTrack>,
}

/// Custom playlists created by the user (`@interface iTunesUserPlaylist : iTunesPlaylist`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesUserPlaylist {
    pub playlist: ITunesPlaylist,
    pub file_tracks: Vec<ITunesFileTrack>,
    pub url_tracks: Vec<ITunesURLTrack>,
    pub shared_tracks: Vec<ITunesSharedTrack>,
    pub shared: bool,
    pub smart: bool,
}

/// A folder that contains other playlists (`@interface iTunesFolderPlaylist : iTunesUserPlaylist`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesFolderPlaylist {
    pub user_playlist: ITunesUserPlaylist,
}

/// A music source (music library, CD, device, etc.) (`@interface iTunesSource : iTunesItem`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesSource {
    pub item: ITunesItem,
    pub audio_cd_playlists: Vec<ITunesAudioCDPlaylist>,
    pub library_playlists: Vec<ITunesLibraryPlaylist>,
    pub playlists: Vec<ITunesPlaylist>,
    pub radio_tuner_playlists: Vec<ITunesRadioTunerPlaylist>,
    pub user_playlists: Vec<ITunesUserPlaylist>,
    /// Total size of the source if it has a fixed size (bytes).
    pub capacity: i64,
    /// Free space on the source if it has a fixed size (bytes).
    pub free_space: i64,
    pub kind: ITunesESrc,
    pub ejected: bool,
    pub update_count: usize,
}

impl ITunesSource {
    /// Update the specified iPod (`- (void) update`).
    pub fn update(&mut self) {
        self.update_count += 1;
    }

    /// Eject the specified iPod (`- (void) eject`).
    pub fn eject(&mut self) {
        self.ejected = true;
    }
}

/// A visual plug-in (`@interface iTunesVisual : iTunesItem`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesVisual {
    pub item: ITunesItem,
}

/// Any iTunes window (`@interface iTunesWindow : iTunesItem`).
#[derive(Debug, Clone, PartialEq)]
pub struct ITunesWindow {
    pub item: ITunesItem,
    pub bounds: NsRect,
    pub closeable: bool,
    pub collapseable: bool,
    pub collapsed: bool,
    pub position: NsPoint,
    pub resizable: bool,
    pub visible: bool,
    pub zoomable: bool,
    pub zoomed: bool,
}

impl Default for ITunesWindow {
    fn default() -> Self {
        Self {
            item: ITunesItem::default(),
            bounds: NsRect::default(),
            closeable: true,
            collapseable: true,
            collapsed: false,
            position: NsPoint::default(),
            resizable: true,
            visible: true,
            zoomable: true,
            zoomed: false,
        }
    }
}

/// The main iTunes window (`@interface iTunesBrowserWindow : iTunesWindow`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesBrowserWindow {
    pub window: ITunesWindow,
    pub minimized: bool,
    pub selection: Option<SbObjectRef>,
    pub view: Option<ITunesPlaylist>,
}

/// The iTunes equalizer window (`@interface iTunesEQWindow : iTunesWindow`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesEQWindow {
    pub window: ITunesWindow,
    pub minimized: bool,
}

/// A sub-window showing a single playlist (`@interface iTunesPlaylistWindow : iTunesWindow`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ITunesPlaylistWindow {
    pub window: ITunesWindow,
    pub selection: Option<SbObjectRef>,
    pub view: Option<ITunesPlaylist>,
}

/// The iTunes application program (`@interface iTunesApplication : SBApplication`).
#[derive(Debug, Clone, PartialEq)]
pub struct ITunesApplication {
    pub browser_windows: Vec<ITunesBrowserWindow>,
    pub encoders: Vec<ITunesEncoder>,
    pub eq_presets: Vec<ITunesEQPreset>,
    pub eq_windows: Vec<ITunesEQWindow>,
    pub playlist_windows: Vec<ITunesPlaylistWindow>,
    pub sources: Vec<ITunesSource>,
    pub visuals: Vec<ITunesVisual>,
    pub windows: Vec<ITunesWindow>,

    pub current_encoder: Option<ITunesEncoder>,
    pub current_eq_preset: Option<ITunesEQPreset>,
    pub current_playlist: Option<ITunesPlaylist>,
    pub current_stream_title: Option<String>,
    pub current_stream_url: Option<String>,
    pub current_track: Option<ITunesTrack>,
    pub current_visual: Option<ITunesVisual>,
    pub eq_enabled: bool,
    pub fixed_indexing: bool,
    pub frontmost: bool,
    pub full_screen: bool,
    pub name: String,
    pub mute: bool,
    /// The player's position within the currently playing track in seconds.
    pub player_position: isize,
    /// Current playback state (stopped, paused, playing, fast-forwarding, rewinding).
    pub player_state: ITunesEPlS,
    pub selection: Option<SbObjectRef>,
    /// Sound output volume (`0` = minimum, `100` = maximum).
    pub sound_volume: isize,
    pub version: String,
    pub visuals_enabled: bool,
    pub visual_size: ITunesEVSz,

    /// Internal runtime flags modeling ScriptingBridge application lifecycle.
    pub running: bool,
    pub current_track_index: usize,
    pub subscribed_podcasts: Vec<String>,
    pub opened_locations: Vec<String>,
}

impl Default for ITunesApplication {
    fn default() -> Self {
        Self {
            browser_windows: Vec::new(),
            encoders: Vec::new(),
            eq_presets: Vec::new(),
            eq_windows: Vec::new(),
            playlist_windows: Vec::new(),
            sources: Vec::new(),
            visuals: Vec::new(),
            windows: Vec::new(),
            current_encoder: None,
            current_eq_preset: None,
            current_playlist: None,
            current_stream_title: None,
            current_stream_url: None,
            current_track: None,
            current_visual: None,
            eq_enabled: false,
            fixed_indexing: false,
            frontmost: false,
            full_screen: false,
            name: String::from("iTunes"),
            mute: false,
            player_position: 0,
            player_state: ITunesEPlS::Stopped,
            selection: None,
            sound_volume: 100,
            version: String::from("12.0"),
            visuals_enabled: false,
            visual_size: ITunesEVSz::Medium,
            running: false,
            current_track_index: 0,
            subscribed_podcasts: Vec::new(),
            opened_locations: Vec::new(),
        }
    }
}

impl ITunesApplication {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `sound_volume` clamped to `[0, 100]`.
    pub fn set_sound_volume(&mut self, volume: isize) {
        self.sound_volume = volume.clamp(0, 100);
    }

    /// Sets `player_position` in seconds (clamped to `>= 0`).
    pub fn set_player_position(&mut self, seconds: isize) {
        self.player_position = seconds.max(0);
    }

    /// Returns `player_position` as a [`VlcTick`].
    pub fn player_position_tick(&self) -> VlcTick {
        vlc_tick_from_sec(self.player_position as i64)
    }

    /// Print the specified object(s) (`- (void) printPrintDialog:...`).
    pub fn print_print_dialog(
        &self,
        _print_dialog: bool,
        _with_properties: Option<&ITunesPrintSettings>,
        _kind: ITunesEKnd,
        _theme: &str,
    ) -> VlcResult<()> {
        Ok(())
    }

    /// Run iTunes (`- (void) run`).
    pub fn run(&mut self) {
        self.running = true;
    }

    /// Quit iTunes (`- (void) quit`).
    pub fn quit(&mut self) {
        self.player_state = ITunesEPlS::Stopped;
        self.player_position = 0;
        self.running = false;
    }

    /// Add one or more file paths to a playlist (`- (iTunesTrack *) add:(NSArray *)x to:(SBObject *)to`).
    pub fn add(&mut self, files: &[String], _to: Option<&SbObjectRef>) -> Option<ITunesTrack> {
        if files.is_empty() {
            return None;
        }
        let playlist = self.current_playlist.get_or_insert_with(ITunesPlaylist::default);
        let mut first_added = None;
        for path in files {
            let idx = (playlist.tracks.len() + 1) as isize;
            let mut track = ITunesTrack::default();
            track.item = ITunesItem::new(idx, idx, path.clone(), format!("{idx:016X}"));
            if first_added.is_none() {
                first_added = Some(track.clone());
            }
            playlist.tracks.push(track);
        }
        playlist.recompute_totals();
        if self.current_track.is_none() {
            self.current_track = first_added.clone();
            self.current_track_index = 0;
        }
        first_added
    }

    /// Reposition to beginning of current track, or go to previous track if already at start (`<= 3s`).
    pub fn back_track(&mut self) {
        if self.player_position > 3 {
            self.player_position = 0;
        } else {
            self.previous_track();
        }
    }

    /// Convert one or more files or tracks (`- (iTunesTrack *) convert:(NSArray *)x`).
    pub fn convert(&self, tracks: &[ITunesTrack]) -> Option<ITunesTrack> {
        tracks.first().cloned()
    }

    /// Skip forward in a playing track (`- (void) fastForward`).
    pub fn fast_forward(&mut self) {
        self.player_state = ITunesEPlS::FastForwarding;
    }

    /// Advance to the next track in the current playlist (`- (void) nextTrack`).
    pub fn next_track(&mut self) {
        let Some(playlist) = self.current_playlist.as_ref() else {
            return;
        };
        if playlist.tracks.is_empty() {
            return;
        }
        if self.current_track_index + 1 < playlist.tracks.len() {
            self.current_track_index += 1;
            self.current_track = Some(playlist.tracks[self.current_track_index].clone());
            self.player_position = 0;
        } else if playlist.song_repeat == ITunesERpt::All {
            self.current_track_index = 0;
            self.current_track = Some(playlist.tracks[0].clone());
            self.player_position = 0;
        } else {
            self.stop();
        }
    }

    /// Pause playback (`- (void) pause`).
    pub fn pause(&mut self) {
        if self.player_state != ITunesEPlS::Stopped {
            self.player_state = ITunesEPlS::Paused;
        }
    }

    /// Play the current track or specified track/file (`- (void) playOnce:(BOOL)once`).
    pub fn play_once(&mut self, _once: bool) {
        self.running = true;
        if self.current_track.is_none() {
            if let Some(playlist) = self.current_playlist.as_ref() {
                if let Some(track) = playlist.tracks.get(self.current_track_index) {
                    self.current_track = Some(track.clone());
                }
            }
        }
        self.player_state = ITunesEPlS::Playing;
    }

    /// Toggle the playing/paused state of the current track (`- (void) playpause`).
    pub fn playpause(&mut self) {
        match self.player_state {
            ITunesEPlS::Playing | ITunesEPlS::FastForwarding | ITunesEPlS::Rewinding => {
                self.player_state = ITunesEPlS::Paused;
            }
            ITunesEPlS::Paused | ITunesEPlS::Stopped => {
                self.play_once(false);
            }
        }
    }

    /// Return to the previous track in the current playlist (`- (void) previousTrack`).
    pub fn previous_track(&mut self) {
        let Some(playlist) = self.current_playlist.as_ref() else {
            return;
        };
        if playlist.tracks.is_empty() {
            return;
        }
        if self.current_track_index > 0 {
            self.current_track_index -= 1;
        } else if playlist.song_repeat == ITunesERpt::All {
            self.current_track_index = playlist.tracks.len() - 1;
        }
        self.current_track = Some(playlist.tracks[self.current_track_index].clone());
        self.player_position = 0;
    }

    /// Disable fast forward/rewind and resume playback, if playing (`- (void) resume`).
    pub fn resume(&mut self) {
        if matches!(
            self.player_state,
            ITunesEPlS::FastForwarding | ITunesEPlS::Rewinding | ITunesEPlS::Paused
        ) {
            self.player_state = ITunesEPlS::Playing;
        }
    }

    /// Skip backwards in a playing track (`- (void) rewind`).
    pub fn rewind(&mut self) {
        self.player_state = ITunesEPlS::Rewinding;
    }

    /// Stop playback (`- (void) stop`).
    pub fn stop(&mut self) {
        self.player_state = ITunesEPlS::Stopped;
        self.player_position = 0;
    }

    /// Update the specified iPod sources (`- (void) update`).
    pub fn update(&mut self) {
        for source in &mut self.sources {
            if source.kind == ITunesESrc::IPod {
                source.update();
            }
        }
    }

    /// Eject the specified iPod sources (`- (void) eject`).
    pub fn eject(&mut self) {
        for source in &mut self.sources {
            if source.kind == ITunesESrc::IPod {
                source.eject();
            }
        }
    }

    /// Subscribe to a podcast feed (`- (void) subscribe:(NSString *)x`).
    pub fn subscribe(&mut self, feed_url: impl Into<String>) {
        let url = feed_url.into();
        if !self.subscribed_podcasts.contains(&url) {
            self.subscribed_podcasts.push(url);
        }
    }

    /// Update all subscribed podcast feeds (`- (void) updateAllPodcasts`).
    pub fn update_all_podcasts(&mut self) {}

    /// Update podcast feed (`- (void) updatePodcast`).
    pub fn update_podcast(&mut self) {}

    /// Opens a Music Store or audio stream URL (`- (void) openLocation:(NSString *)x`).
    pub fn open_location(&mut self, url: impl Into<String>) {
        let url = url.into();
        self.current_stream_url = Some(url.clone());
        self.opened_locations.push(url);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fourcc_enum_roundtrips() {
        assert_eq!(ITunesEKnd::TrackListing.code(), u32::from_be_bytes(*b"kTrk"));
        assert_eq!(ITunesEKnd::try_from(apple_fourcc(*b"kCDi")), Ok(ITunesEKnd::CdInsert));
        assert!(ITunesEKnd::try_from(0x0000_0000).is_err());

        assert_eq!(ITunesEnum::try_from(apple_fourcc(*b"lwst")), Ok(ITunesEnum::Standard));
        assert_eq!(ITunesEnum::try_from(apple_fourcc(*b"lwdt")), Ok(ITunesEnum::Detailed));

        assert_eq!(ITunesEPlS::try_from(apple_fourcc(*b"kPSP")), Ok(ITunesEPlS::Playing));
        assert_eq!(ITunesEPlS::try_from(apple_fourcc(*b"kPSp")), Ok(ITunesEPlS::Paused));
        assert_eq!(ITunesERpt::try_from(apple_fourcc(*b"kRp1")), Ok(ITunesERpt::One));
        assert_eq!(ITunesEVSz::try_from(apple_fourcc(*b"kVSL")), Ok(ITunesEVSz::Large));
        assert_eq!(ITunesESrc::try_from(apple_fourcc(*b"kACD")), Ok(ITunesESrc::AudioCD));
        assert_eq!(ITunesESrA::try_from(apple_fourcc(*b"kSrV")), Ok(ITunesESrA::Displayed));
        assert_eq!(ITunesESpK::try_from(apple_fourcc(*b"kSpT")), Ok(ITunesESpK::TVShows));
        assert_eq!(ITunesEVdK::try_from(apple_fourcc(*b"kVdM")), Ok(ITunesEVdK::Movie));
        assert_eq!(ITunesERtK::try_from(apple_fourcc(*b"kRtC")), Ok(ITunesERtK::Computed));

        let vlc_cc = vlc_fourcc_from_apple(ITunesEPlS::Playing.code());
        assert_eq!(apple_from_vlc_fourcc(vlc_cc), ITunesEPlS::Playing.code());
    }

    #[test]
    fn test_application_playback_state_machine() {
        let mut app = ITunesApplication::new();
        assert_eq!(app.player_state, ITunesEPlS::Stopped);

        app.add(&["track1.m4a".into(), "track2.m4a".into()], None);
        app.playpause();
        assert!(app.running);
        assert_eq!(app.player_state, ITunesEPlS::Playing);

        app.fast_forward();
        assert_eq!(app.player_state, ITunesEPlS::FastForwarding);
        app.resume();
        assert_eq!(app.player_state, ITunesEPlS::Playing);

        app.set_player_position(12);
        assert_eq!(app.player_position_tick(), vlc_tick_from_sec(12));
        app.back_track();
        assert_eq!(app.player_position, 0);

        app.next_track();
        assert_eq!(
            app.current_track.as_ref().map(|t| t.item.name.as_str()),
            Some("track2.m4a")
        );

        app.set_sound_volume(150);
        assert_eq!(app.sound_volume, 100);
        app.set_sound_volume(-20);
        assert_eq!(app.sound_volume, 0);

        app.pause();
        assert_eq!(app.player_state, ITunesEPlS::Paused);
        app.quit();
        assert_eq!(app.player_state, ITunesEPlS::Stopped);
        assert!(!app.running);
    }

    #[test]
    fn test_playlist_search_and_duration_formatting() {
        let mut t1 = ITunesTrack::default();
        t1.item = ITunesItem::new(1, 1, "Moonlight Sonata", "0001");
        t1.artist = "Wilhelm Kempff".into();
        t1.album = "Beethoven Sonatas".into();
        t1.composer = "Ludwig van Beethoven".into();
        t1.duration = 325.0;
        t1.size = 4_000_000;

        let mut t2 = ITunesTrack::default();
        t2.item = ITunesItem::new(2, 2, "Clair de Lune", "0002");
        t2.artist = "Jean-Yves Thibaudet".into();
        t2.album = "Debussy Piano Works".into();
        t2.composer = "Claude Debussy".into();
        t2.duration = 300.0;
        t2.size = 3_500_000;

        let mut playlist = ITunesPlaylist::default();
        playlist.tracks = vec![t1, t2];
        playlist.recompute_totals();

        assert_eq!(playlist.duration, 625);
        assert_eq!(playlist.size, 7_500_000);
        assert_eq!(playlist.time, "10:25");

        assert_eq!(
            playlist.search_for("clair", ITunesESrA::Songs).map(|t| t.item.id),
            Some(2)
        );
        assert_eq!(
            playlist.search_for("beethoven", ITunesESrA::Composers).map(|t| t.item.id),
            Some(1)
        );
        assert!(playlist.search_for("beethoven", ITunesESrA::Songs).is_none());
        assert_eq!(
            playlist.search_for("debussy", ITunesESrA::Albums).map(|t| t.item.id),
            Some(2)
        );
    }

    #[test]
    fn test_eq_preset_clamping() {
        let mut eq = ITunesEQPreset::default();
        eq.set_bands([-24.0, -12.0, -6.5, 0.0, 3.5, 12.0, 18.0, f64::NAN, 1.0, -1.0])
            .expect("modifiable preset");
        assert_eq!(
            eq.bands(),
            [-12.0, -12.0, -6.5, 0.0, 3.5, 12.0, 12.0, 0.0, 1.0, -1.0]
        );
        eq.set_preamp(20.0).expect("modifiable preset");
        assert_eq!(eq.preamp, 12.0);

        eq.modifiable = false;
        assert!(eq.set_preamp(0.0).is_err());
    }

    #[test]
    fn test_track_to_vlc_meta_and_tick() {
        let mut track = ITunesTrack::default();
        track.item = ITunesItem::new(42, 3, "Time", "ABCD");
        track.artist = "Pink Floyd".into();
        track.album = "The Dark Side of the Moon".into();
        track.track_number = 4;
        track.year = 1973;
        track.duration = 413.5;

        assert_eq!(track.duration_tick(), 413_500_000);
        let meta = track.to_vlc_meta();
        assert_eq!(meta.get("title"), Some("Time"));
        assert_eq!(meta.get("artist"), Some("Pink Floyd"));
        assert_eq!(meta.get("album"), Some("The Dark Side of the Moon"));
        assert_eq!(meta.get("track_number"), Some("4"));
        assert_eq!(meta.get("date"), Some("1973"));
    }
}
