//! Pure-Rust port of `videolan/vlc` upstream header:
//! `modules/gui/macosx/library/audio-library/VLCLibrarySongTableCellView.h`
//!
//! Copyright (C) 2022 VLC authors and VideoLAN
//!
//! Authors: Claudio Cambra <claudio.cambra@gmail.com>
//!
//! Upstream license: GNU General Public License v2.0 or later
//! (`GPL-2.0-or-later`), as published by the Free Software Foundation
//! (compatible with `videolan/vlc` LGPL-2.1-or-later / GPL-2.0-or-later provenance).
//!
//! `VLCLibrarySongTableCellView` is an `NSTableCellView` subclass conforming to
//! `VLCLibraryTableCellViewProtocol` for audio-library song rows, exposing outlets
//! for hover-tracking (`VLCTrackingView`), song name, duration, track number, an
//! instant-play button (`NSButton`), and the bound `VLCLibraryRepresentedItem`.

use crate::prelude::*;

/// Cell reuse identifier matching `extern NSString *VLCAudioLibrarySongCellIdentifier`.
pub const VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER: &str = "VLCAudioLibrarySongCellIdentifier";

/// Exact Objective-C symbol alias for `VLCAudioLibrarySongCellIdentifier`.
#[allow(non_upper_case_globals)]
pub const VLCAudioLibrarySongCellIdentifier: &str = VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER;

/// Font weight state mirrored on song-row `NSTextField` outlets when the current
/// item matches the active play-queue item.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsFontWeight {
    #[default]
    Regular,
    Bold,
}

/// Pure-Rust model of Cocoa's `NSTextField` used for song name, duration, and
/// track-number outlets.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NsTextField {
    pub string_value: String,
    pub hidden: bool,
    pub font_weight: NsFontWeight,
}

/// Pure-Rust model of Cocoa's `NSButton` used for `playInstantlyButton`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NsButton {
    pub hidden: bool,
    pub target_identifier: Option<String>,
    pub action: Option<String>,
    pub content_tint_color: Option<String>,
}

impl Default for NsButton {
    fn default() -> Self {
        Self {
            hidden: true,
            target_identifier: None,
            action: None,
            content_tint_color: None,
        }
    }
}

/// Pure-Rust model of the forward-declared `@class VLCTrackingView` managing hover
/// swap visibility between `playInstantlyButton` (`viewToHide`) and
/// `trackNumberTextField` (`viewToShow`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcTrackingView {
    pub view_to_hide_identifier: Option<String>,
    pub view_to_show_identifier: Option<String>,
    pub mouse_inside: bool,
}

/// Exact Objective-C class-name alias for `VLCTrackingView`.
pub type VLCTrackingView = VlcTrackingView;

/// Pure-Rust model of the forward-declared `@class VLCMediaLibraryMediaItem`
/// referenced by `VLCLibrarySongTableCellView.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryMediaItem {
    pub library_id: i64,
    pub display_string: String,
    pub duration: VlcTick,
    pub duration_string: String,
    pub track_number: u32,
    pub mrl: String,
    pub meta: VlcMeta,
}

/// Exact Objective-C class-name alias for `VLCMediaLibraryMediaItem`.
pub type VLCMediaLibraryMediaItem = VlcMediaLibraryMediaItem;

impl Default for VlcMediaLibraryMediaItem {
    fn default() -> Self {
        Self {
            library_id: 0,
            display_string: String::new(),
            duration: VLC_TICK_INVALID,
            duration_string: String::new(),
            track_number: 0,
            mrl: String::new(),
            meta: VlcMeta::new(),
        }
    }
}

impl VlcMediaLibraryMediaItem {
    /// Creates a new media-library song item with optional duration formatting.
    pub fn new(
        library_id: i64,
        display_string: impl Into<String>,
        mrl: impl Into<String>,
        duration: VlcTick,
        track_number: u32,
    ) -> Self {
        let duration_string = Self::format_duration(duration);
        Self {
            library_id,
            display_string: display_string.into(),
            duration,
            duration_string,
            track_number,
            mrl: mrl.into(),
            meta: VlcMeta::new(),
        }
    }

    /// Formats a `VlcTick` duration as `MM:SS` (or `H:MM:SS` when >= 1 hour).
    pub fn format_duration(duration: VlcTick) -> String {
        if duration <= VLC_TICK_INVALID {
            return String::new();
        }
        let total_secs = sec_from_vlc_tick(duration).max(0);
        let hours = total_secs / 3600;
        let minutes = (total_secs % 3600) / 60;
        let seconds = total_secs % 60;
        if hours > 0 {
            format!("{hours}:{minutes:02}:{seconds:02}")
        } else {
            format!("{minutes:02}:{seconds:02}")
        }
    }

    /// Returns the track-number label matching `VLCLibrarySongTableCellView`:
    /// `"—"` when `trackNumber == 0`, otherwise the decimal track number.
    pub fn track_number_label(&self) -> String {
        if self.track_number == 0 {
            "—".to_string()
        } else {
            self.track_number.to_string()
        }
    }
}

/// Pure-Rust model of the forward-declared `@class VLCLibraryRepresentedItem`
/// bound to `VLCLibrarySongTableCellView.representedItem`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcLibraryRepresentedItem {
    pub item: VlcMediaLibraryMediaItem,
    pub play_count: u64,
}

/// Exact Objective-C class-name alias for `VLCLibraryRepresentedItem`.
pub type VLCLibraryRepresentedItem = VlcLibraryRepresentedItem;

impl VlcLibraryRepresentedItem {
    /// Wraps a `VLCMediaLibraryMediaItem` as a represented item.
    pub const fn new(item: VlcMediaLibraryMediaItem) -> Self {
        Self { item, play_count: 0 }
    }

    /// Triggers playback of the represented item (`- (void)play`).
    pub fn play(&mut self) -> VlcResult<&str> {
        if self.item.mrl.is_empty() {
            return Err(VlcError::InvalidArg(
                "represented song item has an empty MRL".to_string(),
            ));
        }
        self.play_count = self.play_count.saturating_add(1);
        Ok(&self.item.mrl)
    }
}

/// Pure-Rust equivalent of `@protocol VLCLibraryTableCellViewProtocol<NSObject>`
/// adopted by `VLCLibrarySongTableCellView`.
pub trait VlcLibraryTableCellViewProtocol {
    /// Mirrors `- (void)setRepresentedItem:(VLCLibraryRepresentedItem *)representedItem;`.
    fn set_represented_item(&mut self, represented_item: Option<VlcLibraryRepresentedItem>);
}

/// Pure-Rust port of
/// `@interface VLCLibrarySongTableCellView : NSTableCellView<VLCLibraryTableCellViewProtocol>`
/// declared in `modules/gui/macosx/library/audio-library/VLCLibrarySongTableCellView.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcLibrarySongTableCellView {
    /// `@property (readwrite, weak) IBOutlet VLCTrackingView *trackingView;`
    pub tracking_view: VlcTrackingView,
    /// `@property (readwrite, weak) IBOutlet NSTextField *songNameTextField;`
    pub song_name_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *durationTextField;`
    pub duration_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSTextField *trackNumberTextField;`
    pub track_number_text_field: NsTextField,
    /// `@property (readwrite, weak) IBOutlet NSButton *playInstantlyButton;`
    pub play_instantly_button: NsButton,
    /// `@property (readwrite, nonatomic) VLCLibraryRepresentedItem *representedItem;`
    represented_item: Option<VlcLibraryRepresentedItem>,
}

/// Exact Objective-C class-name alias for `VLCLibrarySongTableCellView`.
pub type VLCLibrarySongTableCellView = VlcLibrarySongTableCellView;

impl Default for VlcLibrarySongTableCellView {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcLibrarySongTableCellView {
    /// Constructs a new cell view and runs `awakeFromNib` outlet wiring plus `prepareForReuse`.
    pub fn new() -> Self {
        let mut cell = Self {
            tracking_view: VlcTrackingView::default(),
            song_name_text_field: NsTextField::default(),
            duration_text_field: NsTextField::default(),
            track_number_text_field: NsTextField::default(),
            play_instantly_button: NsButton::default(),
            represented_item: None,
        };
        cell.awake_from_nib();
        cell
    }

    /// Mirrors `- (void)awakeFromNib`: wires `playInstantlyButton` target/action,
    /// configures `trackingView` swap targets, and prepares the cell for reuse.
    pub fn awake_from_nib(&mut self) {
        self.play_instantly_button.target_identifier = Some("self".to_string());
        self.play_instantly_button.action = Some("playInstantly:".to_string());
        self.play_instantly_button.content_tint_color = Some("VLCAccentColor".to_string());

        self.tracking_view.view_to_hide_identifier = Some("playInstantlyButton".to_string());
        self.tracking_view.view_to_show_identifier = Some("trackNumberTextField".to_string());

        self.prepare_for_reuse();
    }

    /// Mirrors `- (void)prepareForReuse`: clears displayed labels, hides the instant-play
    /// button, shows the track-number field, and resets active-playback font styling.
    pub fn prepare_for_reuse(&mut self) {
        self.represented_item = None;
        self.song_name_text_field.string_value.clear();
        self.duration_text_field.string_value.clear();
        self.track_number_text_field.string_value.clear();
        self.play_instantly_button.hidden = true;
        self.track_number_text_field.hidden = false;
        self.tracking_view.mouse_inside = false;
        self.play_state_or_item_changed(None);
    }

    /// Returns a reference to the currently bound `representedItem`, if any.
    pub fn represented_item(&self) -> Option<&VlcLibraryRepresentedItem> {
        self.represented_item.as_ref()
    }

    /// Updates hover visibility consistent with `VLCTrackingView`'s
    /// `viewToHide` (`playInstantlyButton`) and `viewToShow` (`trackNumberTextField`).
    pub fn set_mouse_inside(&mut self, inside: bool) {
        self.tracking_view.mouse_inside = inside;
        self.play_instantly_button.hidden = !inside;
        self.track_number_text_field.hidden = inside;
    }

    /// Mirrors `- (void)playStateOrItemChanged:(NSNotification *)notification`:
    /// bolds the song, duration, and track-number text fields when the bound
    /// item's MRL matches the currently playing input item MRL.
    pub fn play_state_or_item_changed(&mut self, currently_playing_mrl: Option<&str>) {
        let is_current_item = match (&self.represented_item, currently_playing_mrl) {
            (Some(rep), Some(active_mrl)) if !active_mrl.is_empty() => {
                rep.item.mrl == active_mrl
            }
            _ => false,
        };
        let weight = if is_current_item {
            NsFontWeight::Bold
        } else {
            NsFontWeight::Regular
        };
        self.song_name_text_field.font_weight = weight;
        self.duration_text_field.font_weight = weight;
        self.track_number_text_field.font_weight = weight;
    }

    /// Mirrors `- (IBAction)playInstantly:(id)sender;`: initiates playback of the
    /// bound `representedItem` and returns its MRL on success.
    pub fn play_instantly(&mut self, _sender: Option<&str>) -> VlcResult<String> {
        let rep = self
            .represented_item
            .as_mut()
            .ok_or(VlcError::NoObj)?;
        let mrl = rep.play()?.to_string();
        self.play_state_or_item_changed(Some(&mrl));
        Ok(mrl)
    }
}

impl VlcLibraryTableCellViewProtocol for VlcLibrarySongTableCellView {
    /// Mirrors `- (void)setRepresentedItem:(VLCLibraryRepresentedItem *)representedItem;`:
    /// ignores `None` (`nil`), binds the item, and populates the song name,
    /// formatted duration, and track-number text fields.
    fn set_represented_item(&mut self, represented_item: Option<VlcLibraryRepresentedItem>) {
        let Some(rep) = represented_item else {
            return;
        };

        self.song_name_text_field.string_value = rep.item.display_string.clone();
        self.duration_text_field.string_value = rep.item.duration_string.clone();
        self.track_number_text_field.string_value = rep.item.track_number_label();
        self.represented_item = Some(rep);
        self.play_state_or_item_changed(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifier_and_initial_nib_wiring_match_header() {
        assert_eq!(
            VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER,
            "VLCAudioLibrarySongCellIdentifier"
        );
        assert_eq!(
            VLCAudioLibrarySongCellIdentifier,
            VLC_AUDIO_LIBRARY_SONG_CELL_IDENTIFIER
        );

        let cell = VlcLibrarySongTableCellView::new();
        assert_eq!(
            cell.play_instantly_button.action.as_deref(),
            Some("playInstantly:")
        );
        assert_eq!(
            cell.tracking_view.view_to_hide_identifier.as_deref(),
            Some("playInstantlyButton")
        );
        assert_eq!(
            cell.tracking_view.view_to_show_identifier.as_deref(),
            Some("trackNumberTextField")
        );
        assert!(cell.play_instantly_button.hidden);
        assert!(!cell.track_number_text_field.hidden);
        assert!(cell.represented_item().is_none());
    }

    #[test]
    fn set_represented_item_populates_fields_and_track_fallback() {
        let mut cell = VlcLibrarySongTableCellView::new();

        let item_no_track = VlcMediaLibraryMediaItem::new(
            1,
            "Ambient Intro",
            "file:///music/intro.flac",
            vlc_tick_from_sec(195),
            0,
        );
        cell.set_represented_item(Some(VlcLibraryRepresentedItem::new(item_no_track)));

        assert_eq!(cell.song_name_text_field.string_value, "Ambient Intro");
        assert_eq!(cell.duration_text_field.string_value, "03:15");
        assert_eq!(cell.track_number_text_field.string_value, "—");

        let numbered = VlcMediaLibraryMediaItem::new(
            2,
            "Symphony Movement",
            "file:///music/symphony.flac",
            vlc_tick_from_sec(3665),
            7,
        );
        cell.set_represented_item(Some(VlcLibraryRepresentedItem::new(numbered)));
        assert_eq!(cell.song_name_text_field.string_value, "Symphony Movement");
        assert_eq!(cell.duration_text_field.string_value, "1:01:05");
        assert_eq!(cell.track_number_text_field.string_value, "7");

        // Passing None mirrors Objective-C nil guard (retains current item).
        cell.set_represented_item(None);
        assert_eq!(cell.song_name_text_field.string_value, "Symphony Movement");
    }

    #[test]
    fn play_instantly_hover_and_playback_highlight_state_transitions() {
        let mut cell = VlcLibrarySongTableCellView::new();
        assert_eq!(cell.play_instantly(Some("button")), Err(VlcError::NoObj));

        let item = VlcMediaLibraryMediaItem::new(
            10,
            "Track Ten",
            "file:///music/track10.mp3",
            vlc_tick_from_sec(242),
            10,
        );
        cell.set_represented_item(Some(VlcLibraryRepresentedItem::new(item)));
        assert_eq!(cell.song_name_text_field.font_weight, NsFontWeight::Regular);

        cell.set_mouse_inside(true);
        assert!(!cell.play_instantly_button.hidden);
        assert!(cell.track_number_text_field.hidden);

        let played_mrl = cell.play_instantly(Some("playInstantlyButton")).unwrap();
        assert_eq!(played_mrl, "file:///music/track10.mp3");
        assert_eq!(cell.represented_item().map(|r| r.play_count), Some(1));
        assert_eq!(cell.song_name_text_field.font_weight, NsFontWeight::Bold);
        assert_eq!(cell.duration_text_field.font_weight, NsFontWeight::Bold);
        assert_eq!(cell.track_number_text_field.font_weight, NsFontWeight::Bold);

        cell.prepare_for_reuse();
        assert!(cell.represented_item().is_none());
        assert!(cell.song_name_text_field.string_value.is_empty());
        assert!(cell.play_instantly_button.hidden);
        assert!(!cell.track_number_text_field.hidden);
        assert_eq!(cell.song_name_text_field.font_weight, NsFontWeight::Regular);
    }
}
