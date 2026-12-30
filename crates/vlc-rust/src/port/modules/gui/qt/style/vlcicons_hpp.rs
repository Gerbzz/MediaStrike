//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/style/vlcicons.hpp`.
//!
//! Preserves upstream VideoLAN VLC provenance (generated from `makeIconFont.py`,
//! licensed under LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! Defines the `VLCIcons` icon-font family constant and all Private Use Area
//! (`\u{e000}`..=`\u{e060}`) glyph codepoints exposed to Qt/QML by `VLCIcons`,
//! together with a strongly-typed [`VlcIcon`] enum and bidirectional lookup APIs.

use std::fmt;

use crate::prelude::*;

/// Font family name matching `VLCIcons::fontFamily` in `vlcicons.hpp`.
pub const VLC_ICONS_FONT_FAMILY: &str = "VLCIcons";

/// Total number of icon glyphs defined in `VLCIcons`.
pub const VLC_ICONS_COUNT: usize = 97;

/// First Private Use Area codepoint assigned in `VLCIcons`.
pub const VLC_ICONS_FIRST_CODEPOINT: char = '\u{e000}';

/// Last Private Use Area codepoint assigned in `VLCIcons`.
pub const VLC_ICONS_LAST_CODEPOINT: char = '\u{e060}';

macro_rules! define_vlc_icons {
    ($(($variant:ident, $ident:ident, $ch:expr)),* $(,)?) => {
        /// Strongly-typed enumeration of every glyph in `VLCIcons`.
        #[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
        pub enum VlcIcon {
            $($variant,)*
        }

        impl VlcIcon {
            /// All icon variants in canonical upstream declaration order.
            pub const ALL: &'static [VlcIcon] = &[
                $(VlcIcon::$variant,)*
            ];

            /// Returns the Unicode Private Use Area codepoint (`char`) for this icon.
            pub const fn codepoint(self) -> char {
                match self {
                    $(Self::$variant => $ch,)*
                }
            }

            /// Returns the numeric Unicode scalar value (`u32`) for this icon.
            pub const fn codepoint_u32(self) -> u32 {
                self.codepoint() as u32
            }

            /// Returns the upstream Q_PROPERTY / C++ identifier name for this icon.
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => stringify!($ident),)*
                }
            }

            /// Resolves an icon variant from its exact upstream property name.
            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $(stringify!($ident) => Some(Self::$variant),)*
                    _ => None,
                }
            }

            /// Resolves an icon variant from its Unicode codepoint.
            pub const fn from_char(ch: char) -> Option<Self> {
                match ch {
                    $($ch => Some(Self::$variant),)*
                    _ => None,
                }
            }
        }

        /// Zero-sized namespace mirroring the upstream C++/QML `VLCIcons` singleton.
        #[derive(Debug, Default, Copy, Clone, Eq, PartialEq)]
        pub struct VlcIcons;

        /// Upstream-cased alias for [`VlcIcons`].
        pub type VLCIcons = VlcIcons;

        impl VlcIcons {
            /// Font family string (`"VLCIcons"`).
            pub const FONT_FAMILY: &'static str = VLC_ICONS_FONT_FAMILY;

            /// Upstream-cased alias for [`Self::FONT_FAMILY`].
            #[allow(non_upper_case_globals)]
            pub const fontFamily: &'static str = VLC_ICONS_FONT_FAMILY;

            $(
                #[allow(non_upper_case_globals)]
                pub const $ident: char = $ch;
            )*

            /// Constructs a `VlcIcons` singleton handle (mirrors `VLCIcons(QObject*)`).
            pub const fn new() -> Self {
                Self
            }

            /// Looks up a glyph codepoint by its exact upstream property name.
            pub fn by_name(name: &str) -> Option<char> {
                VlcIcon::from_name(name).map(VlcIcon::codepoint)
            }

            /// Looks up a glyph codepoint by name, returning [`VlcError::NotFound`] if absent.
            pub fn lookup(name: &str) -> VlcResult<char> {
                Self::by_name(name).ok_or_else(|| {
                    VlcError::NotFound(format!("unknown VLCIcons glyph: {name}"))
                })
            }

            /// Returns `(name, codepoint)` pairs for all defined icons in declaration order.
            pub fn iter() -> impl Iterator<Item = (&'static str, char)> {
                VlcIcon::ALL.iter().map(|icon| (icon.name(), icon.codepoint()))
            }
        }
    };
}

impl fmt::Display for VlcIcon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.codepoint())
    }
}

define_vlc_icons!(
    (ActiveIndicator, active_indicator, '\u{e000}'),
    (Add, add, '\u{e001}'),
    (AlbumCover, album_cover, '\u{e002}'),
    (AspectRatio, aspect_ratio, '\u{e003}'),
    (Atob, atob, '\u{e004}'),
    (Audiosub, audiosub, '\u{e005}'),
    (Back, back, '\u{e006}'),
    (BreadcrumbSep, breadcrumb_sep, '\u{e007}'),
    (BreadcrumbPrev, breadcrumb_prev, '\u{e008}'),
    (Bookmark, bookmark, '\u{e009}'),
    (Check, check, '\u{e00a}'),
    (Clear, clear, '\u{e00b}'),
    (Close, close, '\u{e00c}'),
    (Defullscreen, defullscreen, '\u{e00d}'),
    (Del, del, '\u{e00e}'),
    (Dropzone, dropzone, '\u{e00f}'),
    (DvdMenu, dvd_menu, '\u{e010}'),
    (DvdNext, dvd_next, '\u{e011}'),
    (DvdPrev, dvd_prev, '\u{e012}'),
    (EffectFilter, effect_filter, '\u{e013}'),
    (Eject, eject, '\u{e014}'),
    (Ellipsis, ellipsis, '\u{e015}'),
    (Enqueue, enqueue, '\u{e016}'),
    (ExpandInverted, expand_inverted, '\u{e017}'),
    (Expand, expand, '\u{e018}'),
    (Faster, faster, '\u{e019}'),
    (NextFrame, next_frame, '\u{e01a}'),
    (PreviousFrame, previous_frame, '\u{e01b}'),
    (Fullscreen, fullscreen, '\u{e01c}'),
    (Grid, grid, '\u{e01d}'),
    (History, history, '\u{e01e}'),
    (Home, home, '\u{e01f}'),
    (Info, info, '\u{e020}'),
    (List, list, '\u{e021}'),
    (More, more, '\u{e022}'),
    (Next, next, '\u{e023}'),
    (Ok, ok, '\u{e024}'),
    (PauseFilled, pause_filled, '\u{e025}'),
    (PlayFilled, play_filled, '\u{e026}'),
    (Play, play, '\u{e027}'),
    (IcFluentArrowMove, ic_fluent_arrow_move, '\u{e028}'),
    (IcFluentChevronDown24, ic_fluent_chevron_down_24, '\u{e029}'),
    (IcFluentChevronLeft24, ic_fluent_chevron_left_24, '\u{e02a}'),
    (IcFluentChevronRight24, ic_fluent_chevron_right_24, '\u{e02b}'),
    (IcFluentChevronUp24, ic_fluent_chevron_up_24, '\u{e02c}'),
    (PanelLeft, panel_left, '\u{e02d}'),
    (PlayReverse, play_reverse, '\u{e02e}'),
    (Playlist, playlist, '\u{e02f}'),
    (PlaylistClear, playlist_clear, '\u{e030}'),
    (Previous, previous, '\u{e031}'),
    (ProfileNew, profile_new, '\u{e032}'),
    (Record, record, '\u{e033}'),
    (Remove, remove, '\u{e034}'),
    (Renderer, renderer, '\u{e035}'),
    (RepeatAll, repeat_all, '\u{e036}'),
    (RepeatOne, repeat_one, '\u{e037}'),
    (Search, search, '\u{e038}'),
    (Settings, settings, '\u{e039}'),
    (Shuffle, shuffle, '\u{e03a}'),
    (SkipBack, skip_back, '\u{e03b}'),
    (SkipFor, skip_for, '\u{e03c}'),
    (Slower, slower, '\u{e03d}'),
    (Snapshot, snapshot, '\u{e03e}'),
    (Space, space, '\u{e03f}'),
    (Stop, stop, '\u{e040}'),
    (Stream, stream, '\u{e041}'),
    (Time, time, '\u{e042}'),
    (TopbarDiscover, topbar_discover, '\u{e043}'),
    (TopbarMusic, topbar_music, '\u{e044}'),
    (TopbarNetwork, topbar_network, '\u{e045}'),
    (TopbarSort, topbar_sort, '\u{e046}'),
    (TopbarVideo, topbar_video, '\u{e047}'),
    (ChevronUp, chevron_up, '\u{e048}'),
    (ChevronDown, chevron_down, '\u{e049}'),
    (Tv, tv, '\u{e04a}'),
    (Tvtelx, tvtelx, '\u{e04b}'),
    (Transparency, transparency, '\u{e04c}'),
    (Circle, circle, '\u{e04d}'),
    (Visualization, visualization, '\u{e04e}'),
    (VolumeHigh, volume_high, '\u{e04f}'),
    (VolumeLow, volume_low, '\u{e050}'),
    (VolumeMedium, volume_medium, '\u{e051}'),
    (VolumeMuted, volume_muted, '\u{e052}'),
    (VolumeZero, volume_zero, '\u{e053}'),
    (WindowClose, window_close, '\u{e054}'),
    (WindowMaximize, window_maximize, '\u{e055}'),
    (WindowMinimize, window_minimize, '\u{e056}'),
    (WindowRestore, window_restore, '\u{e057}'),
    (
        IcFluentDocumentAdd24Regular,
        ic_fluent_document_add_24_regular,
        '\u{e058}'
    ),
    (
        IcFluentDocumentCopy24Regular,
        ic_fluent_document_copy_24_regular,
        '\u{e059}'
    ),
    (
        IcFluentArrowDownload24Regular,
        ic_fluent_arrow_download_24_regular,
        '\u{e05a}'
    ),
    (
        IcFluentArrowSync24Regular,
        ic_fluent_arrow_sync_24_regular,
        '\u{e05b}'
    ),
    (
        IcFluentFolderOpen24Regular,
        ic_fluent_folder_open_24_regular,
        '\u{e05c}'
    ),
    (MedialibraryAdd, medialibrary_add, '\u{e05d}'),
    (MedialibraryRemove, medialibrary_remove, '\u{e05e}'),
    (Regex, regex, '\u{e05f}'),
    (
        IcFluentTextChangeCase24Regular,
        ic_fluent_text_change_case_24_regular,
        '\u{e060}'
    ),
);

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn font_family_and_boundary_codepoints() {
        assert_eq!(VLCIcons::fontFamily, "VLCIcons");
        assert_eq!(VlcIcons::FONT_FAMILY, "VLCIcons");
        assert_eq!(VLCIcons::active_indicator, VLC_ICONS_FIRST_CODEPOINT);
        assert_eq!(VLCIcons::active_indicator, '\u{e000}');
        assert_eq!(
            VLCIcons::ic_fluent_text_change_case_24_regular,
            VLC_ICONS_LAST_CODEPOINT
        );
        assert_eq!(VLCIcons::ic_fluent_text_change_case_24_regular, '\u{e060}');
        assert_eq!(VLCIcons::play, '\u{e027}');
        assert_eq!(VLCIcons::volume_muted, '\u{e052}');
        assert_eq!(VLCIcons::regex, '\u{e05f}');
    }

    #[test]
    fn all_icons_are_contiguous_and_unique() {
        assert_eq!(VlcIcon::ALL.len(), VLC_ICONS_COUNT);
        let mut names = HashSet::new();
        let mut chars = HashSet::new();
        for (idx, &icon) in VlcIcon::ALL.iter().enumerate() {
            let expected = 0xe000_u32 + idx as u32;
            assert_eq!(icon.codepoint_u32(), expected);
            assert!(names.insert(icon.name()), "duplicate icon name: {}", icon.name());
            assert!(chars.insert(icon.codepoint()), "duplicate icon codepoint");
            assert_eq!(VlcIcon::from_name(icon.name()), Some(icon));
            assert_eq!(VlcIcon::from_char(icon.codepoint()), Some(icon));
        }
    }

    #[test]
    fn lookup_by_name_handles_known_and_unknown() {
        assert_eq!(VLCIcons::by_name("play_filled"), Some('\u{e026}'));
        assert_eq!(VLCIcons::lookup("del"), Ok('\u{e00e}'));
        assert!(matches!(
            VLCIcons::lookup("nonexistent_icon"),
            Err(VlcError::NotFound(_))
        ));
        assert_eq!(VlcIcon::from_char('\u{e061}'), None);
    }

    #[test]
    fn display_and_iterator_match_constants() {
        assert_eq!(VlcIcon::Bookmark.to_string(), "\u{e009}");
        let collected: Vec<(&'static str, char)> = VLCIcons::iter().collect();
        assert_eq!(collected.len(), VLC_ICONS_COUNT);
        assert_eq!(collected.first().copied(), Some(("active_indicator", '\u{e000}')));
        assert_eq!(
            collected.last().copied(),
            Some(("ic_fluent_text_change_case_24_regular", '\u{e060}'))
        );
    }
}
