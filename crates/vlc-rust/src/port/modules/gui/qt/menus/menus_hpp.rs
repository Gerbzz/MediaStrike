//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/menus/menus.hpp`.
//!
//! Copyright (C) 2006 the VideoLAN team
//! Authors: Clément Stenac <zorglub@videolan.org>
//!          Jean-Baptiste Kempf <jb@videolan.org>
//!
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later)
//! as published by the Free Software Foundation.

#[allow(unused_imports)]
use crate::prelude::*;

use std::sync::{Mutex, OnceLock};

/// Upstream header guard equivalent (`QVLC_MENUS_H_`).
pub const QVLC_MENUS_H: bool = true;

/// Opaque Qt interface descriptor corresponding to `qt_intf_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QtIntf {
    pub id: u64,
    pub module_name: String,
    pub has_playlist: bool,
    pub has_active_input: bool,
    pub minimal_view: bool,
}

impl QtIntf {
    /// Creates a new `QtIntf` context with the given unique identifier.
    pub fn new(id: u64) -> Self {
        Self {
            id,
            module_name: "qt".to_owned(),
            has_playlist: true,
            has_active_input: false,
            minimal_view: false,
        }
    }

    /// Validates that the interface context represents a live `qt_intf_t`.
    pub fn is_valid(&self) -> bool {
        self.id != 0
    }
}

impl Default for QtIntf {
    fn default() -> Self {
        Self::new(1)
    }
}

/// Parent widget / QObject handle corresponding to `QWidget *` / `QObject *`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QWidgetHandle {
    pub id: u64,
    pub object_name: String,
}

impl QWidgetHandle {
    /// Creates a non-null parent widget handle.
    pub fn new(id: u64, object_name: impl Into<String>) -> VlcResult<Self> {
        if id == 0 {
            return Err(VlcError::InvalidArg(
                "parent widget handle must not have id 0 (use VlcMenu::from_intf instead)"
                    .to_owned(),
            ));
        }
        Ok(Self {
            id,
            object_name: object_name.into(),
        })
    }
}

/// Individual action, separator, or submenu entry inside a [`VlcMenu`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuEntry {
    Action(MenuAction),
    Separator,
    Submenu(VlcMenu),
}

/// Leaf action metadata stored inside a [`VlcMenu`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuAction {
    pub id: String,
    pub label: String,
    pub enabled: bool,
    pub checkable: bool,
    pub checked: bool,
}

impl MenuAction {
    /// Creates an enabled, non-checkable menu action.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            enabled: true,
            checkable: false,
            checked: false,
        }
    }

    /// Marks the action as checkable with an initial state.
    pub fn with_checked(mut self, checked: bool) -> Self {
        self.checkable = true;
        self.checked = checked;
        self
    }

    /// Sets whether the action is enabled.
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
}

/// Pure-Rust representation of `VLCMenu` (`class VLCMenu : public QMenu`).
///
/// Mirrors the three upstream constructors:
/// - `VLCMenu(qt_intf_t *p_intf)` via [`VlcMenu::from_intf`]
/// - `VLCMenu(const QString &title, qt_intf_t *p_intf)` via [`VlcMenu::with_title_and_intf`]
/// - `VLCMenu(const QString &title, QWidget *parent)` via [`VlcMenu::with_title_and_parent`]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VlcMenu {
    title: String,
    entries: Vec<MenuEntry>,
    is_window: bool,
    transient_parent_set: bool,
    has_parent_widget: bool,
    intf_id: Option<u64>,
    parent_id: Option<u64>,
}

impl VlcMenu {
    /// Mirrors `explicit VLCMenu(qt_intf_t* p_intf) : QMenu()`.
    ///
    /// Asserts (via `VlcResult`) that `p_intf` is valid, and sets the transient
    /// parent when `isWindow()` is true (`QVLCDialog::setWindowTransientParent`).
    pub fn from_intf(p_intf: &QtIntf) -> VlcResult<Self> {
        if !p_intf.is_valid() {
            return Err(VlcError::NoObj);
        }
        let is_window = true;
        let transient_parent_set = is_window;
        Ok(Self {
            title: String::new(),
            entries: Vec::new(),
            is_window,
            transient_parent_set,
            has_parent_widget: false,
            intf_id: Some(p_intf.id),
            parent_id: None,
        })
    }

    /// Mirrors `explicit VLCMenu(const QString& title, qt_intf_t* p_intf) : VLCMenu(p_intf)`.
    pub fn with_title_and_intf(title: impl Into<String>, p_intf: &QtIntf) -> VlcResult<Self> {
        let mut menu = Self::from_intf(p_intf)?;
        menu.set_title(title);
        Ok(menu)
    }

    /// Mirrors `explicit VLCMenu(const QString &title, QWidget *parent) : QMenu(title, parent)`.
    ///
    /// Requires a valid `parent` widget; callers without a parent should use [`VlcMenu::from_intf`].
    pub fn with_title_and_parent(
        title: impl Into<String>,
        parent: &QWidgetHandle,
    ) -> VlcResult<Self> {
        if parent.id == 0 {
            return Err(VlcError::InvalidArg(
                "parent must be non-null; use VlcMenu::from_intf when parent is null".to_owned(),
            ));
        }
        Ok(Self {
            title: title.into(),
            entries: Vec::new(),
            is_window: false,
            transient_parent_set: false,
            has_parent_widget: true,
            intf_id: None,
            parent_id: Some(parent.id),
        })
    }

    /// Sets the menu title (`QMenu::setTitle`).
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    /// Returns the current menu title.
    pub fn title(&self) -> &str {
        &self.title
    }

    /// Returns whether this menu acts as a top-level window (`QWidget::isWindow`).
    pub fn is_window(&self) -> bool {
        self.is_window
    }

    /// Returns whether `QVLCDialog::setWindowTransientParent` was applied.
    pub fn transient_parent_set(&self) -> bool {
        self.transient_parent_set
    }

    /// Returns whether the menu is owned by a `QWidget` parent.
    pub fn has_parent_widget(&self) -> bool {
        self.has_parent_widget
    }

    /// Returns the associated `qt_intf_t` ID if constructed with `from_intf`.
    pub fn intf_id(&self) -> Option<u64> {
        self.intf_id
    }

    /// Returns the parent `QWidget` ID if constructed with `with_title_and_parent`.
    pub fn parent_id(&self) -> Option<u64> {
        self.parent_id
    }

    /// Appends an action entry to the menu.
    pub fn add_action(&mut self, action: MenuAction) {
        self.entries.push(MenuEntry::Action(action));
    }

    /// Appends a separator line to the menu.
    pub fn add_separator(&mut self) {
        self.entries.push(MenuEntry::Separator);
    }

    /// Appends a nested submenu entry to the menu.
    pub fn add_submenu(&mut self, submenu: VlcMenu) {
        self.entries.push(MenuEntry::Submenu(submenu));
    }

    /// Removes all entries from the menu (`QMenu::clear`).
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Returns all entries in insertion order.
    pub fn entries(&self) -> &[MenuEntry] {
        &self.entries
    }

    /// Finds an action by its action ID (searching nested submenus as well).
    pub fn find_action(&self, id: &str) -> Option<&MenuAction> {
        for entry in &self.entries {
            match entry {
                MenuEntry::Action(action) if action.id == id => return Some(action),
                MenuEntry::Submenu(sub) => {
                    if let Some(found) = sub.find_action(id) {
                        return Some(found);
                    }
                }
                _ => {}
            }
        }
        None
    }
}

/// Pure-Rust representation of `RendererMenu` from `custom_menus.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RendererMenu {
    pub menu: VlcMenu,
    pub renderers: Vec<String>,
    pub selected_renderer: Option<String>,
}

impl RendererMenu {
    /// Creates a new renderer discovery menu bound to `p_intf`.
    pub fn new(p_intf: &QtIntf) -> VlcResult<Self> {
        let mut menu = VlcMenu::with_title_and_intf("&Renderer", p_intf)?;
        menu.add_action(MenuAction::new("renderer.local", "<Local>").with_checked(true));
        menu.add_separator();
        menu.add_action(MenuAction::new("renderer.scan", "Scanning...").with_enabled(false));
        Ok(Self {
            menu,
            renderers: Vec::new(),
            selected_renderer: None,
        })
    }
}

/// Friend helper marker corresponding to `friend class MenuFunc;`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MenuFunc;

impl MenuFunc {
    /// Applies a builder function onto `menu`, returning the updated entry count.
    pub fn apply<F>(menu: &mut VlcMenu, builder: F) -> usize
    where
        F: FnOnce(&mut VlcMenu),
    {
        builder(menu);
        menu.entries().len()
    }
}

static RENDERER_MENU: OnceLock<Mutex<Option<RendererMenu>>> = OnceLock::new();

fn renderer_menu_slot() -> &'static Mutex<Option<RendererMenu>> {
    RENDERER_MENU.get_or_init(|| Mutex::new(None))
}

/// Pure-Rust port of `VLCMenuBar` (`class VLCMenuBar : public QObject`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VlcMenuBar {
    pub parent: Option<QWidgetHandle>,
}

impl VlcMenuBar {
    /// Mirrors `VLCMenuBar(QObject* parent = nullptr);`.
    pub fn new(parent: Option<QWidgetHandle>) -> Self {
        Self { parent }
    }

    /// Mirrors `static void freeRendererMenu(){ delete rendererMenu; rendererMenu = NULL; }`.
    pub fn free_renderer_menu() {
        if let Ok(mut guard) = renderer_menu_slot().lock() {
            *guard = None;
        }
    }

    /// Returns whether the static `rendererMenu` singleton is currently allocated.
    pub fn has_renderer_menu() -> bool {
        renderer_menu_slot()
            .lock()
            .map(|guard| guard.is_some())
            .unwrap_or(false)
    }

    /// Allocates (if needed) and updates the static `rendererMenu` singleton.
    pub fn ensure_renderer_menu(p_intf: &QtIntf) -> VlcResult<RendererMenu> {
        let mut guard = renderer_menu_slot()
            .lock()
            .map_err(|_| VlcError::Generic("rendererMenu lock poisoned".to_owned()))?;
        if guard.is_none() {
            *guard = Some(RendererMenu::new(p_intf)?);
        }
        guard
            .as_ref()
            .cloned()
            .ok_or_else(|| VlcError::Generic("failed to initialize rendererMenu".to_owned()))
    }

    /// Mirrors `static QMenu* PopupMenu( qt_intf_t *, bool );`.
    pub fn popup_menu(p_intf: &QtIntf, show: bool) -> VlcResult<VlcMenu> {
        let mut menu = VlcMenu::from_intf(p_intf)?;
        menu.set_title("VLC Popup");
        if !show {
            return Ok(menu);
        }

        Self::popup_menu_playlist_control_entries(&mut menu, p_intf)?;
        menu.add_separator();

        let audio_sub = Self::audio_popup_menu(p_intf, true)?;
        menu.add_submenu(audio_sub);
        let video_sub = Self::video_popup_menu(p_intf, true)?;
        menu.add_submenu(video_sub);

        let mut sub_menu = VlcMenu::with_title_and_intf("Subti&tle", p_intf)?;
        Self::subtitle_menu(&mut sub_menu, true);
        menu.add_submenu(sub_menu);

        menu.add_separator();
        Self::popup_menu_control_entries(&mut menu, true);
        menu.add_separator();
        Self::popup_menu_playlist_entries(&mut menu, p_intf)?;
        Self::popup_menu_static_entries(&mut menu);

        Ok(menu)
    }

    /// Mirrors `static QMenu* AudioPopupMenu( qt_intf_t *, bool );`.
    pub fn audio_popup_menu(p_intf: &QtIntf, show: bool) -> VlcResult<VlcMenu> {
        let mut menu = VlcMenu::with_title_and_intf("&Audio", p_intf)?;
        if show {
            Self::audio_menu(&mut menu);
        }
        Ok(menu)
    }

    /// Mirrors `static QMenu* VideoPopupMenu( qt_intf_t *, bool );`.
    pub fn video_popup_menu(p_intf: &QtIntf, show: bool) -> VlcResult<VlcMenu> {
        let mut menu = VlcMenu::with_title_and_intf("&Video", p_intf)?;
        if show {
            Self::video_menu(&mut menu);
        }
        Ok(menu)
    }

    /// Mirrors `static QMenu* MiscPopupMenu( qt_intf_t *, bool );`.
    pub fn misc_popup_menu(p_intf: &QtIntf, show: bool) -> VlcResult<VlcMenu> {
        let mut menu = VlcMenu::with_title_and_intf("Tools", p_intf)?;
        if show {
            Self::popup_menu_static_entries(&mut menu);
        }
        Ok(menu)
    }

    /// Mirrors `static void FileMenu( qt_intf_t *, QMenu * );`.
    pub fn file_menu(p_intf: &QtIntf, menu: &mut VlcMenu) -> VlcResult<()> {
        if !p_intf.is_valid() {
            return Err(VlcError::NoObj);
        }
        menu.set_title("&Media");
        menu.add_action(MenuAction::new("file.open_file", "&Open File..."));
        menu.add_action(MenuAction::new("file.open_multiple", "Open &Multiple Files..."));
        menu.add_action(MenuAction::new("file.open_folder", "Open F&older..."));
        menu.add_action(MenuAction::new("file.open_disc", "Open &Disc..."));
        menu.add_action(MenuAction::new("file.open_net", "Open &Network Stream..."));
        menu.add_action(MenuAction::new("file.open_capture", "Open &Capture Device..."));
        menu.add_separator();
        menu.add_action(MenuAction::new("file.convert_save", "Conve&rt / Save..."));
        menu.add_action(MenuAction::new("file.stream", "&Stream..."));
        menu.add_separator();
        menu.add_action(MenuAction::new("file.quit", "&Quit"));
        Ok(())
    }

    /// Mirrors `static void ToolsMenu( qt_intf_t *, QMenu * );`.
    pub fn tools_menu(p_intf: &QtIntf, menu: &mut VlcMenu) -> VlcResult<()> {
        if !p_intf.is_valid() {
            return Err(VlcError::NoObj);
        }
        menu.set_title("&Tools");
        menu.add_action(MenuAction::new(
            "tools.effects_and_filters",
            "&Effects and Filters",
        ));
        menu.add_action(MenuAction::new(
            "tools.track_synchronization",
            "&Track Synchronization",
        ));
        menu.add_action(MenuAction::new("tools.media_info", "Media &Information"));
        menu.add_action(MenuAction::new("tools.codec_info", "&Codec Information"));
        menu.add_action(MenuAction::new("tools.vlm", "VLM Confi&guration"));
        menu.add_action(MenuAction::new("tools.program_guide", "&Program Guide"));
        menu.add_action(MenuAction::new("tools.messages", "&Messages"));
        menu.add_action(MenuAction::new(
            "tools.plugins_and_extensions",
            "&Plugins and Extensions",
        ));
        menu.add_separator();
        menu.add_action(MenuAction::new(
            "tools.customize_interface",
            "C&ustomize Interface...",
        ));
        menu.add_action(MenuAction::new("tools.preferences", "&Preferences"));
        Ok(())
    }

    /// Mirrors `static void ViewMenu(qt_intf_t *, QMenu *);`.
    pub fn view_menu(p_intf: &QtIntf, menu: &mut VlcMenu) -> VlcResult<()> {
        if !p_intf.is_valid() {
            return Err(VlcError::NoObj);
        }
        menu.set_title("&View");
        menu.add_action(
            MenuAction::new("view.playlist", "Play&list").with_checked(p_intf.has_playlist),
        );
        menu.add_action(
            MenuAction::new("view.minimal_interface", "Mi&nimal Interface")
                .with_checked(p_intf.minimal_view),
        );
        menu.add_action(
            MenuAction::new("view.fullscreen_interface", "&Fullscreen Interface")
                .with_checked(false),
        );
        menu.add_action(
            MenuAction::new("view.advanced_controls", "&Advanced Controls").with_checked(false),
        );
        menu.add_action(MenuAction::new("view.status_bar", "&Status Bar").with_checked(true));
        menu.add_separator();

        let mut intf_sub = VlcMenu::with_title_and_intf("Add &Interface", p_intf)?;
        Self::interfaces_menu(p_intf, &mut intf_sub)?;
        menu.add_submenu(intf_sub);

        let mut ext_sub = VlcMenu::with_title_and_intf("E&xtensions", p_intf)?;
        Self::extensions_menu(p_intf, &mut ext_sub)?;
        menu.add_submenu(ext_sub);

        Ok(())
    }

    /// Mirrors `static void InterfacesMenu( qt_intf_t *p_intf, QMenu * );`.
    pub fn interfaces_menu(p_intf: &QtIntf, menu: &mut VlcMenu) -> VlcResult<()> {
        if !p_intf.is_valid() {
            return Err(VlcError::NoObj);
        }
        menu.add_action(MenuAction::new("intf.http", "Web"));
        menu.add_action(MenuAction::new("intf.telnet", "Telnet"));
        menu.add_action(MenuAction::new("intf.rc", "Console"));
        menu.add_action(MenuAction::new("intf.gestures", "Mouse Gestures"));
        Ok(())
    }

    /// Mirrors `static void ExtensionsMenu( qt_intf_t *p_intf, QMenu * );`.
    pub fn extensions_menu(p_intf: &QtIntf, menu: &mut VlcMenu) -> VlcResult<()> {
        if !p_intf.is_valid() {
            return Err(VlcError::NoObj);
        }
        menu.add_action(
            MenuAction::new("extensions.empty", "No extensions loaded").with_enabled(false),
        );
        Ok(())
    }

    /// Mirrors `static void NavigMenu( qt_intf_t *, QMenu * );`.
    pub fn navig_menu(p_intf: &QtIntf, menu: &mut VlcMenu) -> VlcResult<()> {
        if !p_intf.is_valid() {
            return Err(VlcError::NoObj);
        }
        menu.set_title("Play&back");
        Self::rebuild_navig_menu(p_intf, menu)
    }

    /// Mirrors `static void RebuildNavigMenu(qt_intf_t *, QMenu *);`.
    pub fn rebuild_navig_menu(p_intf: &QtIntf, menu: &mut VlcMenu) -> VlcResult<()> {
        if !p_intf.is_valid() {
            return Err(VlcError::NoObj);
        }
        menu.clear();
        let active = p_intf.has_active_input;
        menu.add_action(MenuAction::new("navig.title", "&Title").with_enabled(active));
        menu.add_action(MenuAction::new("navig.chapter", "&Chapter").with_enabled(active));
        menu.add_action(MenuAction::new("navig.program", "&Program").with_enabled(active));
        menu.add_action(MenuAction::new("navig.bookmarks", "Custom &Bookmarks").with_enabled(active));
        menu.add_separator();
        let renderer = Self::ensure_renderer_menu(p_intf)?;
        menu.add_submenu(renderer.menu);
        menu.add_separator();
        Self::popup_menu_playlist_control_entries(menu, p_intf)?;
        Ok(())
    }

    /// Mirrors `static void VideoMenu( QMenu * );`.
    pub fn video_menu(menu: &mut VlcMenu) {
        menu.set_title("&Video");
        menu.add_action(MenuAction::new("video.track", "Video &Track"));
        menu.add_separator();
        menu.add_action(MenuAction::new("video.fullscreen", "&Fullscreen").with_checked(false));
        menu.add_action(MenuAction::new("video.always_fit", "Always &Fit Window").with_checked(true));
        menu.add_action(MenuAction::new("video.always_on_top", "Always on &Top").with_checked(false));
        menu.add_separator();
        menu.add_action(MenuAction::new("video.zoom", "&Zoom"));
        menu.add_action(MenuAction::new("video.aspect_ratio", "&Aspect Ratio"));
        menu.add_action(MenuAction::new("video.crop", "&Crop"));
        menu.add_separator();
        menu.add_action(MenuAction::new("video.deinterlace", "&Deinterlace"));
        menu.add_action(MenuAction::new("video.deinterlace_mode", "Deinterlace &Mode"));
        menu.add_separator();
        menu.add_action(MenuAction::new("video.snapshot", "Take &Snapshot"));
    }

    /// Mirrors `static void SubtitleMenu( QMenu *current, bool b_popup = false );`.
    pub fn subtitle_menu(current: &mut VlcMenu, b_popup: bool) {
        current.set_title("Subti&tle");
        current.add_action(MenuAction::new("sub.add_file", "Add &Subtitle File..."));
        current.add_action(MenuAction::new("sub.track", "Sub &Track"));
        if b_popup {
            current.add_separator();
            current.add_action(
                MenuAction::new("sub.popup_sync", "Subtitle &Synchronization"),
            );
        }
    }

    /// Convenience wrapper matching the C++ default argument `b_popup = false`.
    pub fn subtitle_menu_default(current: &mut VlcMenu) {
        Self::subtitle_menu(current, false);
    }

    /// Mirrors `static void AudioMenu( QMenu * );`.
    pub fn audio_menu(menu: &mut VlcMenu) {
        menu.set_title("&Audio");
        menu.add_action(MenuAction::new("audio.track", "Audio &Track"));
        menu.add_action(MenuAction::new("audio.device", "Audio &Device"));
        menu.add_action(MenuAction::new("audio.stereo_mode", "&Stereo Mode"));
        menu.add_separator();
        menu.add_action(MenuAction::new("audio.visualizations", "&Visualizations"));
        menu.add_separator();
        Self::volume_entries(menu);
    }

    /// Mirrors `static void HelpMenu( qt_intf_t *, QMenu *menu );`.
    pub fn help_menu(p_intf: &QtIntf, menu: &mut VlcMenu) -> VlcResult<()> {
        if !p_intf.is_valid() {
            return Err(VlcError::NoObj);
        }
        menu.set_title("&Help");
        menu.add_action(MenuAction::new("help.help", "&Help..."));
        menu.add_action(MenuAction::new("help.updates", "Check for &Updates..."));
        menu.add_separator();
        menu.add_action(MenuAction::new("help.about", "&About"));
        Ok(())
    }

    /// Mirrors `static void PopupMenuStaticEntries( QMenu *menu );`.
    pub fn popup_menu_static_entries(menu: &mut VlcMenu) {
        menu.add_action(MenuAction::new("static.open_media", "&Open Media"));
        menu.add_action(MenuAction::new("static.preferences", "&Preferences"));
        menu.add_action(MenuAction::new("static.quit", "&Quit"));
    }

    /// Mirrors `static void PopupMenuPlaylistEntries( QMenu *menu, qt_intf_t *p_intf );`.
    pub fn popup_menu_playlist_entries(menu: &mut VlcMenu, p_intf: &QtIntf) -> VlcResult<()> {
        if !p_intf.is_valid() {
            return Err(VlcError::NoObj);
        }
        menu.add_action(
            MenuAction::new("playlist.show", "Show Play&list").with_enabled(p_intf.has_playlist),
        );
        menu.add_action(
            MenuAction::new("playlist.add", "Add to Play&list").with_enabled(p_intf.has_playlist),
        );
        Ok(())
    }

    /// Mirrors `static void PopupMenuPlaylistControlEntries( QMenu *menu, qt_intf_t *p_intf );`.
    pub fn popup_menu_playlist_control_entries(
        menu: &mut VlcMenu,
        p_intf: &QtIntf,
    ) -> VlcResult<()> {
        if !p_intf.is_valid() {
            return Err(VlcError::NoObj);
        }
        let active = p_intf.has_active_input;
        menu.add_action(MenuAction::new("control.play_pause", "Play / &Pause"));
        menu.add_action(MenuAction::new("control.stop", "&Stop").with_enabled(active));
        menu.add_action(MenuAction::new("control.previous", "Pre&vious").with_enabled(active));
        menu.add_action(MenuAction::new("control.next", "&Next").with_enabled(active));
        Ok(())
    }

    /// Mirrors `static void PopupMenuControlEntries( QMenu *menu, bool b = true );`.
    pub fn popup_menu_control_entries(menu: &mut VlcMenu, b: bool) {
        menu.add_action(MenuAction::new("control.record", "&Record").with_enabled(b));
        menu.add_action(MenuAction::new("control.speed", "&Speed").with_enabled(b));
        menu.add_action(MenuAction::new("control.jump_to_time", "&Jump to Time").with_enabled(b));
    }

    /// Convenience wrapper matching the C++ default argument `b = true`.
    pub fn popup_menu_control_entries_default(menu: &mut VlcMenu) {
        Self::popup_menu_control_entries(menu, true);
    }

    /// Mirrors `static void VolumeEntries( QMenu *current );`.
    pub fn volume_entries(current: &mut VlcMenu) {
        current.add_action(MenuAction::new("volume.up", "&Increase Volume"));
        current.add_action(MenuAction::new("volume.down", "&Decrease Volume"));
        current.add_action(MenuAction::new("volume.mute", "&Mute").with_checked(false));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vlc_menu_constructors_mirror_transient_and_parent_rules() {
        let intf = QtIntf::new(42);
        let m1 = VlcMenu::from_intf(&intf).expect("valid qt_intf_t");
        assert!(m1.is_window());
        assert!(m1.transient_parent_set());
        assert!(!m1.has_parent_widget());
        assert_eq!(m1.intf_id(), Some(42));

        let m2 = VlcMenu::with_title_and_intf("Audio", &intf).expect("valid title+intf");
        assert_eq!(m2.title(), "Audio");
        assert!(m2.transient_parent_set());

        let parent = QWidgetHandle::new(7, "MainWindow").expect("valid parent");
        let m3 = VlcMenu::with_title_and_parent("Tools", &parent).expect("valid parent menu");
        assert_eq!(m3.title(), "Tools");
        assert!(!m3.is_window());
        assert!(!m3.transient_parent_set());
        assert!(m3.has_parent_widget());
        assert_eq!(m3.parent_id(), Some(7));

        let bad_intf = QtIntf::new(0);
        assert_eq!(VlcMenu::from_intf(&bad_intf), Err(VlcError::NoObj));
        assert!(QWidgetHandle::new(0, "null").is_err());
    }

    #[test]
    fn popup_and_main_menus_populate_expected_entries() {
        let mut intf = QtIntf::new(1);
        intf.has_active_input = true;

        let hidden = VlcMenuBar::popup_menu(&intf, false).expect("hidden popup");
        assert!(hidden.entries().is_empty());

        let shown = VlcMenuBar::popup_menu(&intf, true).expect("shown popup");
        assert!(shown.find_action("control.play_pause").is_some());
        assert!(shown.find_action("audio.mute").is_none());
        assert!(shown.find_action("volume.mute").is_some());
        assert!(shown.find_action("video.snapshot").is_some());
        assert!(shown.find_action("sub.popup_sync").is_some());
        assert!(shown.find_action("static.quit").is_some());

        let mut file = VlcMenu::from_intf(&intf).unwrap();
        VlcMenuBar::file_menu(&intf, &mut file).unwrap();
        assert_eq!(file.title(), "&Media");
        assert!(file.find_action("file.open_file").is_some());
        assert!(file.find_action("file.quit").is_some());

        let mut help = VlcMenu::from_intf(&intf).unwrap();
        VlcMenuBar::help_menu(&intf, &mut help).unwrap();
        assert_eq!(help.title(), "&Help");
        assert!(help.find_action("help.about").is_some());
    }

    #[test]
    fn rebuild_navig_menu_and_renderer_singleton_lifecycle() {
        let mut intf = QtIntf::new(99);
        intf.has_active_input = false;

        VlcMenuBar::free_renderer_menu();
        assert!(!VlcMenuBar::has_renderer_menu());

        let mut navig = VlcMenu::from_intf(&intf).unwrap();
        VlcMenuBar::navig_menu(&intf, &mut navig).unwrap();
        assert!(VlcMenuBar::has_renderer_menu());
        assert!(!navig.find_action("navig.title").unwrap().enabled);

        intf.has_active_input = true;
        VlcMenuBar::rebuild_navig_menu(&intf, &mut navig).unwrap();
        assert!(navig.find_action("navig.title").unwrap().enabled);
        assert!(navig.find_action("renderer.local").is_some());

        VlcMenuBar::free_renderer_menu();
        assert!(!VlcMenuBar::has_renderer_menu());
    }

    #[test]
    fn subtitle_and_control_defaults_respect_flags() {
        let intf = QtIntf::new(5);
        let mut sub_default = VlcMenu::from_intf(&intf).unwrap();
        VlcMenuBar::subtitle_menu_default(&mut sub_default);
        assert!(sub_default.find_action("sub.add_file").is_some());
        assert!(sub_default.find_action("sub.popup_sync").is_none());

        let mut ctrl_disabled = VlcMenu::from_intf(&intf).unwrap();
        VlcMenuBar::popup_menu_control_entries(&mut ctrl_disabled, false);
        assert!(!ctrl_disabled.find_action("control.record").unwrap().enabled);

        let mut ctrl_default = VlcMenu::from_intf(&intf).unwrap();
        VlcMenuBar::popup_menu_control_entries_default(&mut ctrl_default);
        assert!(ctrl_default.find_action("control.record").unwrap().enabled);
    }
}
