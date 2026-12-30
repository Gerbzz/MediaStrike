//! Pure-Rust port of `modules/gui/macosx/library/media-source/VLCMediaSourceCollectionViewItem.m`.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` (`modules/gui/macosx/library/media-source/VLCMediaSourceCollectionViewItem.m`
//!   and `VLCMediaSourceCollectionViewItem.h`)
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (upstream macOS interface module is GPL-2.0-or-later)
//!
//! Models the collection-view item controller for media-source items in the macOS library UI:
//! nib initialization, reuse preparation, input-item representation updates (title, type
//! annotation, asynchronous thumbnail guard, Finder tags), play-queue actions, context-menu
//! selection resolution, and control-click mouse-down handling.

use crate::prelude::*;

/// Collection-view reuse identifier (`VLCMediaSourceCollectionViewItemIdentifier`).
pub const VLC_MEDIA_SOURCE_COLLECTION_VIEW_ITEM_IDENTIFIER: &str =
    "VLCMediaSourceCollectionViewItemIdentifier";

/// Default nib name passed to the superclass initializer in `initWithNibName:bundle:`.
pub const DEFAULT_NIB_NAME: &str = "VLCMediaItemCollectionViewItem";

/// Append-to-end position constant (`-1`) passed to `VLCPlayQueueController`.
pub const PLAY_QUEUE_APPEND_POSITION: isize = -1;

/// Control modifier bit matching AppKit's `NSEventModifierFlagControl` (`1 << 18`).
pub const MODIFIER_FLAG_CONTROL: u32 = 1 << 18;

/// Input item classification mirroring VLC's `enum input_item_type_e`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum InputItemType {
    #[default]
    Unknown,
    File,
    Directory,
    Disc,
    Card,
    Network,
    Playlist,
    Node,
    Stream,
}

impl InputItemType {
    /// Returns the localized-key annotation label displayed on the collection view item, if any.
    ///
    /// Matches the `switch (inputItem.inputType)` branch in `updateRepresentation`:
    /// - `ITEM_TYPE_STREAM` -> `"Stream"`
    /// - `ITEM_TYPE_PLAYLIST` -> `"Playlist"`
    /// - `ITEM_TYPE_DISC` -> `"Disk"`
    /// - all other types -> `None` (annotation field hidden)
    pub const fn annotation_label(self) -> Option<&'static str> {
        match self {
            Self::Stream => Some("Stream"),
            Self::Playlist => Some("Playlist"),
            Self::Disc => Some("Disk"),
            _ => None,
        }
    }
}

/// Decoded thumbnail handle assigned to `mediaImageView.image`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ThumbnailImage {
    pub id: u64,
    pub label: String,
    pub width: u32,
    pub height: u32,
}

impl ThumbnailImage {
    /// Creates a new thumbnail descriptor.
    pub fn new(id: u64, label: impl Into<String>, width: u32, height: u32) -> Self {
        Self {
            id,
            label: label.into(),
            width,
            height,
        }
    }
}

/// Pure-Rust representation of `VLCInputItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputItem {
    /// Identity token corresponding to Objective-C object pointer identity.
    pub id: u64,
    /// Display name (`inputItem.name`).
    pub name: String,
    /// Media Resource Locator (`inputItem.MRL`).
    pub mrl: String,
    /// Media classification (`inputItem.inputType`).
    pub input_type: InputItemType,
    /// macOS Finder tags (`inputItem.finderTags`).
    pub finder_tags: Vec<String>,
    /// Associated core metadata (`vlc_meta_t`).
    pub meta: VlcMeta,
}

impl InputItem {
    /// Creates a new `InputItem` with an explicit identity token, name, MRL, and type.
    pub fn new(
        id: u64,
        name: impl Into<String>,
        mrl: impl Into<String>,
        input_type: InputItemType,
    ) -> Self {
        Self {
            id,
            name: name.into(),
            mrl: mrl.into(),
            input_type,
            finder_tags: Vec::new(),
            meta: VlcMeta::new(),
        }
    }

    /// Attaches Finder tags to this item.
    pub fn with_finder_tags(mut self, tags: Vec<String>) -> Self {
        self.finder_tags = tags;
        self
    }
}

/// State of an AppKit `NSTextField` outlet on the collection view item.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct TextField {
    pub string_value: String,
    pub hidden: bool,
}

/// State of `VLCImageView` (`mediaImageView`) on the collection view item.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct ImageView {
    pub image: Option<ThumbnailImage>,
}

/// Collection-view index path (`NSIndexPath` with section + item).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    /// Creates an index path for `(section, item)`.
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Mouse event descriptor mirroring relevant fields of `NSEvent`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct MouseEvent {
    pub modifier_flags: u32,
    pub x: f64,
    pub y: f64,
    pub click_count: u32,
}

impl MouseEvent {
    /// Creates a mouse event at `(x, y)` with the given modifier flags.
    pub const fn new(modifier_flags: u32, x: f64, y: f64, click_count: u32) -> Self {
        Self {
            modifier_flags,
            x,
            y,
            click_count,
        }
    }

    /// Returns `true` when `NSEventModifierFlagControl` is set.
    pub const fn has_control_modifier(&self) -> bool {
        (self.modifier_flags & MODIFIER_FLAG_CONTROL) != 0
    }
}

/// Outcome of `mouse_down` dispatch.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MouseDownOutcome {
    /// Control-click triggered `openContextMenu:`; `[super mouseDown:]` was not called.
    OpenedContextMenu,
    /// Normal click forwarded to `[super mouseDown:]`.
    ForwardedToSuper,
}

/// Recorded command emitted to `VLCPlayQueueController`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PlayQueueCommand {
    pub input_item_id: u64,
    pub mrl: String,
    pub position: isize,
    pub start_playback: bool,
}

/// Abstraction over `VLCPlayQueueController`.
pub trait PlayQueueController {
    fn add_input_item(
        &mut self,
        item: &InputItem,
        position: isize,
        start_playback: bool,
    ) -> VlcResult<()>;
}

/// Recording implementation of [`PlayQueueController`] for deterministic testing and inspection.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct RecordingPlayQueueController {
    pub commands: Vec<PlayQueueCommand>,
}

impl PlayQueueController for RecordingPlayQueueController {
    fn add_input_item(
        &mut self,
        item: &InputItem,
        position: isize,
        start_playback: bool,
    ) -> VlcResult<()> {
        self.commands.push(PlayQueueCommand {
            input_item_id: item.id,
            mrl: item.mrl.clone(),
            position,
            start_playback,
        });
        Ok(())
    }
}

/// Abstraction over `VLCMediaSourceDataSource`.
pub trait MediaSourceDataSource {
    fn media_source_input_items_at_index_paths(&self, index_paths: &[IndexPath]) -> Vec<InputItem>;
}

/// Abstraction over `VLCLibraryImageCache`.
pub trait LibraryImageCache {
    fn thumbnail_for_input_item(&mut self, item: &InputItem) -> Option<ThumbnailImage>;
}

/// State mirroring `VLCLibraryMenuController` owned lazily by `VLCMediaSourceCollectionViewItem`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LibraryMenuController {
    pub represented_input_items: Vec<InputItem>,
    pub popup_events: Vec<(MouseEvent, String)>,
}

impl LibraryMenuController {
    /// Creates a new menu controller instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a `popupMenuWithEvent:forView:` presentation request.
    pub fn popup_menu_with_event(&mut self, event: MouseEvent, view_id: impl Into<String>) {
        self.popup_events.push((event, view_id.into()));
    }
}

/// Pure-Rust port of `VLCMediaSourceCollectionViewItem`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcMediaSourceCollectionViewItem {
    pub nib_name: String,
    pub bundle_identifier: Option<String>,
    represented_item: Option<InputItem>,
    pub media_title_text_field: TextField,
    pub annotation_text_field: TextField,
    pub secondary_info_text_field: TextField,
    pub media_image_view: ImageView,
    menu_controller: Option<LibraryMenuController>,
    pub view_id: String,
    pub reuse_count: usize,
    pub super_mouse_down_count: usize,
}

impl Default for VlcMediaSourceCollectionViewItem {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcMediaSourceCollectionViewItem {
    /// Creates an item using the default nib name `"VLCMediaItemCollectionViewItem"`.
    pub fn new() -> Self {
        Self::with_nib_name(None, None)
    }

    /// Port of `- (instancetype)initWithNibName:(NSNibName)nibNameOrNil bundle:(NSBundle *)nibBundleOrNil`.
    ///
    /// Upstream always forwards `@"VLCMediaItemCollectionViewItem"` to `super`, ignoring `nibNameOrNil`.
    pub fn with_nib_name(
        _nib_name_or_nil: Option<&str>,
        bundle_identifier: Option<&str>,
    ) -> Self {
        Self {
            nib_name: DEFAULT_NIB_NAME.to_string(),
            bundle_identifier: bundle_identifier.map(str::to_string),
            represented_item: None,
            media_title_text_field: TextField::default(),
            annotation_text_field: TextField::default(),
            secondary_info_text_field: TextField::default(),
            media_image_view: ImageView::default(),
            menu_controller: None,
            view_id: VLC_MEDIA_SOURCE_COLLECTION_VIEW_ITEM_IDENTIFIER.to_string(),
            reuse_count: 0,
            super_mouse_down_count: 0,
        }
    }

    /// Port of `- (void)prepareForReuse`.
    pub fn prepare_for_reuse(&mut self) {
        self.reuse_count += 1;
        self.represented_item = None;
    }

    /// Returns the currently represented input item, if any.
    pub fn represented_item(&self) -> Option<&InputItem> {
        self.represented_item.as_ref()
    }

    /// Port of `- (void)setRepresentedItem:(VLCInputItem *)representedItem`.
    ///
    /// Performs an identity guard (`_representedItem == representedItem`) before assigning
    /// and calling `updateRepresentation`.
    pub fn set_represented_item(&mut self, represented_item: Option<InputItem>) {
        self.set_represented_item_with_cache(represented_item, None);
    }

    /// Sets the represented item and optionally resolves thumbnails immediately from `image_cache`.
    pub fn set_represented_item_with_cache(
        &mut self,
        represented_item: Option<InputItem>,
        image_cache: Option<&mut dyn LibraryImageCache>,
    ) {
        let same_identity = self.represented_item.as_ref().map(|item| item.id)
            == represented_item.as_ref().map(|item| item.id);
        if same_identity {
            return;
        }
        self.represented_item = represented_item;
        self.update_representation_with_cache(image_cache);
    }

    /// Port of `- (void)updateRepresentation` without an image cache backend.
    pub fn update_representation(&mut self) {
        self.update_representation_with_cache(None);
    }

    /// Port of `- (void)updateRepresentation`, updating title, type annotation, thumbnail, and Finder tags.
    pub fn update_representation_with_cache(
        &mut self,
        image_cache: Option<&mut dyn LibraryImageCache>,
    ) {
        let Some(input_item) = self.represented_item.clone() else {
            return;
        };

        self.media_title_text_field.string_value = input_item.name.clone();

        match input_item.input_type.annotation_label() {
            Some(label) => {
                self.annotation_text_field.string_value = label.to_string();
                self.annotation_text_field.hidden = false;
            }
            None => {
                self.annotation_text_field.hidden = true;
            }
        }

        if let Some(cache) = image_cache {
            if let Some(thumbnail) = cache.thumbnail_for_input_item(&input_item) {
                let _ = self.apply_thumbnail_if_current(input_item.id, thumbnail);
            }
        }

        if !input_item.finder_tags.is_empty() {
            self.secondary_info_text_field.string_value = input_item.finder_tags.join(", ");
            self.secondary_info_text_field.hidden = false;
        } else {
            self.secondary_info_text_field.hidden = true;
        }
    }

    /// Port of the async thumbnail completion block in `updateRepresentation`.
    ///
    /// Mirrors `if (!strongSelf || strongSelf.representedItem != inputItem) { return; }`:
    /// ignores stale completions if the item was reused or reassigned in the meantime.
    pub fn apply_thumbnail_if_current(
        &mut self,
        expected_item_id: u64,
        thumbnail: ThumbnailImage,
    ) -> bool {
        let is_current = self
            .represented_item
            .as_ref()
            .is_some_and(|item| item.id == expected_item_id);
        if !is_current {
            return false;
        }
        self.media_image_view.image = Some(thumbnail);
        true
    }

    /// Port of `- (IBAction)playInstantly:(id)sender`.
    pub fn play_instantly(&self, play_queue: &mut dyn PlayQueueController) -> VlcResult<()> {
        let Some(item) = self.represented_item.as_ref() else {
            return Err(VlcError::NoObj);
        };
        play_queue.add_input_item(item, PLAY_QUEUE_APPEND_POSITION, true)
    }

    /// Port of `- (IBAction)addToPlayQueue:(id)sender`.
    pub fn add_to_play_queue(&self, play_queue: &mut dyn PlayQueueController) -> VlcResult<()> {
        let Some(item) = self.represented_item.as_ref() else {
            return Err(VlcError::NoObj);
        };
        play_queue.add_input_item(item, PLAY_QUEUE_APPEND_POSITION, false)
    }

    /// Port of `- (void)openContextMenu:(NSEvent *)event`.
    ///
    /// Returns `true` if a data source was present and the context menu was presented;
    /// returns `false` if `collectionView.dataSource` was `nil`.
    pub fn open_context_menu(
        &mut self,
        event: &MouseEvent,
        data_source: Option<&dyn MediaSourceDataSource>,
        selection_index_paths: &[IndexPath],
    ) -> bool {
        let menu_controller = self
            .menu_controller
            .get_or_insert_with(LibraryMenuController::new);

        let Some(data_source) = data_source else {
            return false;
        };

        let selected_input_items =
            data_source.media_source_input_items_at_index_paths(selection_index_paths);

        let represented_in_selection = self.represented_item.as_ref().is_some_and(|rep| {
            selected_input_items
                .iter()
                .any(|input_item| input_item.mrl == rep.mrl)
        });

        let items = if represented_in_selection {
            selected_input_items
        } else {
            self.represented_item
                .as_ref()
                .map(|rep| vec![rep.clone()])
                .unwrap_or_default()
        };

        menu_controller.represented_input_items = items;
        menu_controller.popup_menu_with_event(*event, self.view_id.clone());
        true
    }

    /// Port of `- (void)mouseDown:(NSEvent *)event`.
    pub fn mouse_down(
        &mut self,
        event: &MouseEvent,
        data_source: Option<&dyn MediaSourceDataSource>,
        selection_index_paths: &[IndexPath],
    ) -> MouseDownOutcome {
        if event.has_control_modifier() {
            let _ = self.open_context_menu(event, data_source, selection_index_paths);
            return MouseDownOutcome::OpenedContextMenu;
        }
        self.super_mouse_down_count += 1;
        MouseDownOutcome::ForwardedToSuper
    }

    /// Returns the lazily-created menu controller, if initialized.
    pub fn menu_controller(&self) -> Option<&LibraryMenuController> {
        self.menu_controller.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    struct MapDataSource {
        items: HashMap<IndexPath, InputItem>,
    }

    impl MediaSourceDataSource for MapDataSource {
        fn media_source_input_items_at_index_paths(
            &self,
            index_paths: &[IndexPath],
        ) -> Vec<InputItem> {
            index_paths
                .iter()
                .filter_map(|path| self.items.get(path).cloned())
                .collect()
        }
    }

    struct StubImageCache {
        thumbs: HashMap<u64, ThumbnailImage>,
    }

    impl LibraryImageCache for StubImageCache {
        fn thumbnail_for_input_item(&mut self, item: &InputItem) -> Option<ThumbnailImage> {
            self.thumbs.get(&item.id).cloned()
        }
    }

    #[test]
    fn init_and_representation_updates_fields_by_type_and_tags() {
        let mut item = VlcMediaSourceCollectionViewItem::with_nib_name(
            Some("CustomIgnoredNib"),
            Some("org.videolan.vlc"),
        );
        assert_eq!(item.nib_name, DEFAULT_NIB_NAME);
        assert_eq!(
            VLC_MEDIA_SOURCE_COLLECTION_VIEW_ITEM_IDENTIFIER,
            "VLCMediaSourceCollectionViewItemIdentifier"
        );

        let stream = InputItem::new(10, "Radio Stream", "https://example.org/live", InputItemType::Stream)
            .with_finder_tags(vec!["Live".into(), "Favorites".into()]);
        item.set_represented_item(Some(stream));
        assert_eq!(item.media_title_text_field.string_value, "Radio Stream");
        assert_eq!(item.annotation_text_field.string_value, "Stream");
        assert!(!item.annotation_text_field.hidden);
        assert_eq!(
            item.secondary_info_text_field.string_value,
            "Live, Favorites"
        );
        assert!(!item.secondary_info_text_field.hidden);

        let disc = InputItem::new(11, "DVD Volume", "dvd:///dev/rdisk2", InputItemType::Disc);
        item.set_represented_item(Some(disc));
        assert_eq!(item.annotation_text_field.string_value, "Disk");
        assert!(!item.annotation_text_field.hidden);
        assert!(item.secondary_info_text_field.hidden);

        let file = InputItem::new(12, "Movie.mkv", "file:///Movies/Movie.mkv", InputItemType::File);
        item.set_represented_item(Some(file));
        assert!(item.annotation_text_field.hidden);
    }

    #[test]
    fn stale_thumbnail_completion_is_ignored_after_reuse_or_reassignment() {
        let mut cache = StubImageCache {
            thumbs: HashMap::from([(1, ThumbnailImage::new(100, "thumb-1", 128, 128))]),
        };
        let mut view_item = VlcMediaSourceCollectionViewItem::new();
        let first = InputItem::new(1, "Track 1", "file:///1.mp3", InputItemType::File);
        view_item.set_represented_item_with_cache(Some(first), Some(&mut cache));
        assert_eq!(
            view_item.media_image_view.image.as_ref().map(|t| t.id),
            Some(100)
        );

        view_item.prepare_for_reuse();
        assert!(view_item.represented_item().is_none());
        assert_eq!(view_item.reuse_count, 1);

        let late_thumb = ThumbnailImage::new(101, "stale-thumb", 64, 64);
        assert!(!view_item.apply_thumbnail_if_current(1, late_thumb));
        assert_eq!(
            view_item.media_image_view.image.as_ref().map(|t| t.id),
            Some(100)
        );

        let second = InputItem::new(2, "Track 2", "file:///2.mp3", InputItemType::Playlist);
        view_item.set_represented_item(Some(second));
        assert_eq!(view_item.annotation_text_field.string_value, "Playlist");
        let fresh_thumb = ThumbnailImage::new(200, "fresh-thumb", 256, 256);
        assert!(view_item.apply_thumbnail_if_current(2, fresh_thumb));
        assert_eq!(
            view_item.media_image_view.image.as_ref().map(|t| t.id),
            Some(200)
        );
    }

    #[test]
    fn play_queue_actions_append_at_minus_one_with_expected_start_flag() {
        let mut item = VlcMediaSourceCollectionViewItem::new();
        let mut queue = RecordingPlayQueueController::default();

        assert_eq!(item.play_instantly(&mut queue), Err(VlcError::NoObj));

        let media = InputItem::new(42, "Clip", "file:///clip.mp4", InputItemType::File);
        item.set_represented_item(Some(media));

        item.play_instantly(&mut queue).expect("play_instantly succeeds");
        item.add_to_play_queue(&mut queue)
            .expect("add_to_play_queue succeeds");

        assert_eq!(
            queue.commands,
            vec![
                PlayQueueCommand {
                    input_item_id: 42,
                    mrl: "file:///clip.mp4".into(),
                    position: PLAY_QUEUE_APPEND_POSITION,
                    start_playback: true,
                },
                PlayQueueCommand {
                    input_item_id: 42,
                    mrl: "file:///clip.mp4".into(),
                    position: PLAY_QUEUE_APPEND_POSITION,
                    start_playback: false,
                },
            ]
        );
    }

    #[test]
    fn context_menu_and_mouse_down_resolve_selection_by_mrl_and_control_modifier() {
        let rep = InputItem::new(1, "Alpha", "file:///alpha.mkv", InputItemType::File);
        let other = InputItem::new(2, "Beta", "file:///beta.mkv", InputItemType::File);
        let ds = MapDataSource {
            items: HashMap::from([
                (IndexPath::new(0, 0), rep.clone()),
                (IndexPath::new(0, 1), other.clone()),
            ]),
        };

        let mut item = VlcMediaSourceCollectionViewItem::new();
        item.set_represented_item(Some(rep.clone()));

        // Normal click forwards to super.
        let normal_click = MouseEvent::new(0, 12.0, 24.0, 1);
        assert_eq!(
            item.mouse_down(&normal_click, Some(&ds), &[IndexPath::new(0, 0)]),
            MouseDownOutcome::ForwardedToSuper
        );
        assert_eq!(item.super_mouse_down_count, 1);
        assert!(item.menu_controller().is_none());

        // Control-click when represented item is not in selection falls back to @[representedItem].
        let ctrl_click = MouseEvent::new(MODIFIER_FLAG_CONTROL, 15.0, 30.0, 1);
        assert_eq!(
            item.mouse_down(&ctrl_click, Some(&ds), &[IndexPath::new(0, 1)]),
            MouseDownOutcome::OpenedContextMenu
        );
        assert_eq!(item.super_mouse_down_count, 1);
        let menu = item.menu_controller().expect("menu controller initialized");
        assert_eq!(menu.represented_input_items, vec![rep.clone()]);
        assert_eq!(menu.popup_events.len(), 1);

        // Control-click when represented item is part of selection uses all selected items.
        assert!(item.open_context_menu(
            &ctrl_click,
            Some(&ds),
            &[IndexPath::new(0, 0), IndexPath::new(0, 1)],
        ));
        let menu = item.menu_controller().expect("menu controller initialized");
        assert_eq!(menu.represented_input_items, vec![rep, other]);
        assert_eq!(menu.popup_events.len(), 2);

        // Missing data source initializes menu controller lazily and aborts popup.
        assert!(!item.open_context_menu(&ctrl_click, None, &[]));
    }
}
