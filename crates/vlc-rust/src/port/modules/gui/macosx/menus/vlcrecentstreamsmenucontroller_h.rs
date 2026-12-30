//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/menus/VLCRecentStreamsMenuController.h`.
//!
//! Upstream source: `modules/gui/macosx/menus/VLCRecentStreamsMenuController.h`
//! Copyright (C) 2026 VLC authors and VideoLAN
//! Authors: Felix Paul Kühne <fkuehne -at- videolan -dot- org>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later)

use crate::prelude::*;

/// Maximum number of recent network stream entries populated in the submenu
/// (`params.i_nbResults = 30`).
pub const RECENT_STREAMS_MAX_ITEMS: usize = 30;

/// Title of the menu action that clears the recent network streams history.
pub const CLEAR_MENU_TITLE: &str = "Clear Menu";

/// Action emitted when an item in the recent streams submenu is triggered.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum RecentStreamAction {
    /// Open a previously played network stream identified by its MRL.
    OpenRecentStream { mrl: String },
    /// Clear the persisted recent network stream history.
    ClearRecentStreams,
}

/// A recent network stream record ready to be rendered in the submenu.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct RecentStreamEntry {
    pub mrl: String,
    pub title: String,
}

impl RecentStreamEntry {
    /// Creates a validated stream entry, falling back to `mrl` if `title` is
    /// `None` or empty.
    pub fn new(mrl: impl Into<String>, title: Option<&str>) -> VlcResult<Self> {
        let mrl = mrl.into();
        if mrl.trim().is_empty() {
            return Err(VlcError::InvalidArg(
                "recent stream MRL must not be empty".to_string(),
            ));
        }

        let resolved_title = match title {
            Some(t) if !t.trim().is_empty() => t.to_string(),
            _ => mrl.clone(),
        };

        Ok(Self {
            mrl,
            title: resolved_title,
        })
    }

    /// Builds a recent stream entry from an MRL and `VlcMeta` metadata.
    pub fn from_meta(mrl: impl Into<String>, meta: &VlcMeta) -> VlcResult<Self> {
        Self::new(mrl, meta.get("title"))
    }

    /// Returns the display title for the menu item.
    pub fn display_title(&self) -> &str {
        if self.title.is_empty() {
            &self.mrl
        } else {
            &self.title
        }
    }
}

/// Structural kind of an `NsMenuItem`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NsMenuItemKind {
    #[default]
    Action,
    Separator,
}

/// Pure-Rust representation of Cocoa `NSMenuItem`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NsMenuItem {
    pub kind: NsMenuItemKind,
    pub title: String,
    pub action: Option<RecentStreamAction>,
    pub key_equivalent: String,
    pub represented_object: Option<String>,
    pub tool_tip: Option<String>,
    pub enabled: bool,
}

impl NsMenuItem {
    /// Creates an actionable menu item (`initWithTitle:action:keyEquivalent:`).
    pub fn new(
        title: impl Into<String>,
        action: Option<RecentStreamAction>,
        key_equivalent: impl Into<String>,
    ) -> Self {
        Self {
            kind: NsMenuItemKind::Action,
            title: title.into(),
            action,
            key_equivalent: key_equivalent.into(),
            represented_object: None,
            tool_tip: None,
            enabled: true,
        }
    }

    /// Creates a separator item (`[NSMenuItem separatorItem]`).
    pub fn separator() -> Self {
        Self {
            kind: NsMenuItemKind::Separator,
            title: String::new(),
            action: None,
            key_equivalent: String::new(),
            represented_object: None,
            tool_tip: None,
            enabled: false,
        }
    }

    /// Returns `true` if this menu item is a visual separator.
    pub fn is_separator(&self) -> bool {
        self.kind == NsMenuItemKind::Separator
    }
}

/// Pure-Rust representation of Cocoa `NSMenu`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NsMenu {
    pub title: String,
    pub autoenables_items: bool,
    items: Vec<NsMenuItem>,
}

impl NsMenu {
    /// Creates an empty `NsMenu` with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            autoenables_items: true,
            items: Vec::new(),
        }
    }

    /// Appends a menu item (`addItem:`).
    pub fn add_item(&mut self, item: NsMenuItem) {
        self.items.push(item);
    }

    /// Removes all items from the menu (`removeAllItems`).
    pub fn remove_all_items(&mut self) {
        self.items.clear();
    }

    /// Returns a slice of all items currently in the menu.
    pub fn items(&self) -> &[NsMenuItem] {
        &self.items
    }

    /// Returns the number of items in the menu.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` when the menu contains no items.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Pure-Rust port of `@interface VLCRecentStreamsMenuController : NSObject`
/// declared in `modules/gui/macosx/menus/VLCRecentStreamsMenuController.h`.
///
/// Manages a Cocoa `NSMenu` submenu displaying recently played network
/// streams along with a trailing `"Clear Menu"` action item, and exposes the
/// readonly `has_entries` (`hasEntries`) state.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VLCRecentStreamsMenuController {
    submenu: NsMenu,
    has_entries: bool,
    max_entries: usize,
}

/// Idiomatic Rust case alias for [`VLCRecentStreamsMenuController`].
pub type VlcRecentStreamsMenuController = VLCRecentStreamsMenuController;

impl VLCRecentStreamsMenuController {
    /// Initializes the controller with a target submenu, matching
    /// `- (instancetype)initWithSubmenu:(NSMenu *)submenu`.
    ///
    /// Disables automatic item enabling on the submenu (`autoenablesItems = NO`)
    /// and initializes the menu in its empty state with a disabled
    /// `"Clear Menu"` item.
    pub fn init_with_submenu(mut submenu: NsMenu) -> Self {
        submenu.autoenables_items = false;
        let mut controller = Self {
            submenu,
            has_entries: false,
            max_entries: RECENT_STREAMS_MAX_ITEMS,
        };
        controller.rebuild(&[]);
        controller
    }

    /// Returns whether the submenu currently contains at least one recent
    /// stream entry (`@property (readonly) BOOL hasEntries`).
    pub fn has_entries(&self) -> bool {
        self.has_entries
    }

    /// Returns a shared reference to the managed submenu.
    pub fn submenu(&self) -> &NsMenu {
        &self.submenu
    }

    /// Returns a mutable reference to the managed submenu.
    pub fn submenu_mut(&mut self) -> &mut NsMenu {
        &mut self.submenu
    }

    /// Returns the configured maximum number of recent stream items.
    pub fn max_entries(&self) -> usize {
        self.max_entries
    }

    /// Overrides the maximum number of recent stream items shown in the submenu.
    pub fn set_max_entries(&mut self, max_entries: usize) -> VlcResult<()> {
        if max_entries == 0 {
            return Err(VlcError::InvalidArg(
                "max_entries must be at least 1".to_string(),
            ));
        }
        self.max_entries = max_entries;
        Ok(())
    }

    /// Rebuilds the managed submenu from `entries`, updating `has_entries`.
    ///
    /// Up to `max_entries` valid stream items are added, followed by a separator
    /// (only when at least one entry is present) and a `"Clear Menu"` item
    /// whose `enabled` flag mirrors `has_entries`.
    pub fn rebuild(&mut self, entries: &[RecentStreamEntry]) {
        self.submenu.remove_all_items();
        self.has_entries = false;

        let mut added = 0usize;
        for entry in entries {
            if added >= self.max_entries {
                break;
            }
            if entry.mrl.trim().is_empty() {
                continue;
            }

            let mut item = NsMenuItem::new(
                entry.display_title(),
                Some(RecentStreamAction::OpenRecentStream {
                    mrl: entry.mrl.clone(),
                }),
                "",
            );
            item.represented_object = Some(entry.mrl.clone());
            item.tool_tip = Some(entry.mrl.clone());
            self.submenu.add_item(item);
            added += 1;
        }

        let has_entries = added > 0;
        if has_entries {
            self.submenu.add_item(NsMenuItem::separator());
        }
        self.has_entries = has_entries;

        let mut clear_item = NsMenuItem::new(
            CLEAR_MENU_TITLE,
            Some(RecentStreamAction::ClearRecentStreams),
            "",
        );
        clear_item.enabled = has_entries;
        self.submenu.add_item(clear_item);
    }

    /// Clears all recent stream entries from the submenu and resets `has_entries`
    /// to `false`.
    pub fn clear(&mut self) {
        self.rebuild(&[]);
    }

    /// Invokes the menu item at `index`, returning the triggered
    /// [`RecentStreamAction`] and updating controller state when clearing.
    pub fn activate_item(&mut self, index: usize) -> VlcResult<RecentStreamAction> {
        let item = self.submenu.items().get(index).ok_or_else(|| {
            VlcError::NotFound(format!("menu item index {index} out of bounds"))
        })?;

        if item.is_separator() {
            return Err(VlcError::InvalidArg(
                "cannot activate a separator menu item".to_string(),
            ));
        }

        if !item.enabled {
            return Err(VlcError::InvalidArg(format!(
                "menu item '{}' is disabled",
                item.title
            )));
        }

        let action = item.action.clone().ok_or_else(|| {
            VlcError::InvalidArg(format!("menu item '{}' has no action", item.title))
        })?;

        if matches!(action, RecentStreamAction::ClearRecentStreams) {
            self.clear();
        }

        Ok(action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_with_submenu_disables_autoenable_and_has_no_entries() {
        let submenu = NsMenu::new("Open Recent Stream");
        assert!(submenu.autoenables_items);

        let controller = VLCRecentStreamsMenuController::init_with_submenu(submenu);
        assert!(!controller.has_entries());
        assert!(!controller.submenu().autoenables_items);
        assert_eq!(controller.submenu().len(), 1);

        let clear_item = &controller.submenu().items()[0];
        assert_eq!(clear_item.title, CLEAR_MENU_TITLE);
        assert!(!clear_item.enabled);
        assert_eq!(
            clear_item.action,
            Some(RecentStreamAction::ClearRecentStreams)
        );
    }

    #[test]
    fn rebuild_populates_entries_separator_and_enabled_clear_item() {
        let mut controller =
            VLCRecentStreamsMenuController::init_with_submenu(NsMenu::new("Recent"));
        let mut meta = VlcMeta::new();
        meta.set("title", "Big Buck Bunny");

        let entries = vec![
            RecentStreamEntry::from_meta("https://example.org/bbb.m3u8", &meta)
                .expect("valid stream entry"),
            RecentStreamEntry::new("rtsp://127.0.0.1:8554/live", None)
                .expect("valid stream entry without title"),
        ];

        controller.rebuild(&entries);

        assert!(controller.has_entries());
        let items = controller.submenu().items();
        assert_eq!(items.len(), 4);
        assert_eq!(items[0].title, "Big Buck Bunny");
        assert_eq!(
            items[0].represented_object.as_deref(),
            Some("https://example.org/bbb.m3u8")
        );
        assert_eq!(
            items[0].tool_tip.as_deref(),
            Some("https://example.org/bbb.m3u8")
        );
        assert_eq!(items[1].title, "rtsp://127.0.0.1:8554/live");
        assert!(items[2].is_separator());
        assert_eq!(items[3].title, CLEAR_MENU_TITLE);
        assert!(items[3].enabled);
    }

    #[test]
    fn rebuild_respects_max_entries_limit() {
        let mut controller =
            VLCRecentStreamsMenuController::init_with_submenu(NsMenu::new("Recent"));
        controller
            .set_max_entries(2)
            .expect("positive max_entries succeeds");

        let entries: Vec<RecentStreamEntry> = (0..5)
            .map(|i| RecentStreamEntry::new(format!("https://example.org/{i}"), None).unwrap())
            .collect();

        controller.rebuild(&entries);

        assert!(controller.has_entries());
        // 2 stream items + 1 separator + 1 clear item
        assert_eq!(controller.submenu().len(), 4);
        assert_eq!(controller.submenu().items()[0].title, "https://example.org/0");
        assert_eq!(controller.submenu().items()[1].title, "https://example.org/1");
    }

    #[test]
    fn activate_open_and_clear_items_updates_state() {
        let mut controller =
            VLCRecentStreamsMenuController::init_with_submenu(NsMenu::new("Recent"));
        let entries = vec![
            RecentStreamEntry::new("http://localhost:8080/stream.ts", Some("Local Stream"))
                .unwrap(),
        ];
        controller.rebuild(&entries);

        let open_action = controller
            .activate_item(0)
            .expect("first item opens stream");
        assert_eq!(
            open_action,
            RecentStreamAction::OpenRecentStream {
                mrl: "http://localhost:8080/stream.ts".to_string(),
            }
        );
        assert!(controller.has_entries());

        assert!(controller.activate_item(1).is_err());

        let clear_action = controller
            .activate_item(2)
            .expect("clear item resets menu");
        assert_eq!(clear_action, RecentStreamAction::ClearRecentStreams);
        assert!(!controller.has_entries());
        assert_eq!(controller.submenu().len(), 1);
        assert!(!controller.submenu().items()[0].enabled);
        assert!(controller.activate_item(0).is_err());
    }
}
