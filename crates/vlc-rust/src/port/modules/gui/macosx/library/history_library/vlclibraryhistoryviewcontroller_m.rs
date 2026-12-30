//! Pure-Rust port of `modules/gui/macosx/library/history-library/VLCLibraryHistoryViewController.m`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/library/history-library/VLCLibraryHistoryViewController.m`
//! - Copyright (C) 2026 VLC authors and VideoLAN
//! - Author: Claudio Cambra <developer@claudiocambra.com>
//! - License: GPL-2.0-or-later (preserving upstream videolan/vlc GPL-2.0-or-later / LGPL-2.1-or-later provenance)

#[allow(unused_imports)]
use crate::prelude::*;
use std::collections::BTreeSet;

/// Default placeholder image width in points (`182.0`).
pub const PLACEHOLDER_IMAGE_WIDTH: f64 = 182.0;

/// Default placeholder image height in points (`114.0`).
pub const PLACEHOLDER_IMAGE_HEIGHT: f64 = 114.0;

/// Default video library table view row height (`VLCUIUnits.videoLibraryTableViewRowHeight`).
pub const DEFAULT_VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT: f64 = 48.0;

/// Default header size for collection view section headers (`VLCLibraryCollectionViewSupplementaryElementView.defaultHeaderSize`).
pub const DEFAULT_HEADER_WIDTH: f64 = 200.0;
pub const DEFAULT_HEADER_HEIGHT: f64 = 32.0;

/// Collection view item reuse identifier (`VLCLibraryCollectionViewItemIdentifier`).
pub const COLLECTION_VIEW_ITEM_IDENTIFIER: &str = "VLCLibraryCollectionViewItemIdentifier";

/// Collection view section header supplementary kind (`NSCollectionElementKindSectionHeader`).
pub const COLLECTION_ELEMENT_KIND_SECTION_HEADER: &str = "NSCollectionElementKindSectionHeader";

/// Collection view supplementary header identifier (`VLCLibrarySupplementaryElementViewIdentifier`).
pub const SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER: &str = "VLCLibrarySupplementaryElementViewIdentifier";

/// Collection view supplementary detail nib / class name.
pub const MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_NIB: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailView";

/// Collection view supplementary detail kind.
pub const MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewKind";

/// Collection view supplementary detail identifier.
pub const MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER: &str =
    "VLCLibraryCollectionViewMediaItemSupplementaryDetailViewIdentifier";

/// History table column identifier (`@"history"`).
pub const HISTORY_TABLE_COLUMN_IDENTIFIER: &str = "history";

/// Table cell nib name (`@"VLCLibraryVideoTableCellView"`).
pub const VIDEO_TABLE_CELL_VIEW_NIB: &str = "VLCLibraryVideoTableCellView";

/// Table cell reuse identifier (`@"VLCVideoLibraryTableViewCellIdentifier"`).
pub const VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER: &str =
    "VLCVideoLibraryTableViewCellIdentifier";

/// Double-click selector name on the history table view (`@selector(doubleClickAction:)`).
pub const TABLE_DOUBLE_CLICK_ACTION: &str = "doubleClickAction:";

/// Placeholder image resource name (`NSImage.VLCPlaceholderVideoImage`).
pub const PLACEHOLDER_VIDEO_IMAGE_NAME: &str = "VLCPlaceholderVideoImage";

/// Localized placeholder message displayed when playback history is empty.
pub const EMPTY_HISTORY_PLACEHOLDER_MESSAGE: &str = "Your playback history will appear here.";

/// Notification names observed by `VLCLibraryHistoryViewController`.
pub const NS_CALENDAR_DAY_CHANGED_NOTIFICATION: &str = "NSCalendarDayChangedNotification";
pub const NS_SYSTEM_TIME_ZONE_DID_CHANGE_NOTIFICATION: &str =
    "NSSystemTimeZoneDidChangeNotification";
pub const NS_CURRENT_LOCALE_DID_CHANGE_NOTIFICATION: &str = "NSCurrentLocaleDidChangeNotification";
pub const NS_APPLICATION_DID_BECOME_ACTIVE_NOTIFICATION: &str =
    "NSApplicationDidBecomeActiveNotification";

/// 2D size in Cocoa points.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcSize {
    pub width: f64,
    pub height: f64,
}

impl VlcSize {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Auto Layout size constraint descriptor for the placeholder image view.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum LayoutConstraint {
    WidthEqualTo(f64),
    HeightEqualTo(f64),
}

/// View mode preference for the history library (`VLCLibraryWindowPersistentPreferences.historyLibraryViewMode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibraryViewMode {
    #[default]
    Grid,
    List,
}

/// Library window segment type (`VLCLibrarySegmentType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum LibrarySegmentType {
    Home,
    Video,
    Music,
    Browse,
    Stream,
    #[default]
    History,
}

/// Section/item index path mirroring `NSIndexPath` ordering (`(section, item)`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct IndexPath {
    pub section: usize,
    pub item: usize,
}

impl IndexPath {
    pub const fn new(section: usize, item: usize) -> Self {
        Self { section, item }
    }
}

/// Scroll alignment position (`NSCollectionViewScrollPosition`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum CollectionViewScrollPosition {
    Top,
    CenteredVertically,
    Bottom,
    NearestHorizontalEdge,
}

/// Registered class entry on the collection view.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RegisteredCollectionClass {
    pub class_name: String,
    pub kind: Option<String>,
    pub identifier: String,
}

/// Registered nib entry on a collection view or table view.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RegisteredNib {
    pub nib_name: String,
    pub kind: Option<String>,
    pub identifier: String,
}

/// Table row size style (`NSTableViewRowSizeStyle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TableRowSizeStyle {
    #[default]
    Default,
    Custom,
    Small,
    Medium,
    Large,
}

/// Table view visual style (`NSTableViewStyle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TableViewStyle {
    Automatic,
    #[default]
    FullWidth,
    Inset,
    Plain,
}

/// Table column autoresizing policy (`NSTableViewColumnAutoresizingStyle`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TableColumnAutoresizingStyle {
    NoColumnAutoresizing,
    UniformColumnAutoresizingStyle,
    SequentialColumnAutoresizingStyle,
    ReverseSequentialColumnAutoresizingStyle,
    #[default]
    LastColumnOnly,
    FirstColumnOnly,
}

/// Collection view configuration and runtime state (`VLCLibraryCollectionView`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryCollectionView {
    pub translates_autoresizing_mask_into_constraints: bool,
    pub selectable: bool,
    pub allows_empty_selection: bool,
    pub allows_multiple_selection: bool,
    pub header_reference_size: VlcSize,
    pub registered_classes: Vec<RegisteredCollectionClass>,
    pub registered_nibs: Vec<RegisteredNib>,
    pub selection_index_paths: BTreeSet<IndexPath>,
    pub last_scrolled_items: Option<(Vec<IndexPath>, CollectionViewScrollPosition)>,
}

impl Default for LibraryCollectionView {
    fn default() -> Self {
        let mut view = Self {
            translates_autoresizing_mask_into_constraints: false,
            selectable: true,
            allows_empty_selection: true,
            allows_multiple_selection: true,
            header_reference_size: VlcSize::new(DEFAULT_HEADER_WIDTH, DEFAULT_HEADER_HEIGHT),
            registered_classes: Vec::new(),
            registered_nibs: Vec::new(),
            selection_index_paths: BTreeSet::new(),
            last_scrolled_items: None,
        };
        view.register_class(
            "VLCLibraryCollectionViewItem",
            None,
            COLLECTION_VIEW_ITEM_IDENTIFIER,
        );
        view.register_class(
            "VLCLibraryCollectionViewSupplementaryElementView",
            Some(COLLECTION_ELEMENT_KIND_SECTION_HEADER),
            SUPPLEMENTARY_ELEMENT_VIEW_IDENTIFIER,
        );
        view.register_nib(
            MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_NIB,
            Some(MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_KIND),
            MEDIA_ITEM_SUPPLEMENTARY_DETAIL_VIEW_IDENTIFIER,
        );
        view
    }
}

impl LibraryCollectionView {
    pub fn register_class(
        &mut self,
        class_name: impl Into<String>,
        kind: Option<&str>,
        identifier: impl Into<String>,
    ) {
        self.registered_classes.push(RegisteredCollectionClass {
            class_name: class_name.into(),
            kind: kind.map(str::to_owned),
            identifier: identifier.into(),
        });
    }

    pub fn register_nib(
        &mut self,
        nib_name: impl Into<String>,
        kind: Option<&str>,
        identifier: impl Into<String>,
    ) {
        self.registered_nibs.push(RegisteredNib {
            nib_name: nib_name.into(),
            kind: kind.map(str::to_owned),
            identifier: identifier.into(),
        });
    }

    pub fn scroll_to_items_at_index_paths(
        &mut self,
        index_paths: Vec<IndexPath>,
        scroll_position: CollectionViewScrollPosition,
    ) {
        self.last_scrolled_items = Some((index_paths, scroll_position));
    }
}

/// Delegate configuration for the sectioned history table view (`VLCLibrarySectionedTableViewDelegate`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibrarySectionedTableViewDelegate {
    pub cell_view_identifier: String,
    pub row_height: f64,
    pub shows_mark_unplayed_actions: bool,
}

impl Default for LibrarySectionedTableViewDelegate {
    fn default() -> Self {
        Self {
            cell_view_identifier: VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER.to_string(),
            row_height: DEFAULT_VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT,
            shows_mark_unplayed_actions: true,
        }
    }
}

/// Table view configuration and runtime state (`VLCLibraryTableView`).
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryTableView {
    pub has_header_view: bool,
    pub allows_empty_selection: bool,
    pub allows_multiple_selection: bool,
    pub allows_column_reordering: bool,
    pub allows_expansion_tool_tips: bool,
    pub floats_group_rows: bool,
    pub row_size_style: TableRowSizeStyle,
    pub row_height: f64,
    pub style: TableViewStyle,
    pub column_autoresizing_style: TableColumnAutoresizingStyle,
    pub table_columns: Vec<String>,
    pub registered_nibs: Vec<RegisteredNib>,
    pub double_action: Option<String>,
    pub selected_row: isize,
    pub last_scrolled_row: Option<usize>,
}

impl Default for LibraryTableView {
    fn default() -> Self {
        Self {
            has_header_view: false,
            allows_empty_selection: true,
            allows_multiple_selection: true,
            allows_column_reordering: false,
            allows_expansion_tool_tips: true,
            floats_group_rows: false,
            row_size_style: TableRowSizeStyle::Default,
            row_height: DEFAULT_VIDEO_LIBRARY_TABLE_VIEW_ROW_HEIGHT,
            style: TableViewStyle::FullWidth,
            column_autoresizing_style: TableColumnAutoresizingStyle::LastColumnOnly,
            table_columns: vec![HISTORY_TABLE_COLUMN_IDENTIFIER.to_string()],
            registered_nibs: vec![RegisteredNib {
                nib_name: VIDEO_TABLE_CELL_VIEW_NIB.to_string(),
                kind: None,
                identifier: VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER.to_string(),
            }],
            double_action: Some(TABLE_DOUBLE_CLICK_ACTION.to_string()),
            selected_row: -1,
            last_scrolled_row: None,
        }
    }
}

impl LibraryTableView {
    pub fn scroll_row_to_visible(&mut self, row: usize) {
        self.last_scrolled_row = Some(row);
    }
}

/// Identifies which scroll view container is wrapped inside a `LibraryPage`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HistoryScrollViewKind {
    CollectionScrollView,
    TableScrollView,
}

/// Page payload handed to `VLCLibraryWindow::displayLibraryPage:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct LibraryPage {
    pub view: HistoryScrollViewKind,
    pub shows_page_title: bool,
}

/// Active view state displayed in the target `VLCLibraryWindow`.
#[derive(Debug, Clone, PartialEq)]
pub enum PresentedLibraryContent {
    Empty,
    Page(LibraryPage),
    NoResultsMessage,
    Placeholder {
        image_name: String,
        constraints: Vec<LayoutConstraint>,
        message: String,
    },
}

/// State of the owning `VLCLibraryWindow` observed and updated by the controller.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryWindow {
    pub library_segment_type: LibrarySegmentType,
    pub active_target_view: Option<HistoryScrollViewKind>,
    pub presented_content: PresentedLibraryContent,
    pub display_page_count: usize,
    pub display_no_results_count: usize,
    pub display_placeholder_count: usize,
}

impl Default for LibraryWindow {
    fn default() -> Self {
        Self {
            library_segment_type: LibrarySegmentType::History,
            active_target_view: None,
            presented_content: PresentedLibraryContent::Empty,
            display_page_count: 0,
            display_no_results_count: 0,
            display_placeholder_count: 0,
        }
    }
}

impl LibraryWindow {
    pub fn display_library_page(&mut self, page: LibraryPage) {
        self.active_target_view = Some(page.view);
        self.presented_content = PresentedLibraryContent::Page(page);
        self.display_page_count += 1;
    }

    pub fn display_no_results_message(&mut self) {
        self.active_target_view = None;
        self.presented_content = PresentedLibraryContent::NoResultsMessage;
        self.display_no_results_count += 1;
    }

    pub fn display_library_placeholder_view(
        &mut self,
        image_name: &str,
        constraints: &[LayoutConstraint],
        message: &str,
    ) {
        self.active_target_view = None;
        self.presented_content = PresentedLibraryContent::Placeholder {
            image_name: image_name.to_string(),
            constraints: constraints.to_vec(),
            message: message.to_string(),
        };
        self.display_placeholder_count += 1;
    }
}

/// History data source state (`VLCLibraryHistoryDataSource`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct LibraryHistoryDataSource {
    pub section_count: usize,
    pub filter_string: String,
    pub table_view_active: bool,
    pub reload_count: usize,
    pub last_reload_tick: VlcTick,
}

impl LibraryHistoryDataSource {
    pub fn reload_data(&mut self) {
        self.reload_count += 1;
    }

    pub fn reload_data_at(&mut self, tick: VlcTick) {
        self.reload_count += 1;
        self.last_reload_tick = tick;
    }
}

/// Notifications handled by `-calendarChanged:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HistoryCalendarNotification {
    CalendarDayChanged,
    SystemTimeZoneDidChange,
    CurrentLocaleDidChange,
    ApplicationDidBecomeActive,
}

impl HistoryCalendarNotification {
    pub const ALL: [Self; 4] = [
        Self::CalendarDayChanged,
        Self::SystemTimeZoneDidChange,
        Self::CurrentLocaleDidChange,
        Self::ApplicationDidBecomeActive,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::CalendarDayChanged => NS_CALENDAR_DAY_CHANGED_NOTIFICATION,
            Self::SystemTimeZoneDidChange => NS_SYSTEM_TIME_ZONE_DID_CHANGE_NOTIFICATION,
            Self::CurrentLocaleDidChange => NS_CURRENT_LOCALE_DID_CHANGE_NOTIFICATION,
            Self::ApplicationDidBecomeActive => NS_APPLICATION_DID_BECOME_ACTIVE_NOTIFICATION,
        }
    }

    pub fn from_name(name: &str) -> VlcResult<Self> {
        match name {
            NS_CALENDAR_DAY_CHANGED_NOTIFICATION => Ok(Self::CalendarDayChanged),
            NS_SYSTEM_TIME_ZONE_DID_CHANGE_NOTIFICATION => Ok(Self::SystemTimeZoneDidChange),
            NS_CURRENT_LOCALE_DID_CHANGE_NOTIFICATION => Ok(Self::CurrentLocaleDidChange),
            NS_APPLICATION_DID_BECOME_ACTIVE_NOTIFICATION => Ok(Self::ApplicationDidBecomeActive),
            _ => Err(VlcError::NotFound(format!(
                "unregistered history notification: {name}"
            ))),
        }
    }
}

/// Rust port of `VLCLibraryHistoryViewController`.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcLibraryHistoryViewController {
    pub connected: bool,
    pub library_window: LibraryWindow,
    pub collection_view: LibraryCollectionView,
    pub table_view: LibraryTableView,
    pub table_view_delegate: LibrarySectionedTableViewDelegate,
    pub data_source: LibraryHistoryDataSource,
    pub placeholder_constraints: Vec<LayoutConstraint>,
    pub observed_notifications: Vec<HistoryCalendarNotification>,
}

impl VlcLibraryHistoryViewController {
    /// Mirrors `-[VLCLibraryHistoryViewController initWithLibraryWindow:]`.
    pub fn init_with_library_window(
        library_window: LibraryWindow,
        initial_view_mode: LibraryViewMode,
    ) -> Self {
        let collection_view = LibraryCollectionView::default();
        let table_view = LibraryTableView::default();
        let table_view_delegate = LibrarySectionedTableViewDelegate::default();
        let placeholder_constraints = vec![
            LayoutConstraint::WidthEqualTo(PLACEHOLDER_IMAGE_WIDTH),
            LayoutConstraint::HeightEqualTo(PLACEHOLDER_IMAGE_HEIGHT),
        ];

        let data_source = LibraryHistoryDataSource {
            table_view_active: initial_view_mode == LibraryViewMode::List,
            ..LibraryHistoryDataSource::default()
        };

        let mut controller = Self {
            connected: false,
            library_window,
            collection_view,
            table_view,
            table_view_delegate,
            data_source,
            placeholder_constraints,
            observed_notifications: HistoryCalendarNotification::ALL.to_vec(),
        };
        controller.connect();
        controller
    }

    /// Mirrors `-[VLCLibraryHistoryViewController currentDataSource]`.
    pub fn current_data_source(&self) -> &LibraryHistoryDataSource {
        &self.data_source
    }

    /// Mutable access to the backing `VLCLibraryHistoryDataSource`.
    pub fn current_data_source_mut(&mut self) -> &mut LibraryHistoryDataSource {
        &mut self.data_source
    }

    /// Mirrors `-[VLCLibraryHistoryViewController placeholderImageViewSizeConstraints]`.
    pub fn placeholder_image_view_size_constraints(&self) -> &[LayoutConstraint] {
        &self.placeholder_constraints
    }

    /// Mirrors `-[VLCLibraryHistoryViewController presentHistoryView]`.
    pub fn present_history_view(&mut self, view_mode: LibraryViewMode) {
        let table_view_active = view_mode == LibraryViewMode::List;
        let mode_changed = self.data_source.table_view_active != table_view_active;
        self.data_source.table_view_active = table_view_active;
        self.data_source.reload_data();
        self.update_presented_view();

        if mode_changed {
            if table_view_active && self.table_view.selected_row >= 0 {
                let row = self.table_view.selected_row as usize;
                self.table_view.scroll_row_to_visible(row);
            } else if !table_view_active && !self.collection_view.selection_index_paths.is_empty() {
                if let Some(&first_selection) = self.collection_view.selection_index_paths.iter().next() {
                    self.collection_view.scroll_to_items_at_index_paths(
                        vec![first_selection],
                        CollectionViewScrollPosition::Top,
                    );
                }
            }
        }
    }

    /// Mirrors `-[VLCLibraryHistoryViewController connect]`.
    pub fn connect(&mut self) {
        self.connected = true;
        self.update_presented_view();
    }

    /// Disconnects the view controller from its library window presentation updates.
    pub fn disconnect(&mut self) {
        self.connected = false;
    }

    /// Mirrors `-[VLCLibraryHistoryViewController updatePresentedView]`.
    pub fn update_presented_view(&mut self) {
        if !self.connected
            || self.library_window.library_segment_type != LibrarySegmentType::History
        {
            return;
        }

        if self.data_source.section_count > 0 {
            let selected_view = if self.data_source.table_view_active {
                HistoryScrollViewKind::TableScrollView
            } else {
                HistoryScrollViewKind::CollectionScrollView
            };

            if self.library_window.active_target_view != Some(selected_view) {
                let page = LibraryPage {
                    view: selected_view,
                    shows_page_title: false,
                };
                self.library_window.display_library_page(page);
            }
        } else if !self.data_source.filter_string.is_empty() {
            self.library_window.display_no_results_message();
        } else {
            self.library_window.display_library_placeholder_view(
                PLACEHOLDER_VIDEO_IMAGE_NAME,
                &self.placeholder_constraints,
                EMPTY_HISTORY_PLACEHOLDER_MESSAGE,
            );
        }
    }

    /// Mirrors `-[VLCLibraryHistoryViewController calendarChanged:]`.
    pub fn calendar_changed(&mut self, notification: HistoryCalendarNotification) {
        if !self.observed_notifications.contains(&notification) {
            return;
        }
        if self.connected
            && self.library_window.library_segment_type == LibrarySegmentType::History
        {
            self.data_source.reload_data();
            // Data source's dataChangedHandler invokes updatePresentedView.
            self.update_presented_view();
        }
    }

    /// Convenience dispatcher for string-named notifications.
    pub fn calendar_changed_by_name(&mut self, notification_name: &str) -> VlcResult<()> {
        let notification = HistoryCalendarNotification::from_name(notification_name)?;
        self.calendar_changed(notification);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_configures_views_constraints_and_placeholder() {
        let ctrl = VlcLibraryHistoryViewController::init_with_library_window(
            LibraryWindow::default(),
            LibraryViewMode::Grid,
        );

        assert!(ctrl.connected);
        assert!(!ctrl.data_source.table_view_active);
        assert_eq!(ctrl.observed_notifications.len(), 4);
        assert_eq!(
            ctrl.placeholder_image_view_size_constraints(),
            &[
                LayoutConstraint::WidthEqualTo(182.0),
                LayoutConstraint::HeightEqualTo(114.0),
            ]
        );
        assert!(!ctrl.collection_view.translates_autoresizing_mask_into_constraints);
        assert!(ctrl.collection_view.allows_multiple_selection);
        assert_eq!(ctrl.collection_view.registered_classes.len(), 2);
        assert_eq!(ctrl.collection_view.registered_nibs.len(), 1);
        assert!(!ctrl.table_view.has_header_view);
        assert_eq!(
            ctrl.table_view.table_columns,
            vec![HISTORY_TABLE_COLUMN_IDENTIFIER.to_string()]
        );
        assert_eq!(
            ctrl.table_view_delegate.cell_view_identifier,
            VIDEO_LIBRARY_TABLE_VIEW_CELL_IDENTIFIER
        );
        assert!(ctrl.table_view_delegate.shows_mark_unplayed_actions);

        match &ctrl.library_window.presented_content {
            PresentedLibraryContent::Placeholder {
                image_name,
                message,
                ..
            } => {
                assert_eq!(image_name, PLACEHOLDER_VIDEO_IMAGE_NAME);
                assert_eq!(message, EMPTY_HISTORY_PLACEHOLDER_MESSAGE);
            }
            other => panic!("expected Placeholder, got {other:?}"),
        }
    }

    #[test]
    fn update_presented_view_switches_between_no_results_and_pages() {
        let mut ctrl = VlcLibraryHistoryViewController::init_with_library_window(
            LibraryWindow::default(),
            LibraryViewMode::Grid,
        );

        ctrl.current_data_source_mut().filter_string = "concert".to_string();
        ctrl.update_presented_view();
        assert_eq!(
            ctrl.library_window.presented_content,
            PresentedLibraryContent::NoResultsMessage
        );

        ctrl.current_data_source_mut().section_count = 3;
        ctrl.update_presented_view();
        assert_eq!(
            ctrl.library_window.presented_content,
            PresentedLibraryContent::Page(LibraryPage {
                view: HistoryScrollViewKind::CollectionScrollView,
                shows_page_title: false,
            })
        );
        let prev_calls = ctrl.library_window.display_page_count;

        // Re-running update_presented_view when the same view is already attached is a no-op.
        ctrl.update_presented_view();
        assert_eq!(ctrl.library_window.display_page_count, prev_calls);
    }

    #[test]
    fn present_history_view_scrolls_selection_on_mode_change() {
        let mut ctrl = VlcLibraryHistoryViewController::init_with_library_window(
            LibraryWindow::default(),
            LibraryViewMode::Grid,
        );
        ctrl.data_source.section_count = 2;
        ctrl.table_view.selected_row = 4;
        ctrl.collection_view
            .selection_index_paths
            .insert(IndexPath::new(1, 2));
        ctrl.collection_view
            .selection_index_paths
            .insert(IndexPath::new(0, 5));

        ctrl.present_history_view(LibraryViewMode::List);
        assert!(ctrl.data_source.table_view_active);
        assert_eq!(ctrl.table_view.last_scrolled_row, Some(4));
        assert_eq!(
            ctrl.library_window.active_target_view,
            Some(HistoryScrollViewKind::TableScrollView)
        );

        ctrl.present_history_view(LibraryViewMode::Grid);
        assert!(!ctrl.data_source.table_view_active);
        assert_eq!(
            ctrl.collection_view.last_scrolled_items,
            Some((
                vec![IndexPath::new(0, 5)],
                CollectionViewScrollPosition::Top
            ))
        );
    }

    #[test]
    fn calendar_changed_respects_connection_and_active_segment() {
        let mut ctrl = VlcLibraryHistoryViewController::init_with_library_window(
            LibraryWindow::default(),
            LibraryViewMode::Grid,
        );
        let before = ctrl.data_source.reload_count;

        ctrl.calendar_changed_by_name(NS_CALENDAR_DAY_CHANGED_NOTIFICATION)
            .expect("known notification");
        assert_eq!(ctrl.data_source.reload_count, before + 1);

        ctrl.library_window.library_segment_type = LibrarySegmentType::Video;
        ctrl.calendar_changed(HistoryCalendarNotification::CurrentLocaleDidChange);
        assert_eq!(ctrl.data_source.reload_count, before + 1);

        ctrl.library_window.library_segment_type = LibrarySegmentType::History;
        ctrl.disconnect();
        ctrl.calendar_changed(HistoryCalendarNotification::ApplicationDidBecomeActive);
        assert_eq!(ctrl.data_source.reload_count, before + 1);

        assert!(ctrl.calendar_changed_by_name("UnknownNotification").is_err());
    }
}
