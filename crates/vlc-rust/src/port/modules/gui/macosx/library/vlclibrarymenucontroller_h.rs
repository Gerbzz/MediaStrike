//! Pure-Rust port of `modules/gui/macosx/library/VLCLibraryMenuController.h`
//! from `videolan/vlc`.
//!
//! Upstream provenance:
//! - Source path: `modules/gui/macosx/library/VLCLibraryMenuController.h`
//! - Copyright (C) 2019 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne # videolan -dot- org>
//! - License: GPL-2.0-or-later (ported within `vlc-rust` under project
//!   LGPL-2.1-or-later / GPL-2.0-or-later provenance).

use crate::prelude::*;

/// Sentinel index matching Cocoa's `NSNotFound` for `positionInParent`.
pub const NS_NOT_FOUND: usize = usize::MAX;

/// Segment contexts in the macOS library window affecting menu item visibility.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCLibrarySegmentType {
    /// Video library segment.
    #[default]
    Video,
    /// Audio library segment.
    Audio,
    /// Browse / filesystem segment.
    Browse,
    /// Playlists segment.
    Playlists,
    /// Favorites segment (hides the "Add/Remove Favorites" menu item).
    Favorites,
    /// Playback history segment.
    History,
}

/// Discriminator for media types mirroring `vlc_ml_media_type_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCMediaLibraryMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
}

/// Kind of backing media-library entity implementing `VLCMediaLibraryItemProtocol`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCMediaLibraryItemKind {
    #[default]
    MediaItem,
    Playlist,
    ContainerGroup,
}

/// Pure-Rust port of forward-declared `@protocol VLCMediaLibraryItemProtocol`.
pub trait VLCMediaLibraryItemProtocol {
    /// Unique media-library identifier (`libraryID`).
    fn library_id(&self) -> i64;
    /// Display string shown in the library UI (`displayString`).
    fn display_string(&self) -> &str;
    /// Optional media resource locator (`MRL`).
    fn mrl(&self) -> Option<&str>;
    /// Kind of library entity (`MediaItem`, `Playlist`, or `ContainerGroup`).
    fn item_kind(&self) -> VLCMediaLibraryItemKind;
    /// Media category when representing an individual media item.
    fn media_type(&self) -> VLCMediaLibraryMediaType;
    /// Whether this item is marked as a favorite (`favorited`).
    fn favorited(&self) -> bool;
    /// Whether the item is backed by a local file on disk (`isFileBacked`).
    fn is_file_backed(&self) -> bool;
    /// Whether a playlist item is read-only (`readOnly`).
    fn is_read_only(&self) -> bool;
    /// Number of underlying media items (`numberOfMedia` / `mediaItems.count`).
    fn number_of_media(&self) -> usize;
    /// Last played Unix timestamp (`lastPlayedDate`, `0` if never played).
    fn last_played_date(&self) -> i64;
}

/// Concrete media-library item descriptor implementing [`VLCMediaLibraryItemProtocol`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcMediaLibraryItem {
    /// Unique media-library ID (`libraryID`).
    pub library_id: i64,
    /// Display title (`displayString`).
    pub display_string: String,
    /// Optional media resource locator (`MRL`).
    pub mrl: Option<String>,
    /// Underlying entity kind.
    pub kind: VLCMediaLibraryItemKind,
    /// Media category (`Video`, `Audio`, or `Unknown`).
    pub media_type: VLCMediaLibraryMediaType,
    /// Favorite state (`favorited`).
    pub favorited: bool,
    /// Local file backing flag (`isFileBacked`).
    pub is_file_backed: bool,
    /// Read-only flag (primarily for smart/system playlists).
    pub read_only: bool,
    /// Count of child media items (`numberOfMedia`).
    pub number_of_media: usize,
    /// Last played timestamp (`lastPlayedDate`).
    pub last_played_date: i64,
    /// Duration in VLC ticks (`VLC_TICK_INVALID` if unknown).
    pub duration: VlcTick,
    /// Associated VLC metadata fields.
    pub meta: VlcMeta,
}

impl Default for VlcMediaLibraryItem {
    fn default() -> Self {
        Self {
            library_id: 0,
            display_string: String::new(),
            mrl: None,
            kind: VLCMediaLibraryItemKind::MediaItem,
            media_type: VLCMediaLibraryMediaType::Unknown,
            favorited: false,
            is_file_backed: true,
            read_only: false,
            number_of_media: 1,
            last_played_date: 0,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

impl VlcMediaLibraryItem {
    /// Creates a new media item descriptor with the given ID and title.
    pub fn media_item(
        library_id: i64,
        title: impl Into<String>,
        media_type: VLCMediaLibraryMediaType,
    ) -> Self {
        Self {
            library_id,
            display_string: title.into(),
            kind: VLCMediaLibraryItemKind::MediaItem,
            media_type,
            number_of_media: 1,
            ..Self::default()
        }
    }

    /// Creates a new playlist descriptor with the given ID, title, and read-only flag.
    pub fn playlist(
        library_id: i64,
        title: impl Into<String>,
        read_only: bool,
        number_of_media: usize,
    ) -> Self {
        Self {
            library_id,
            display_string: title.into(),
            kind: VLCMediaLibraryItemKind::Playlist,
            media_type: VLCMediaLibraryMediaType::Unknown,
            is_file_backed: false,
            read_only,
            number_of_media,
            ..Self::default()
        }
    }

    /// Attaches an MRL to this item.
    pub fn with_mrl(mut self, mrl: impl Into<String>) -> Self {
        self.mrl = Some(mrl.into());
        self
    }

    /// Sets the `favorited` flag.
    pub fn with_favorited(mut self, favorited: bool) -> Self {
        self.favorited = favorited;
        self
    }

    /// Sets `is_file_backed`.
    pub fn with_file_backed(mut self, is_file_backed: bool) -> Self {
        self.is_file_backed = is_file_backed;
        self
    }

    /// Sets `last_played_date`.
    pub fn with_last_played_date(mut self, timestamp: i64) -> Self {
        self.last_played_date = timestamp;
        self
    }

    /// Sets `duration` in VLC ticks.
    pub fn with_duration(mut self, duration: VlcTick) -> Self {
        self.duration = duration;
        self
    }
}

impl VLCMediaLibraryItemProtocol for VlcMediaLibraryItem {
    fn library_id(&self) -> i64 {
        self.library_id
    }

    fn display_string(&self) -> &str {
        &self.display_string
    }

    fn mrl(&self) -> Option<&str> {
        self.mrl.as_deref()
    }

    fn item_kind(&self) -> VLCMediaLibraryItemKind {
        self.kind
    }

    fn media_type(&self) -> VLCMediaLibraryMediaType {
        self.media_type
    }

    fn favorited(&self) -> bool {
        self.favorited
    }

    fn is_file_backed(&self) -> bool {
        self.is_file_backed
    }

    fn is_read_only(&self) -> bool {
        self.read_only
    }

    fn number_of_media(&self) -> usize {
        self.number_of_media
    }

    fn last_played_date(&self) -> i64 {
        self.last_played_date
    }
}

/// Parent container type of a [`VLCLibraryRepresentedItem`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCLibraryParentGroupType {
    #[default]
    Unknown,
    Playlist,
    Album,
    Artist,
    Genre,
    Show,
}

/// Pure-Rust port of forward-declared `@class VLCLibraryRepresentedItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCLibraryRepresentedItem {
    /// Underlying media-library entity (`item`).
    pub item: VlcMediaLibraryItem,
    /// Parent group classification (`parentType`).
    pub parent_type: VLCLibraryParentGroupType,
    /// Whether `parentItem != nil`.
    pub has_parent_item: bool,
    /// Zero-based index inside the parent container, or [`NS_NOT_FOUND`].
    pub position_in_parent: usize,
}

impl VLCLibraryRepresentedItem {
    /// Creates a top-level represented item with no parent container.
    pub fn new(item: VlcMediaLibraryItem) -> Self {
        Self {
            item,
            parent_type: VLCLibraryParentGroupType::Unknown,
            has_parent_item: false,
            position_in_parent: NS_NOT_FOUND,
        }
    }

    /// Creates a represented item positioned inside a playlist or group parent.
    pub fn with_parent(
        item: VlcMediaLibraryItem,
        parent_type: VLCLibraryParentGroupType,
        position_in_parent: usize,
    ) -> Self {
        Self {
            item,
            parent_type,
            has_parent_item: true,
            position_in_parent,
        }
    }
}

/// Input item classification mirroring `enum input_item_type_e`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VLCInputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Stream,
    Playlist,
    Node,
}

/// Pure-Rust port of forward-declared `@class VLCInputItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCInputItem {
    /// Media resource locator (`MRL`).
    pub mrl: String,
    /// Display name (`name`).
    pub name: String,
    /// Title metadata (`title`).
    pub title: String,
    /// Input type (`inputType`).
    pub input_type: VLCInputItemType,
    /// Whether the input represents a network stream (`isStream`).
    pub is_stream: bool,
    /// Playback duration in VLC ticks (`VLC_TICK_INVALID` if unknown).
    pub duration: VlcTick,
    /// Attached metadata dictionary.
    pub meta: VlcMeta,
}

impl Default for VLCInputItem {
    fn default() -> Self {
        Self {
            mrl: String::new(),
            name: String::new(),
            title: String::new(),
            input_type: VLCInputItemType::Unknown,
            is_stream: false,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

impl VLCInputItem {
    /// Creates an input item descriptor with the given MRL, name, and type.
    pub fn new(
        mrl: impl Into<String>,
        name: impl Into<String>,
        input_type: VLCInputItemType,
    ) -> Self {
        let name = name.into();
        let is_stream = matches!(input_type, VLCInputItemType::Stream);
        Self {
            mrl: mrl.into(),
            title: name.clone(),
            name,
            input_type,
            is_stream,
            duration: VLC_TICK_INVALID,
            meta: VlcMeta::new(),
        }
    }
}

/// Selector action associated with an entry in `VLCLibraryMenuController.libraryMenu`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VLCLibraryMenuAction {
    Play,
    AppendToPlayQueue,
    AddToPlaylist,
    RenamePlaylist,
    ToggleFavorite,
    AddFavorite,
    RemoveFavorite,
    ToggleBookmark,
    AddToMediaLibrary,
    RevealInFinder,
    RemoveFromPlaylist,
    MoveToTrash,
    MarkUnplayed,
    ShowInformation,
    AddMedia,
}

/// Pure-Rust representation of a Cocoa `NSMenuItem` inside `libraryMenu`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NSMenuItem {
    /// Localized/display title of the item.
    pub title: String,
    /// Keyboard equivalent string (empty by default).
    pub key_equivalent: String,
    /// SF Symbol icon name (`vlc_setActionImageWithSystemSymbolName:`).
    pub system_symbol_name: Option<String>,
    /// Semantic selector action bound to `VLCLibraryMenuController`.
    pub action: Option<VLCLibraryMenuAction>,
    /// Whether this item is `NSMenuItem.separatorItem`.
    pub is_separator: bool,
    /// Visibility state (`hidden`).
    pub hidden: bool,
    /// Optional submenu attached to this item.
    pub submenu: Option<NSMenu>,
}

impl Default for NSMenuItem {
    fn default() -> Self {
        Self {
            title: String::new(),
            key_equivalent: String::new(),
            system_symbol_name: None,
            action: None,
            is_separator: false,
            hidden: false,
            submenu: None,
        }
    }
}

impl NSMenuItem {
    /// Creates a new menu item with a title, action selector, and SF Symbol.
    pub fn new(
        title: impl Into<String>,
        action: VLCLibraryMenuAction,
        symbol: impl Into<String>,
    ) -> Self {
        Self {
            title: title.into(),
            key_equivalent: String::new(),
            system_symbol_name: Some(symbol.into()),
            action: Some(action),
            is_separator: false,
            hidden: false,
            submenu: None,
        }
    }

    /// Creates a separator item (`[NSMenuItem separatorItem]`).
    pub fn separator() -> Self {
        Self {
            is_separator: true,
            ..Self::default()
        }
    }
}

/// Pure-Rust representation of Cocoa `NSMenu` for `@property (readonly) NSMenu *libraryMenu`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct NSMenu {
    /// Menu title (empty string for the context menu in `VLCLibraryMenuController`).
    pub title: String,
    /// Ordered menu items.
    pub items: Vec<NSMenuItem>,
}

impl NSMenu {
    /// Creates an empty menu with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            items: Vec::new(),
        }
    }

    /// Appends multiple items (`addMenuItemsFromArray:`).
    pub fn add_items(&mut self, items: impl IntoIterator<Item = NSMenuItem>) {
        self.items.extend(items);
    }

    /// Returns the number of items in the menu.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` when the menu contains no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Finds the first item matching `action`.
    pub fn item_with_action(&self, action: VLCLibraryMenuAction) -> Option<&NSMenuItem> {
        self.items.iter().find(|item| item.action == Some(action))
    }
}

/// Lightweight pure-Rust model of Cocoa `NSEvent` passed to `popupMenuWithEvent:forView:`.
#[derive(Debug, Clone, PartialEq)]
pub struct NSEvent {
    /// Window-space click/context-menu coordinates `(x, y)`.
    pub location_in_window: (f64, f64),
    /// Event timestamp in seconds since boot.
    pub timestamp_sec: f64,
    /// Optional window identifier.
    pub window_number: i64,
}

impl Default for NSEvent {
    fn default() -> Self {
        Self {
            location_in_window: (0.0, 0.0),
            timestamp_sec: 0.0,
            window_number: 0,
        }
    }
}

impl NSEvent {
    /// Creates an event at the given window coordinates.
    pub fn new(x: f64, y: f64, timestamp_sec: f64, window_number: i64) -> Self {
        Self {
            location_in_window: (x, y),
            timestamp_sec,
            window_number,
        }
    }
}

/// Lightweight pure-Rust model of Cocoa `NSView` passed to `popupMenuWithEvent:forView:`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NSView {
    /// Accessibility or debug identifier of the target view.
    pub identifier: String,
    /// View bounds `(width, height)` in points.
    pub bounds_size: (u32, u32),
    /// Whether the view is attached to a window (`view.window != nil`).
    pub has_window: bool,
}

impl Default for NSView {
    fn default() -> Self {
        Self {
            identifier: String::new(),
            bounds_size: (0, 0),
            has_window: true,
        }
    }
}

impl NSView {
    /// Creates a view descriptor with an identifier and bounds.
    pub fn new(identifier: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            identifier: identifier.into(),
            bounds_size: (width, height),
            has_window: true,
        }
    }
}

/// Snapshot of a `popupMenuWithEvent:forView:` invocation.
#[derive(Debug, Clone, PartialEq)]
pub struct PopupMenuRecord {
    /// Target view identifier.
    pub view_identifier: String,
    /// Click/anchor coordinates from the triggering `NSEvent`.
    pub location_in_window: (f64, f64),
    /// Actions that are both visible (`!hidden`) and enabled (`validateMenuItem:`).
    pub available_actions: Vec<VLCLibraryMenuAction>,
}

/// Public Objective-C `@interface` contract of `VLCLibraryMenuController`.
pub trait LibraryMenuControlling {
    /// `@property (readonly) NSMenu *libraryMenu;`
    fn library_menu(&self) -> &NSMenu;

    /// Getter for `@property (readwrite, strong, nonatomic) NSArray<VLCLibraryRepresentedItem *> *representedItems;`
    fn represented_items(&self) -> &[VLCLibraryRepresentedItem];

    /// Setter for `@property (readwrite, strong, nonatomic) NSArray<VLCLibraryRepresentedItem *> *representedItems;`
    fn set_represented_items(&mut self, items: Vec<VLCLibraryRepresentedItem>);

    /// Getter for `@property (readwrite, strong, nonatomic) NSArray<VLCInputItem *> *representedInputItems;`
    fn represented_input_items(&self) -> &[VLCInputItem];

    /// Setter for `@property (readwrite, strong, nonatomic) NSArray<VLCInputItem *> *representedInputItems;`
    fn set_represented_input_items(&mut self, items: Vec<VLCInputItem>);

    /// `- (void)popupMenuWithEvent:(NSEvent *)theEvent forView:(NSView *)theView;`
    fn popup_menu_with_event(
        &mut self,
        the_event: &NSEvent,
        the_view: &NSView,
    ) -> VlcResult<PopupMenuRecord>;
}

/// Pure-Rust port of `@interface VLCLibraryMenuController : NSObject`.
///
/// Manages the contextual `libraryMenu` for media-library items (`representedItems`)
/// and filesystem/stream input items (`representedInputItems`), updating item
/// visibility/titles and handling `popupMenuWithEvent:forView:`.
#[derive(Debug, Clone, PartialEq)]
pub struct VLCLibraryMenuController {
    library_menu: NSMenu,
    represented_items: Vec<VLCLibraryRepresentedItem>,
    represented_input_items: Vec<VLCInputItem>,
    segment_type: VLCLibrarySegmentType,
    last_popup: Option<PopupMenuRecord>,
}

impl Default for VLCLibraryMenuController {
    fn default() -> Self {
        Self::new()
    }
}

impl VLCLibraryMenuController {
    /// Initializes a new `VLCLibraryMenuController` and populates `libraryMenu`.
    pub fn new() -> Self {
        let mut controller = Self {
            library_menu: Self::create_library_menu(),
            represented_items: Vec::new(),
            represented_input_items: Vec::new(),
            segment_type: VLCLibrarySegmentType::default(),
            last_popup: None,
        };
        controller.update_menu_items();
        controller
    }

    fn create_library_menu() -> NSMenu {
        let mut menu = NSMenu::new("");
        let mut add_to_playlist = NSMenuItem::new(
            "Add to Playlist",
            VLCLibraryMenuAction::AddToPlaylist,
            "text.badge.plus",
        );
        add_to_playlist.submenu = Some(NSMenu::new(""));

        menu.add_items([
            NSMenuItem::new("Play", VLCLibraryMenuAction::Play, "play.fill"),
            NSMenuItem::new(
                "Append to Play Queue",
                VLCLibraryMenuAction::AppendToPlayQueue,
                "text.line.last.and.arrowtriangle.forward",
            ),
            add_to_playlist,
            NSMenuItem::new(
                "Rename playlist",
                VLCLibraryMenuAction::RenamePlaylist,
                "pencil",
            ),
            NSMenuItem::new(
                "Toggle Favorite",
                VLCLibraryMenuAction::ToggleFavorite,
                "heart",
            ),
            NSMenuItem::new(
                "Toggle Bookmark",
                VLCLibraryMenuAction::ToggleBookmark,
                "bookmark",
            ),
            NSMenuItem::new(
                "Add to Media Library",
                VLCLibraryMenuAction::AddToMediaLibrary,
                "plus.rectangle.on.folder",
            ),
            NSMenuItem::new(
                "Reveal in Finder",
                VLCLibraryMenuAction::RevealInFinder,
                "folder",
            ),
            NSMenuItem::new(
                "Remove from Playlist",
                VLCLibraryMenuAction::RemoveFromPlaylist,
                "minus.circle",
            ),
            NSMenuItem::new(
                "Move to Trash",
                VLCLibraryMenuAction::MoveToTrash,
                "trash",
            ),
            NSMenuItem::new(
                "Mark as Unplayed",
                VLCLibraryMenuAction::MarkUnplayed,
                "eye.slash",
            ),
            NSMenuItem::new(
                "Information...",
                VLCLibraryMenuAction::ShowInformation,
                "info.circle",
            ),
            NSMenuItem::separator(),
            NSMenuItem::new(
                "Add Media Folder...",
                VLCLibraryMenuAction::AddMedia,
                "folder.badge.plus",
            ),
        ]);
        menu
    }

    /// Readonly accessor for `@property (readonly) NSMenu *libraryMenu`.
    pub fn library_menu(&self) -> &NSMenu {
        &self.library_menu
    }

    /// Active library segment context used when updating favorite/history menu items.
    pub fn segment_type(&self) -> VLCLibrarySegmentType {
        self.segment_type
    }

    /// Sets the active library segment context and refreshes menu visibility.
    pub fn set_segment_type(&mut self, segment_type: VLCLibrarySegmentType) {
        self.segment_type = segment_type;
        self.update_menu_items();
    }

    /// Getter for `@property (readwrite, strong, nonatomic) NSArray<VLCLibraryRepresentedItem *> *representedItems`.
    pub fn represented_items(&self) -> &[VLCLibraryRepresentedItem] {
        &self.represented_items
    }

    /// Setter for `@property (readwrite, strong, nonatomic) NSArray<VLCLibraryRepresentedItem *> *representedItems`.
    pub fn set_represented_items(&mut self, items: Vec<VLCLibraryRepresentedItem>) {
        self.represented_items = items;
        self.update_menu_items();
    }

    /// Getter for `@property (readwrite, strong, nonatomic) NSArray<VLCInputItem *> *representedInputItems`.
    pub fn represented_input_items(&self) -> &[VLCInputItem] {
        &self.represented_input_items
    }

    /// Setter for `@property (readwrite, strong, nonatomic) NSArray<VLCInputItem *> *representedInputItems`.
    pub fn set_represented_input_items(&mut self, items: Vec<VLCInputItem>) {
        self.represented_input_items = items;
        self.update_menu_items();
    }

    /// Returns the most recent popup record emitted by [`Self::popup_menu_with_event`].
    pub fn last_popup(&self) -> Option<&PopupMenuRecord> {
        self.last_popup.as_ref()
    }

    /// Returns `true` when `representedItems` can be revealed in Finder.
    pub fn represented_items_can_be_revealed_in_finder(&self) -> bool {
        if self.represented_items.is_empty() {
            return false;
        }
        for represented in &self.represented_items {
            if represented.item.item_kind() == VLCMediaLibraryItemKind::Playlist
                && represented
                    .item
                    .mrl()
                    .map(str::is_empty)
                    .unwrap_or(true)
            {
                return false;
            }
        }
        true
    }

    /// Returns `true` when `represented_item` exposes at least one target media item for info display.
    pub fn represented_item_has_information_target(
        represented_item: &VLCLibraryRepresentedItem,
    ) -> bool {
        represented_item.item.number_of_media() > 0
    }

    /// Validates whether `menu_item` should be enabled (`validateMenuItem:`).
    pub fn validate_menu_item(&self, menu_item: &NSMenuItem) -> bool {
        if menu_item.is_separator {
            return false;
        }
        if menu_item.action == Some(VLCLibraryMenuAction::AddMedia) {
            return true;
        }
        if self.represented_items.is_empty() && self.represented_input_items.is_empty() {
            return false;
        }
        if menu_item.action == Some(VLCLibraryMenuAction::ShowInformation) {
            return self
                .represented_items
                .iter()
                .any(Self::represented_item_has_information_target);
        }
        if menu_item.action == Some(VLCLibraryMenuAction::RevealInFinder)
            && !self.represented_items.is_empty()
        {
            return self.represented_items_can_be_revealed_in_finder();
        }
        true
    }

    /// Recomputes visibility, titles, and favorite/delete actions for `libraryMenu`.
    pub fn update_menu_items(&mut self) {
        let is_favorites_segment = self.segment_type == VLCLibrarySegmentType::Favorites;

        // Empty selection: hide input-specific actions and keep media actions visible (disabled by validateMenuItem:).
        if self.represented_items.is_empty() && self.represented_input_items.is_empty() {
            for item in &mut self.library_menu.items {
                match item.action {
                    Some(
                        VLCLibraryMenuAction::RemoveFromPlaylist
                        | VLCLibraryMenuAction::RenamePlaylist
                        | VLCLibraryMenuAction::MarkUnplayed
                        | VLCLibraryMenuAction::ToggleBookmark
                        | VLCLibraryMenuAction::AddToMediaLibrary,
                    ) => item.hidden = true,
                    Some(
                        VLCLibraryMenuAction::ToggleFavorite
                        | VLCLibraryMenuAction::AddFavorite
                        | VLCLibraryMenuAction::RemoveFavorite,
                    ) => item.hidden = is_favorites_segment,
                    Some(VLCLibraryMenuAction::MoveToTrash) => {
                        item.hidden = false;
                        item.title = "Move to Trash".to_string();
                    }
                    _ => item.hidden = false,
                }
            }
            return;
        }

        if !self.represented_items.is_empty() {
            let can_reveal = self.represented_items_can_be_revealed_in_finder();
            let all_in_playlist = self.represented_items.iter().all(|rep| {
                rep.parent_type == VLCLibraryParentGroupType::Playlist
                    && rep.item.item_kind() == VLCMediaLibraryItemKind::MediaItem
                    && rep.has_parent_item
                    && rep.position_in_parent != NS_NOT_FOUND
            });
            let can_rename_playlist = self.represented_items.len() == 1
                && self.represented_items[0].item.item_kind() == VLCMediaLibraryItemKind::Playlist
                && !self.represented_items[0].item.is_read_only();

            let mut can_mark_unplayed = true;
            let mut all_audio = true;
            let mut all_video = true;
            for rep in &self.represented_items {
                if rep.item.item_kind() != VLCMediaLibraryItemKind::MediaItem
                    || rep.item.last_played_date() <= 0
                {
                    can_mark_unplayed = false;
                    break;
                }
                all_audio &= rep.item.media_type() == VLCMediaLibraryMediaType::Audio;
                all_video &= rep.item.media_type() == VLCMediaLibraryMediaType::Video;
            }

            let any_unfavorited = self
                .represented_items
                .iter()
                .any(|rep| !rep.item.favorited());

            let has_file_backed = self
                .represented_items
                .iter()
                .any(|rep| rep.item.is_file_backed());
            let has_non_file_backed = self
                .represented_items
                .iter()
                .any(|rep| !rep.item.is_file_backed());

            for item in &mut self.library_menu.items {
                match item.action {
                    Some(VLCLibraryMenuAction::ToggleBookmark)
                    | Some(VLCLibraryMenuAction::AddToMediaLibrary) => {
                        item.hidden = true;
                    }
                    Some(VLCLibraryMenuAction::RemoveFromPlaylist) => {
                        item.hidden = !all_in_playlist;
                    }
                    Some(VLCLibraryMenuAction::RenamePlaylist) => {
                        item.hidden = !can_rename_playlist;
                    }
                    Some(VLCLibraryMenuAction::RevealInFinder) => {
                        item.hidden = !can_reveal;
                    }
                    Some(VLCLibraryMenuAction::MarkUnplayed) => {
                        item.hidden = !can_mark_unplayed;
                        item.title = if all_audio {
                            "Mark as Unheard".to_string()
                        } else if all_video {
                            "Mark as Unseen".to_string()
                        } else {
                            "Mark as Unplayed".to_string()
                        };
                    }
                    Some(
                        VLCLibraryMenuAction::ToggleFavorite
                        | VLCLibraryMenuAction::AddFavorite
                        | VLCLibraryMenuAction::RemoveFavorite,
                    ) => {
                        item.hidden = is_favorites_segment;
                        if any_unfavorited {
                            item.title = "Add to Favorites".to_string();
                            item.action = Some(VLCLibraryMenuAction::AddFavorite);
                            item.system_symbol_name = Some("heart".to_string());
                        } else {
                            item.title = "Remove from Favorites".to_string();
                            item.action = Some(VLCLibraryMenuAction::RemoveFavorite);
                            item.system_symbol_name = Some("heart.slash".to_string());
                        }
                    }
                    Some(VLCLibraryMenuAction::MoveToTrash) => {
                        item.hidden = false;
                        item.title = if has_file_backed && has_non_file_backed {
                            "Move to Trash / Delete from Library".to_string()
                        } else if has_file_backed {
                            "Move to Trash".to_string()
                        } else {
                            "Delete from Library".to_string()
                        };
                    }
                    _ => {
                        item.hidden = false;
                    }
                }
            }
            return;
        }

        // Represented input items (browse / network streams).
        let any_stream = self.represented_input_items.iter().any(|i| i.is_stream);
        let bookmarkable = self.represented_input_items.len() == 1
            && self.represented_input_items[0].input_type == VLCInputItemType::Directory;

        for item in &mut self.library_menu.items {
            match item.action {
                Some(VLCLibraryMenuAction::Play)
                | Some(VLCLibraryMenuAction::AppendToPlayQueue)
                | Some(VLCLibraryMenuAction::AddMedia) => {
                    item.hidden = false;
                }
                Some(VLCLibraryMenuAction::RevealInFinder) => {
                    item.hidden = any_stream;
                }
                Some(VLCLibraryMenuAction::MoveToTrash) => {
                    item.hidden = any_stream;
                    item.title = "Move to Trash".to_string();
                }
                Some(VLCLibraryMenuAction::ToggleBookmark)
                | Some(VLCLibraryMenuAction::AddToMediaLibrary) => {
                    item.hidden = !bookmarkable;
                }
                Some(_) => {
                    item.hidden = true;
                }
                None => {
                    // Keep separator visible above Add Media.
                    item.hidden = false;
                }
            }
        }
    }

    /// Port of `- (void)popupMenuWithEvent:(NSEvent *)theEvent forView:(NSView *)theView`.
    ///
    /// Refreshes menu item states, validates target view readiness, and records
    /// the contextual menu popup snapshot for inspection or dispatch.
    pub fn popup_menu_with_event(
        &mut self,
        the_event: &NSEvent,
        the_view: &NSView,
    ) -> VlcResult<PopupMenuRecord> {
        if !the_view.has_window {
            return Err(VlcError::InvalidArg(
                "cannot pop up library menu for a view without a window".to_string(),
            ));
        }

        self.update_menu_items();

        let available_actions = self
            .library_menu
            .items
            .iter()
            .filter(|item| !item.hidden && self.validate_menu_item(item))
            .filter_map(|item| item.action)
            .collect();

        let record = PopupMenuRecord {
            view_identifier: the_view.identifier.clone(),
            location_in_window: the_event.location_in_window,
            available_actions,
        };
        self.last_popup = Some(record.clone());
        Ok(record)
    }
}

impl LibraryMenuControlling for VLCLibraryMenuController {
    fn library_menu(&self) -> &NSMenu {
        self.library_menu()
    }

    fn represented_items(&self) -> &[VLCLibraryRepresentedItem] {
        self.represented_items()
    }

    fn set_represented_items(&mut self, items: Vec<VLCLibraryRepresentedItem>) {
        self.set_represented_items(items);
    }

    fn represented_input_items(&self) -> &[VLCInputItem] {
        self.represented_input_items()
    }

    fn set_represented_input_items(&mut self, items: Vec<VLCInputItem>) {
        self.set_represented_input_items(items);
    }

    fn popup_menu_with_event(
        &mut self,
        the_event: &NSEvent,
        the_view: &NSView,
    ) -> VlcResult<PopupMenuRecord> {
        self.popup_menu_with_event(the_event, the_view)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_menu_layout_and_empty_selection_validation() {
        let controller = VLCLibraryMenuController::new();
        let menu = controller.library_menu();

        assert_eq!(menu.len(), 14);
        assert!(controller.represented_items().is_empty());
        assert!(controller.represented_input_items().is_empty());

        let add_media = menu
            .item_with_action(VLCLibraryMenuAction::AddMedia)
            .expect("Add Media item must exist");
        assert!(!add_media.hidden);
        assert!(controller.validate_menu_item(add_media));

        let play = menu
            .item_with_action(VLCLibraryMenuAction::Play)
            .expect("Play item must exist");
        assert!(!controller.validate_menu_item(play));
    }

    #[test]
    fn represented_media_items_update_favorites_unplayed_and_trash_labels() {
        let mut controller = VLCLibraryMenuController::new();
        let audio = VlcMediaLibraryItem::media_item(
            42,
            "Prelude",
            VLCMediaLibraryMediaType::Audio,
        )
        .with_mrl("file:///Music/prelude.flac")
        .with_favorited(true)
        .with_file_backed(true)
        .with_last_played_date(1_700_000_000)
        .with_duration(vlc_tick_from_sec(185));

        controller.set_represented_items(vec![VLCLibraryRepresentedItem::with_parent(
            audio,
            VLCLibraryParentGroupType::Playlist,
            0,
        )]);

        let menu = controller.library_menu();
        let remove_from_playlist = menu
            .item_with_action(VLCLibraryMenuAction::RemoveFromPlaylist)
            .unwrap();
        assert!(!remove_from_playlist.hidden);

        let mark_unplayed = menu
            .item_with_action(VLCLibraryMenuAction::MarkUnplayed)
            .unwrap();
        assert!(!mark_unplayed.hidden);
        assert_eq!(mark_unplayed.title, "Mark as Unheard");

        let fav = menu
            .item_with_action(VLCLibraryMenuAction::RemoveFavorite)
            .expect("all items favorited should switch action to RemoveFavorite");
        assert_eq!(fav.title, "Remove from Favorites");
        assert_eq!(fav.system_symbol_name.as_deref(), Some("heart.slash"));

        let trash = menu
            .item_with_action(VLCLibraryMenuAction::MoveToTrash)
            .unwrap();
        assert_eq!(trash.title, "Move to Trash");
    }

    #[test]
    fn represented_input_items_toggle_local_and_directory_actions() {
        let mut controller = VLCLibraryMenuController::new();

        let dir = VLCInputItem::new(
            "file:///Users/demo/Movies",
            "Movies",
            VLCInputItemType::Directory,
        );
        controller.set_represented_input_items(vec![dir]);

        let menu = controller.library_menu();
        assert!(!menu.item_with_action(VLCLibraryMenuAction::ToggleBookmark).unwrap().hidden);
        assert!(!menu.item_with_action(VLCLibraryMenuAction::AddToMediaLibrary).unwrap().hidden);
        assert!(!menu.item_with_action(VLCLibraryMenuAction::RevealInFinder).unwrap().hidden);

        let stream = VLCInputItem::new(
            "https://example.org/live.m3u8",
            "Live Stream",
            VLCInputItemType::Stream,
        );
        controller.set_represented_input_items(vec![stream]);

        let menu = controller.library_menu();
        assert!(menu.item_with_action(VLCLibraryMenuAction::RevealInFinder).unwrap().hidden);
        assert!(menu.item_with_action(VLCLibraryMenuAction::MoveToTrash).unwrap().hidden);
        assert!(menu.item_with_action(VLCLibraryMenuAction::ToggleBookmark).unwrap().hidden);
        assert!(!menu.item_with_action(VLCLibraryMenuAction::Play).unwrap().hidden);
    }

    #[test]
    fn popup_menu_with_event_requires_window_and_records_available_actions() {
        let mut controller = VLCLibraryMenuController::new();
        let playlist = VlcMediaLibraryItem::playlist(7, "Roadtrip", false, 3);
        controller.set_represented_items(vec![VLCLibraryRepresentedItem::new(playlist)]);

        let event = NSEvent::new(120.0, 240.0, 10.5, 1);
        let mut detached_view = NSView::new("LibraryCollectionView", 800, 600);
        detached_view.has_window = false;

        assert!(matches!(
            controller.popup_menu_with_event(&event, &detached_view),
            Err(VlcError::InvalidArg(_))
        ));

        let attached_view = NSView::new("LibraryCollectionView", 800, 600);
        let popup = controller
            .popup_menu_with_event(&event, &attached_view)
            .expect("attached view should pop up menu");

        assert_eq!(popup.view_identifier, "LibraryCollectionView");
        assert_eq!(popup.location_in_window, (120.0, 240.0));
        assert!(popup.available_actions.contains(&VLCLibraryMenuAction::Play));
        assert!(popup.available_actions.contains(&VLCLibraryMenuAction::RenamePlaylist));
        assert!(popup.available_actions.contains(&VLCLibraryMenuAction::ShowInformation));
        assert!(!popup.available_actions.contains(&VLCLibraryMenuAction::RevealInFinder));
        assert_eq!(controller.last_popup(), Some(&popup));
    }
}
