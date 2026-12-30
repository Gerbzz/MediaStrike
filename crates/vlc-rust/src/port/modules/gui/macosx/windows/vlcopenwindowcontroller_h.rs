//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/windows/VLCOpenWindowController.h`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/macosx/windows/VLCOpenWindowController.h`
//! - Copyright (C) 2002-2016 VLC authors and VideoLAN
//! - Authors: Jon Lech Johansen, Christophe Massiot, Derk-Jan Hartman, Felix Paul Kühne
//! - License: GPL-2.0-or-later (GNU General Public License v2 or any later version)

use std::fmt;

#[allow(unused_imports)]
use crate::prelude::*;

/// Tab identifier for the "File" open pane.
pub const VLC_OPEN_FILE_TAB_VIEW_ID: &str = "file";
/// Tab identifier for the "Disc" open pane.
pub const VLC_OPEN_DISC_TAB_VIEW_ID: &str = "disc";
/// Tab identifier for the "Network" open pane.
pub const VLC_OPEN_NETWORK_TAB_VIEW_ID: &str = "network";
/// Tab identifier for the "Capture" open pane.
pub const VLC_OPEN_CAPTURE_TAB_VIEW_ID: &str = "capture";
/// Notification name emitted when an MRL/input text field is clicked.
pub const VLC_OPEN_TEXT_FIELD_WAS_CLICKED: &str = "VLCOpenTextFieldWasClicked";

/// Default height of the expanded MRL disclosure box in points.
const MRL_BOX_EXPANDED_HEIGHT: f64 = 42.0;
/// Default subtitle frame rate when none is explicitly chosen.
const DEFAULT_SUBTITLE_FPS: f32 = 25.0;
/// Default screen capture frame rate.
const DEFAULT_SCREEN_FPS: f64 = 10.0;
/// Default UDP port for network stream reception.
const DEFAULT_UDP_PORT: u16 = 1234;

/// Active top-level tab in `VLCOpenWindowController`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum OpenTab {
    #[default]
    File,
    Disc,
    Network,
    Capture,
}

impl OpenTab {
    /// Returns the upstream `NSTabViewItem` identifier string.
    pub const fn identifier(self) -> &'static str {
        match self {
            Self::File => VLC_OPEN_FILE_TAB_VIEW_ID,
            Self::Disc => VLC_OPEN_DISC_TAB_VIEW_ID,
            Self::Network => VLC_OPEN_NETWORK_TAB_VIEW_ID,
            Self::Capture => VLC_OPEN_CAPTURE_TAB_VIEW_ID,
        }
    }

    /// Parses an `NSTabViewItem` identifier string into an [`OpenTab`].
    pub fn from_identifier(id: &str) -> Option<Self> {
        match id {
            VLC_OPEN_FILE_TAB_VIEW_ID => Some(Self::File),
            VLC_OPEN_DISC_TAB_VIEW_ID => Some(Self::Disc),
            VLC_OPEN_NETWORK_TAB_VIEW_ID => Some(Self::Network),
            VLC_OPEN_CAPTURE_TAB_VIEW_ID => Some(Self::Capture),
            _ => None,
        }
    }
}

/// Disc media view state corresponding to the disc sub-views in `VLCOpenWindowController.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DiscMediaKind {
    #[default]
    NoDisc,
    AudioCd,
    Dvd,
    DvdWithoutMenus,
    Vcd,
    BluRay,
}

/// Network stream mode in the Open Network panel.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum NetworkOpenMode {
    #[default]
    HttpOrMrl,
    UdpOrRtp,
}

/// UDP/RTP transport mode inside the UDP configuration panel.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum UdpTransportMode {
    #[default]
    Unicast,
    Multicast,
}

/// Active capture sub-tab inside `captureTabView`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CaptureMode {
    #[default]
    InputDevice,
    Screen,
}

/// Pure-Rust representation of `VLCOpenInputMetadata` forward-declared in
/// `VLCOpenWindowController.h`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcOpenInputMetadata {
    /// Required MRL describing the media resource to open.
    pub mrl_string: String,
    /// Optional human-readable display name for the playqueue item.
    pub item_name: Option<String>,
    /// Optional per-item VLC playback options (e.g. `:input-slave=...`).
    pub playback_options: Vec<String>,
}

impl VlcOpenInputMetadata {
    /// Creates metadata directly from an MRL string.
    pub fn new(mrl_string: impl Into<String>) -> Self {
        Self {
            mrl_string: mrl_string.into(),
            item_name: None,
            playback_options: Vec::new(),
        }
    }

    /// Creates metadata for a local filesystem path (`file://...`), mirroring
    /// `+[VLCOpenInputMetadata inputMetaWithPath:]`.
    pub fn from_path(path: &str) -> Self {
        let mrl = if path.contains("://") {
            path.to_string()
        } else {
            format!("file://{path}")
        };
        let item_name = path
            .rsplit(['/', '\\'])
            .find(|segment| !segment.is_empty())
            .map(str::to_string);
        Self {
            mrl_string: mrl,
            item_name,
            playback_options: Vec::new(),
        }
    }
}

/// Pure-Rust representation of an AppKit `NSTextField` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsTextField {
    pub string_value: String,
    pub placeholder_string: String,
    pub enabled: bool,
    pub hidden: bool,
}

impl NsTextField {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            string_value: text.into(),
            placeholder_string: String::new(),
            enabled: true,
            hidden: false,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSBox` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsBox {
    pub title: String,
    pub hidden: bool,
}

/// Pure-Rust representation of an AppKit `NSButton` outlet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsButton {
    pub title: String,
    pub enabled: bool,
    pub selected: bool,
    pub hidden: bool,
}

impl Default for NsButton {
    fn default() -> Self {
        Self {
            title: String::new(),
            enabled: true,
            selected: false,
            hidden: false,
        }
    }
}

impl NsButton {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            enabled: true,
            selected: false,
            hidden: false,
        }
    }
}

/// Pure-Rust representation of an AppKit `NSTabViewItem`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsTabViewItem {
    pub identifier: String,
    pub label: String,
}

impl NsTabViewItem {
    pub fn new(identifier: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            label: label.into(),
        }
    }
}

/// Pure-Rust representation of an AppKit `NSTabView` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsTabView {
    pub items: Vec<NsTabViewItem>,
    pub selected_index: usize,
}

impl NsTabView {
    pub fn selected_identifier(&self) -> Option<&str> {
        self.items
            .get(self.selected_index)
            .map(|item| item.identifier.as_str())
    }

    pub fn select_by_identifier(&mut self, identifier: &str) -> bool {
        if let Some(idx) = self.items.iter().position(|item| item.identifier == identifier) {
            self.selected_index = idx;
            true
        } else {
            false
        }
    }
}

/// Pure-Rust representation of an AppKit `NSLayoutConstraint` outlet.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NsLayoutConstraint {
    pub constant: f64,
}

/// Pure-Rust representation of an AppKit `NSImageView` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsImageView {
    pub image_name: Option<String>,
    pub hidden: bool,
}

/// Pure-Rust representation of an AppKit `NSView` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsView {
    pub hidden: bool,
}

/// Pure-Rust representation of an AppKit `NSPopUpButton` outlet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsPopUpButton {
    pub items: Vec<String>,
    pub selected_index: usize,
    pub enabled: bool,
    pub hidden: bool,
}

impl Default for NsPopUpButton {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            selected_index: 0,
            enabled: true,
            hidden: false,
        }
    }
}

impl NsPopUpButton {
    pub fn new(items: Vec<String>) -> Self {
        Self {
            items,
            selected_index: 0,
            enabled: true,
            hidden: false,
        }
    }

    pub fn selected_title(&self) -> Option<&str> {
        self.items.get(self.selected_index).map(String::as_str)
    }

    pub fn select_index(&mut self, index: usize) -> bool {
        if index < self.items.len() {
            self.selected_index = index;
            true
        } else {
            false
        }
    }
}

/// Pure-Rust representation of an AppKit `NSStepper` outlet.
#[derive(Debug, Clone, PartialEq)]
pub struct NsStepper {
    pub double_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub increment: f64,
    pub enabled: bool,
}

impl Default for NsStepper {
    fn default() -> Self {
        Self {
            double_value: 0.0,
            min_value: 0.0,
            max_value: 100.0,
            increment: 1.0,
            enabled: true,
        }
    }
}

impl NsStepper {
    pub fn new(value: f64, min_value: f64, max_value: f64, increment: f64) -> Self {
        Self {
            double_value: value.clamp(min_value, max_value),
            min_value,
            max_value,
            increment,
            enabled: true,
        }
    }

    pub fn set_clamped(&mut self, value: f64) {
        self.double_value = value.clamp(self.min_value, self.max_value);
    }
}

/// Pure-Rust representation of an AppKit `NSMatrix` radio group outlet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NsMatrix {
    pub items: Vec<String>,
    pub selected_row: usize,
    pub enabled: bool,
}

impl Default for NsMatrix {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            selected_row: 0,
            enabled: true,
        }
    }
}

impl NsMatrix {
    pub fn new(items: Vec<String>) -> Self {
        Self {
            items,
            selected_row: 0,
            enabled: true,
        }
    }

    pub fn selected_title(&self) -> Option<&str> {
        self.items.get(self.selected_row).map(String::as_str)
    }
}

/// Pure-Rust representation of an AppKit `NSWindow` / `NSPanel` outlet.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsWindow {
    pub title: String,
    pub visible: bool,
}

/// Pure-Rust representation of an AppKit `NSPanel` outlet.
pub type NsPanel = NsWindow;

/// Pure-Rust representation of a Cocoa `NSNotification`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NsNotification {
    pub name: String,
    pub object_tag: Option<String>,
}

impl NsNotification {
    pub fn new(name: impl Into<String>, object_tag: Option<String>) -> Self {
        Self {
            name: name.into(),
            object_tag,
        }
    }
}

/// Rust counterpart of Cocoa's `<NSTabViewDelegate>` protocol used by
/// `VLCOpenWindowController`.
pub trait NsTabViewDelegate {
    /// Port of `- (void)tabView:(NSTabView *)o_tv didSelectTabViewItem:(NSTabViewItem *)o_tvi;`.
    fn tab_view_did_select_tab_view_item(&mut self, tab_view_id: &str, item_id: &str);
}

type OpenFileActionCallback = Box<dyn FnOnce(Vec<VlcOpenInputMetadata>)>;

/// Pure-Rust port of `@interface VLCOpenWindowController : NSWindowController <NSTabViewDelegate>`.
///
/// Mirrors every `IBOutlet`, bound property, and `IBAction`/public method declared
/// in `modules/gui/macosx/windows/VLCOpenWindowController.h`.
pub struct VlcOpenWindowController {
    /* top-level MRL & dialog chrome */
    /// `IBOutlet NSTextField *mrlTextField`
    pub mrl_text_field: NsTextField,
    /// `IBOutlet NSBox *mrlBox`
    pub mrl_box: NsBox,
    /// `IBOutlet NSButton *mrlButton`
    pub mrl_button: NsButton,
    /// `IBOutlet NSButton *mrlButtonLabel`
    pub mrl_button_label: NsButton,
    /// `IBOutlet NSTabView *tabView`
    pub tab_view: NsTabView,
    /// `IBOutlet NSLayoutConstraint *mrlViewHeightConstraint`
    pub mrl_view_height_constraint: NsLayoutConstraint,
    /// `IBOutlet NSButton *okButton`
    pub ok_button: NsButton,
    /// `IBOutlet NSButton *cancelButton`
    pub cancel_button: NsButton,

    /* bottom-line items */
    /// `IBOutlet NSButton *outputCheckbox`
    pub output_checkbox: NsButton,
    /// `IBOutlet NSButton *outputSettingsButton`
    pub output_settings_button: NsButton,

    /* open file */
    /// `IBOutlet NSTextField *fileNameLabel`
    pub file_name_label: NsTextField,
    /// `IBOutlet NSTextField *fileNameStubLabel`
    pub file_name_stub_label: NsTextField,
    /// `IBOutlet NSImageView *fileIconWell`
    pub file_icon_well: NsImageView,
    /// `IBOutlet NSButton *fileBrowseButton`
    pub file_browse_button: NsButton,
    /// `IBOutlet NSButton *fileTreatAsPipeButton`
    pub file_treat_as_pipe_button: NsButton,
    /// `IBOutlet NSButton *fileSlaveCheckbox`
    pub file_slave_checkbox: NsButton,
    /// `IBOutlet NSButton *fileSelectSlaveButton`
    pub file_select_slave_button: NsButton,
    /// `IBOutlet NSTextField *fileSlaveFilenameLabel`
    pub file_slave_filename_label: NsTextField,
    /// `IBOutlet NSImageView *fileSlaveIconWell`
    pub file_slave_icon_well: NsImageView,
    /// `IBOutlet NSTextField *fileSubtitlesFilenameLabel`
    pub file_subtitles_filename_label: NsTextField,
    /// `IBOutlet NSImageView *fileSubtitlesIconWell`
    pub file_subtitles_icon_well: NsImageView,
    /// `IBOutlet NSButton *fileCustomTimingCheckbox`
    pub file_custom_timing_checkbox: NsButton,
    /// `IBOutlet NSTextField *fileStartTimeTextField`
    pub file_start_time_text_field: NsTextField,
    /// `IBOutlet NSTextField *fileStartTimeLabel`
    pub file_start_time_label: NsTextField,
    /// `IBOutlet NSTextField *fileStopTimeTextField`
    pub file_stop_time_text_field: NsTextField,
    /// `IBOutlet NSTextField *fileStopTimeLabel`
    pub file_stop_time_label: NsTextField,

    /* open disc */
    /// `IBOutlet NSPopUpButton *discSelectorPopup`
    pub disc_selector_popup: NsPopUpButton,
    /// `IBOutlet NSView *discNoDiscView`
    pub disc_no_disc_view: NsView,
    /// `IBOutlet NSTextField *discNoDiscLabel`
    pub disc_no_disc_label: NsTextField,
    /// `IBOutlet NSButton *discNoDiscVideoTSButton`
    pub disc_no_disc_video_ts_button: NsButton,
    /// `IBOutlet NSView *discAudioCDView`
    pub disc_audio_cd_view: NsView,
    /// `IBOutlet NSTextField *discAudioCDLabel`
    pub disc_audio_cd_label: NsTextField,
    /// `IBOutlet NSTextField *discAudioCDTrackCountLabel`
    pub disc_audio_cd_track_count_label: NsTextField,
    /// `IBOutlet NSButton *discAudioCDVideoTSButton`
    pub disc_audio_cd_video_ts_button: NsButton,
    /// `IBOutlet NSView *discDVDView`
    pub disc_dvd_view: NsView,
    /// `IBOutlet NSTextField *discDVDLabel`
    pub disc_dvd_label: NsTextField,
    /// `IBOutlet NSButton *discDVDDisableMenusButton`
    pub disc_dvd_disable_menus_button: NsButton,
    /// `IBOutlet NSButton *discDVDVideoTSButton`
    pub disc_dvd_video_ts_button: NsButton,
    /// `IBOutlet NSView *discDVDwomenusView`
    pub disc_dvd_womenus_view: NsView,
    /// `IBOutlet NSTextField *discDVDwomenusLabel`
    pub disc_dvd_womenus_label: NsTextField,
    /// `IBOutlet NSButton *discDVDwomenusEnableMenusButton`
    pub disc_dvd_womenus_enable_menus_button: NsButton,
    /// `IBOutlet NSButton *discDVDwomenusVideoTSButton`
    pub disc_dvd_womenus_video_ts_button: NsButton,
    /// `IBOutlet NSTextField *discDVDwomenusTitleTextField`
    pub disc_dvd_womenus_title_text_field: NsTextField,
    /// `IBOutlet NSTextField *discDVDwomenusTitleLabel`
    pub disc_dvd_womenus_title_label: NsTextField,
    /// `IBOutlet NSStepper *discDVDwomenusTitleStepper`
    pub disc_dvd_womenus_title_stepper: NsStepper,
    /// `IBOutlet NSTextField *discDVDwomenusChapterTextField`
    pub disc_dvd_womenus_chapter_text_field: NsTextField,
    /// `IBOutlet NSTextField *discDVDwomenusChapterLabel`
    pub disc_dvd_womenus_chapter_label: NsTextField,
    /// `IBOutlet NSStepper *discDVDwomenusChapterStepper`
    pub disc_dvd_womenus_chapter_stepper: NsStepper,
    /// `IBOutlet NSView *discVCDView`
    pub disc_vcd_view: NsView,
    /// `IBOutlet NSTextField *discVCDLabel`
    pub disc_vcd_label: NsTextField,
    /// `IBOutlet NSButton *discVCDVideoTSButton`
    pub disc_vcd_video_ts_button: NsButton,
    /// `IBOutlet NSTextField *discVCDTitleTextField`
    pub disc_vcd_title_text_field: NsTextField,
    /// `IBOutlet NSTextField *discVCDTitleLabel`
    pub disc_vcd_title_label: NsTextField,
    /// `IBOutlet NSStepper *discVCDTitleStepper`
    pub disc_vcd_title_stepper: NsStepper,
    /// `IBOutlet NSTextField *discVCDChapterTextField`
    pub disc_vcd_chapter_text_field: NsTextField,
    /// `IBOutlet NSTextField *discVCDChapterLabel`
    pub disc_vcd_chapter_label: NsTextField,
    /// `IBOutlet NSStepper *discVCDChapterStepper`
    pub disc_vcd_chapter_stepper: NsStepper,
    /// `IBOutlet NSView *discBDView`
    pub disc_bd_view: NsView,
    /// `IBOutlet NSTextField *discBDLabel`
    pub disc_bd_label: NsTextField,
    /// `IBOutlet NSButton *discBDVideoTSButton`
    pub disc_bd_video_ts_button: NsButton,

    /* open network */
    /// `IBOutlet NSTextField *netHTTPURLLabel`
    pub net_http_url_label: NsTextField,
    /// `IBOutlet NSTextField *netHTTPURLTextField`
    pub net_http_url_text_field: NsTextField,
    /// `IBOutlet NSTextField *netHelpLabel`
    pub net_help_label: NsTextField,

    /* open UDP stuff panel */
    /// `IBOutlet NSTextField *netHelpUDPLabel`
    pub net_help_udp_label: NsTextField,
    /// `IBOutlet NSMatrix *netUDPProtocolMatrix`
    pub net_udp_protocol_matrix: NsMatrix,
    /// `IBOutlet NSTextField *netUDPProtocolLabel`
    pub net_udp_protocol_label: NsTextField,
    /// `IBOutlet NSTextField *netUDPAddressLabel`
    pub net_udp_address_label: NsTextField,
    /// `IBOutlet NSTextField *netUDPModeLabel`
    pub net_udp_mode_label: NsTextField,
    /// `IBOutlet NSMatrix *netModeMatrix`
    pub net_mode_matrix: NsMatrix,
    /// `IBOutlet NSButton *netOpenUDPButton`
    pub net_open_udp_button: NsButton,
    /// `IBOutlet NSButton *netUDPCancelButton`
    pub net_udp_cancel_button: NsButton,
    /// `IBOutlet NSButton *netUDPOKButton`
    pub net_udp_ok_button: NsButton,
    /// `IBOutlet NSWindow *netUDPPanel`
    pub net_udp_panel: NsWindow,
    /// `IBOutlet NSTextField *netUDPPortTextField`
    pub net_udp_port_text_field: NsTextField,
    /// `IBOutlet NSTextField *netUDPPortLabel`
    pub net_udp_port_label: NsTextField,
    /// `IBOutlet NSStepper *netUDPPortStepper`
    pub net_udp_port_stepper: NsStepper,
    /// `IBOutlet NSTextField *netUDPMAddressTextField`
    pub net_udp_maddress_text_field: NsTextField,
    /// `IBOutlet NSTextField *netUDPMAddressLabel`
    pub net_udp_maddress_label: NsTextField,
    /// `IBOutlet NSTextField *netUDPMPortTextField`
    pub net_udp_mport_text_field: NsTextField,
    /// `IBOutlet NSTextField *netUDPMPortLabel`
    pub net_udp_mport_label: NsTextField,
    /// `IBOutlet NSStepper *netUDPMPortStepper`
    pub net_udp_mport_stepper: NsStepper,

    /* open subtitle file */
    /// `IBOutlet NSButton *fileSubCheckbox`
    pub file_sub_checkbox: NsButton,
    /// `IBOutlet NSButton *fileSubSettingsButton`
    pub file_sub_settings_button: NsButton,
    /// `IBOutlet NSPanel *fileSubSheet`
    pub file_sub_sheet: NsPanel,
    /// `IBOutlet NSTextField *fileSubPathLabel`
    pub file_sub_path_label: NsTextField,
    /// `IBOutlet NSTextField *fileSubPathTextField`
    pub file_sub_path_text_field: NsTextField,
    /// `IBOutlet NSImageView *fileSubIconView`
    pub file_sub_icon_view: NsImageView,
    /// `IBOutlet NSButton *fileSubBrowseButton`
    pub file_sub_browse_button: NsButton,
    /// `IBOutlet NSButton *fileSubOverrideCheckbox`
    pub file_sub_override_checkbox: NsButton,
    /// `IBOutlet NSTextField *fileSubDelayTextField`
    pub file_sub_delay_text_field: NsTextField,
    /// `IBOutlet NSTextField *fileSubDelayLabel`
    pub file_sub_delay_label: NsTextField,
    /// `IBOutlet NSStepper *fileSubDelayStepper`
    pub file_sub_delay_stepper: NsStepper,
    /// `IBOutlet NSTextField *fileSubFPSTextField`
    pub file_sub_fps_text_field: NsTextField,
    /// `IBOutlet NSTextField *fileSubFPSLabel`
    pub file_sub_fps_label: NsTextField,
    /// `IBOutlet NSStepper *fileSubFPSStepper`
    pub file_sub_fps_stepper: NsStepper,
    /// `IBOutlet NSPopUpButton *fileSubEncodingPopup`
    pub file_sub_encoding_popup: NsPopUpButton,
    /// `IBOutlet NSTextField *fileSubEncodingLabel`
    pub file_sub_encoding_label: NsTextField,
    /// `IBOutlet NSPopUpButton *fileSubAlignPopup`
    pub file_sub_align_popup: NsPopUpButton,
    /// `IBOutlet NSTextField *fileSubAlignLabel`
    pub file_sub_align_label: NsTextField,
    /// `IBOutlet NSButton *fileSubOKButton`
    pub file_sub_ok_button: NsButton,
    /// `IBOutlet NSBox *fileSubFontBox`
    pub file_sub_font_box: NsBox,
    /// `IBOutlet NSBox *fileSubFileBox`
    pub file_sub_file_box: NsBox,

    /* generic capturing stuff */
    /// `IBOutlet NSPopUpButton *captureModePopup`
    pub capture_mode_popup: NsPopUpButton,
    /// `IBOutlet NSTabView *captureTabView`
    pub capture_tab_view: NsTabView,

    /* screen support */
    /// `IBOutlet NSTextField *screenFPSTextField`
    pub screen_fps_text_field: NsTextField,
    /// `IBOutlet NSTextField *screenFPSLabel`
    pub screen_fps_label: NsTextField,
    /// `IBOutlet NSStepper *screenFPSStepper`
    pub screen_fps_stepper: NsStepper,
    /// `IBOutlet NSTextField *screenLabel`
    pub screen_label: NsTextField,
    /// `IBOutlet NSPopUpButton *screenPopup`
    pub screen_popup: NsPopUpButton,
    /// `IBOutlet NSTextField *screenLeftTextField`
    pub screen_left_text_field: NsTextField,
    /// `IBOutlet NSTextField *screenLeftLabel`
    pub screen_left_label: NsTextField,
    /// `IBOutlet NSStepper *screenLeftStepper`
    pub screen_left_stepper: NsStepper,
    /// `IBOutlet NSTextField *screenTopTextField`
    pub screen_top_text_field: NsTextField,
    /// `IBOutlet NSTextField *screenTopLabel`
    pub screen_top_label: NsTextField,
    /// `IBOutlet NSStepper *screenTopStepper`
    pub screen_top_stepper: NsStepper,
    /// `IBOutlet NSTextField *screenWidthTextField`
    pub screen_width_text_field: NsTextField,
    /// `IBOutlet NSTextField *screenWidthLabel`
    pub screen_width_label: NsTextField,
    /// `IBOutlet NSStepper *screenWidthStepper`
    pub screen_width_stepper: NsStepper,
    /// `IBOutlet NSTextField *screenHeightTextField`
    pub screen_height_text_field: NsTextField,
    /// `IBOutlet NSTextField *screenHeightLabel`
    pub screen_height_label: NsTextField,
    /// `IBOutlet NSStepper *screenHeightStepper`
    pub screen_height_stepper: NsStepper,
    /// `IBOutlet NSButton *screenFollowMouseCheckbox`
    pub screen_follow_mouse_checkbox: NsButton,
    /// `IBOutlet NSPopUpButton *screenqtkAudioPopup`
    pub screen_qtk_audio_popup: NsPopUpButton,
    /// `IBOutlet NSButton *screenqtkAudioCheckbox`
    pub screen_qtk_audio_checkbox: NsButton,

    /* QTK support */
    /// `IBOutlet NSPopUpButton *qtkVideoDevicePopup`
    pub qtk_video_device_popup: NsPopUpButton,
    /// `IBOutlet NSButton *qtkVideoCheckbox`
    pub qtk_video_checkbox: NsButton,
    /// `IBOutlet NSPopUpButton *qtkAudioDevicePopup`
    pub qtk_audio_device_popup: NsPopUpButton,
    /// `IBOutlet NSButton *qtkAudioCheckbox`
    pub qtk_audio_checkbox: NsButton,

    /* text field / stepper binding values - subs panel */
    /// `@property (nonatomic) float fileSubDelay;`
    pub file_sub_delay: f32,
    /// `@property (nonatomic) float fileSubFps;`
    pub file_sub_fps: f32,

    /* controller runtime state */
    pub window_visible: bool,
    pub output_settings_sheet_visible: bool,
    pub active_tab: OpenTab,
    pub disc_media_kind: DiscMediaKind,
    pub net_mode: NetworkOpenMode,
    pub udp_transport_mode: UdpTransportMode,
    pub capture_mode: CaptureMode,
    pub file_path: Option<String>,
    pub file_slave_path: Option<String>,
    pub sub_path: Option<String>,
    pub special_media_folder: Option<String>,
    pending_open_action: Option<OpenFileActionCallback>,
}

/// Objective-C name alias matching `VLCOpenWindowController`.
pub type VLCOpenWindowController = VlcOpenWindowController;

impl fmt::Debug for VlcOpenWindowController {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VlcOpenWindowController")
            .field("window_visible", &self.window_visible)
            .field("active_tab", &self.active_tab)
            .field("mrl", &self.mrl_text_field.string_value)
            .field("disc_media_kind", &self.disc_media_kind)
            .field("net_mode", &self.net_mode)
            .field("capture_mode", &self.capture_mode)
            .field("has_pending_open_action", &self.pending_open_action.is_some())
            .finish()
    }
}

impl Default for VlcOpenWindowController {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcOpenWindowController {
    /// Creates a new `VlcOpenWindowController` with default outlet and binding values.
    pub fn new() -> Self {
        let mut controller = Self {
            mrl_text_field: NsTextField::default(),
            mrl_box: NsBox {
                title: "Media Resource Locator (MRL)".to_string(),
                hidden: true,
            },
            mrl_button: NsButton::new("Customize"),
            mrl_button_label: NsButton::new("MRL"),
            tab_view: NsTabView {
                items: vec![
                    NsTabViewItem::new(VLC_OPEN_FILE_TAB_VIEW_ID, "File"),
                    NsTabViewItem::new(VLC_OPEN_DISC_TAB_VIEW_ID, "Disc"),
                    NsTabViewItem::new(VLC_OPEN_NETWORK_TAB_VIEW_ID, "Network"),
                    NsTabViewItem::new(VLC_OPEN_CAPTURE_TAB_VIEW_ID, "Capture"),
                ],
                selected_index: 0,
            },
            mrl_view_height_constraint: NsLayoutConstraint { constant: 0.0 },
            ok_button: NsButton::new("Open"),
            cancel_button: NsButton::new("Cancel"),

            output_checkbox: NsButton::new("Stream output"),
            output_settings_button: NsButton {
                title: "Settings...".to_string(),
                enabled: false,
                selected: false,
                hidden: false,
            },

            file_name_label: NsTextField::default(),
            file_name_stub_label: NsTextField::new("Choose a file..."),
            file_icon_well: NsImageView::default(),
            file_browse_button: NsButton::new("Browse..."),
            file_treat_as_pipe_button: NsButton::new("Treat as pipe rather than file"),
            file_slave_checkbox: NsButton::new("Play another media synchronously"),
            file_select_slave_button: NsButton {
                title: "Choose...".to_string(),
                enabled: false,
                selected: false,
                hidden: false,
            },
            file_slave_filename_label: NsTextField::default(),
            file_slave_icon_well: NsImageView::default(),
            file_subtitles_filename_label: NsTextField::default(),
            file_subtitles_icon_well: NsImageView::default(),
            file_custom_timing_checkbox: NsButton::new("Custom playback"),
            file_start_time_text_field: NsTextField::default(),
            file_start_time_label: NsTextField::new("Start time"),
            file_stop_time_text_field: NsTextField::default(),
            file_stop_time_label: NsTextField::new("Stop time"),

            disc_selector_popup: NsPopUpButton::new(vec![
                "No Disc".to_string(),
                "Audio CD".to_string(),
                "DVD".to_string(),
                "DVD (without menus)".to_string(),
                "VCD".to_string(),
                "Blu-ray".to_string(),
            ]),
            disc_no_disc_view: NsView { hidden: false },
            disc_no_disc_label: NsTextField::new("No disc inserted"),
            disc_no_disc_video_ts_button: NsButton::new("Open VIDEO_TS / BDMV folder..."),
            disc_audio_cd_view: NsView { hidden: true },
            disc_audio_cd_label: NsTextField::new("Audio CD"),
            disc_audio_cd_track_count_label: NsTextField::new("0 tracks"),
            disc_audio_cd_video_ts_button: NsButton::new("Open VIDEO_TS / BDMV folder..."),
            disc_dvd_view: NsView { hidden: true },
            disc_dvd_label: NsTextField::new("DVD"),
            disc_dvd_disable_menus_button: NsButton::new("Disable DVD menus"),
            disc_dvd_video_ts_button: NsButton::new("Open VIDEO_TS / BDMV folder..."),
            disc_dvd_womenus_view: NsView { hidden: true },
            disc_dvd_womenus_label: NsTextField::new("DVD (no menus)"),
            disc_dvd_womenus_enable_menus_button: NsButton::new("Enable DVD menus"),
            disc_dvd_womenus_video_ts_button: NsButton::new("Open VIDEO_TS / BDMV folder..."),
            disc_dvd_womenus_title_text_field: NsTextField::new("1"),
            disc_dvd_womenus_title_label: NsTextField::new("Title"),
            disc_dvd_womenus_title_stepper: NsStepper::new(1.0, 1.0, 99.0, 1.0),
            disc_dvd_womenus_chapter_text_field: NsTextField::new("1"),
            disc_dvd_womenus_chapter_label: NsTextField::new("Chapter"),
            disc_dvd_womenus_chapter_stepper: NsStepper::new(1.0, 1.0, 99.0, 1.0),
            disc_vcd_view: NsView { hidden: true },
            disc_vcd_label: NsTextField::new("VCD"),
            disc_vcd_video_ts_button: NsButton::new("Open VIDEO_TS / BDMV folder..."),
            disc_vcd_title_text_field: NsTextField::new("1"),
            disc_vcd_title_label: NsTextField::new("Title"),
            disc_vcd_title_stepper: NsStepper::new(1.0, 1.0, 99.0, 1.0),
            disc_vcd_chapter_text_field: NsTextField::new("1"),
            disc_vcd_chapter_label: NsTextField::new("Chapter"),
            disc_vcd_chapter_stepper: NsStepper::new(1.0, 1.0, 99.0, 1.0),
            disc_bd_view: NsView { hidden: true },
            disc_bd_label: NsTextField::new("Blu-ray"),
            disc_bd_video_ts_button: NsButton::new("Open VIDEO_TS / BDMV folder..."),

            net_http_url_label: NsTextField::new("URL"),
            net_http_url_text_field: NsTextField::default(),
            net_help_label: NsTextField::default(),

            net_help_udp_label: NsTextField::default(),
            net_udp_protocol_matrix: NsMatrix::new(vec!["UDP".to_string(), "RTP".to_string()]),
            net_udp_protocol_label: NsTextField::new("Protocol"),
            net_udp_address_label: NsTextField::new("Address"),
            net_udp_mode_label: NsTextField::new("Mode"),
            net_mode_matrix: NsMatrix::new(vec!["Unicast".to_string(), "Multicast".to_string()]),
            net_open_udp_button: NsButton::new("Open RTP/UDP Stream"),
            net_udp_cancel_button: NsButton::new("Cancel"),
            net_udp_ok_button: NsButton::new("OK"),
            net_udp_panel: NsWindow {
                title: "Open RTP/UDP Stream".to_string(),
                visible: false,
            },
            net_udp_port_text_field: NsTextField::new(DEFAULT_UDP_PORT.to_string()),
            net_udp_port_label: NsTextField::new("Port"),
            net_udp_port_stepper: NsStepper::new(f64::from(DEFAULT_UDP_PORT), 1.0, 65535.0, 1.0),
            net_udp_maddress_text_field: NsTextField::default(),
            net_udp_maddress_label: NsTextField::new("Multicast Address"),
            net_udp_mport_text_field: NsTextField::new(DEFAULT_UDP_PORT.to_string()),
            net_udp_mport_label: NsTextField::new("Multicast Port"),
            net_udp_mport_stepper: NsStepper::new(f64::from(DEFAULT_UDP_PORT), 1.0, 65535.0, 1.0),

            file_sub_checkbox: NsButton::new("Add Subtitle File"),
            file_sub_settings_button: NsButton {
                title: "Choose...".to_string(),
                enabled: false,
                selected: false,
                hidden: false,
            },
            file_sub_sheet: NsPanel {
                title: "Subtitle Settings".to_string(),
                visible: false,
            },
            file_sub_path_label: NsTextField::new("Path"),
            file_sub_path_text_field: NsTextField::default(),
            file_sub_icon_view: NsImageView::default(),
            file_sub_browse_button: NsButton::new("Browse..."),
            file_sub_override_checkbox: NsButton::new("Override defaults"),
            file_sub_delay_text_field: NsTextField::new("0.0"),
            file_sub_delay_label: NsTextField::new("Delay (s)"),
            file_sub_delay_stepper: NsStepper::new(0.0, -600.0, 600.0, 0.5),
            file_sub_fps_text_field: NsTextField::new(format!("{DEFAULT_SUBTITLE_FPS:.2}")),
            file_sub_fps_label: NsTextField::new("FPS"),
            file_sub_fps_stepper: NsStepper::new(f64::from(DEFAULT_SUBTITLE_FPS), 1.0, 240.0, 0.5),
            file_sub_encoding_popup: NsPopUpButton::new(vec![
                "Default (Windows-1252)".to_string(),
                "UTF-8".to_string(),
                "UTF-16".to_string(),
            ]),
            file_sub_encoding_label: NsTextField::new("Encoding"),
            file_sub_align_popup: NsPopUpButton::new(vec![
                "Center".to_string(),
                "Left".to_string(),
                "Right".to_string(),
            ]),
            file_sub_align_label: NsTextField::new("Align"),
            file_sub_ok_button: NsButton::new("OK"),
            file_sub_font_box: NsBox {
                title: "Font".to_string(),
                hidden: false,
            },
            file_sub_file_box: NsBox {
                title: "File".to_string(),
                hidden: false,
            },

            capture_mode_popup: NsPopUpButton::new(vec![
                "Input Devices".to_string(),
                "Screen".to_string(),
            ]),
            capture_tab_view: NsTabView {
                items: vec![
                    NsTabViewItem::new("qtk", "Input Devices"),
                    NsTabViewItem::new("screen", "Screen"),
                ],
                selected_index: 0,
            },

            screen_fps_text_field: NsTextField::new(format!("{DEFAULT_SCREEN_FPS:.0}")),
            screen_fps_label: NsTextField::new("Frame rate"),
            screen_fps_stepper: NsStepper::new(DEFAULT_SCREEN_FPS, 1.0, 120.0, 1.0),
            screen_label: NsTextField::new("Screen"),
            screen_popup: NsPopUpButton::new(vec!["Screen 1".to_string()]),
            screen_left_text_field: NsTextField::new("0"),
            screen_left_label: NsTextField::new("Left"),
            screen_left_stepper: NsStepper::new(0.0, 0.0, 16384.0, 1.0),
            screen_top_text_field: NsTextField::new("0"),
            screen_top_label: NsTextField::new("Top"),
            screen_top_stepper: NsStepper::new(0.0, 0.0, 16384.0, 1.0),
            screen_width_text_field: NsTextField::new("1920"),
            screen_width_label: NsTextField::new("Width"),
            screen_width_stepper: NsStepper::new(1920.0, 0.0, 16384.0, 1.0),
            screen_height_text_field: NsTextField::new("1080"),
            screen_height_label: NsTextField::new("Height"),
            screen_height_stepper: NsStepper::new(1080.0, 0.0, 16384.0, 1.0),
            screen_follow_mouse_checkbox: NsButton::new("Follow the mouse"),
            screen_qtk_audio_popup: NsPopUpButton::new(vec!["Built-in Microphone".to_string()]),
            screen_qtk_audio_checkbox: NsButton::new("Capture Audio"),

            qtk_video_device_popup: NsPopUpButton::new(vec!["FaceTime HD Camera".to_string()]),
            qtk_video_checkbox: NsButton {
                title: "Video".to_string(),
                enabled: true,
                selected: true,
                hidden: false,
            },
            qtk_audio_device_popup: NsPopUpButton::new(vec!["Built-in Microphone".to_string()]),
            qtk_audio_checkbox: NsButton::new("Audio"),

            file_sub_delay: 0.0,
            file_sub_fps: DEFAULT_SUBTITLE_FPS,

            window_visible: false,
            output_settings_sheet_visible: false,
            active_tab: OpenTab::File,
            disc_media_kind: DiscMediaKind::NoDisc,
            net_mode: NetworkOpenMode::HttpOrMrl,
            udp_transport_mode: UdpTransportMode::Unicast,
            capture_mode: CaptureMode::InputDevice,
            file_path: None,
            file_slave_path: None,
            sub_path: None,
            special_media_folder: None,
            pending_open_action: None,
        };
        controller.sync_file_timing_fields();
        controller.sync_subtitle_override_fields();
        controller.sync_udp_mode_fields();
        controller.sync_disc_views();
        controller.sync_qtk_ui_elements();
        controller
    }

    /// Port of `- (IBAction)outputSettings:(id)sender;`.
    pub fn output_settings(&mut self, sender: Option<&NsButton>) {
        if let Some(btn) = sender {
            if !btn.enabled {
                return;
            }
            if btn.title == self.output_checkbox.title {
                self.output_checkbox.selected = btn.selected;
            }
        }
        self.output_settings_button.enabled = self.output_checkbox.selected;
        if sender.is_some_and(|btn| btn.title == self.output_settings_button.title)
            && self.output_checkbox.selected
        {
            self.output_settings_sheet_visible = true;
        } else if !self.output_checkbox.selected {
            self.output_settings_sheet_visible = false;
        }
    }

    /// Port of `- (void)textFieldWasClicked:(NSNotification *)o_notification;`.
    pub fn text_field_was_clicked(&mut self, notification: &NsNotification) {
        if notification.name != VLC_OPEN_TEXT_FIELD_WAS_CLICKED {
            return;
        }
        if let Some(tag) = notification.object_tag.as_deref() {
            match tag {
                "fileStartTimeTextField" | "fileStopTimeTextField" => {
                    self.file_custom_timing_checkbox.selected = true;
                    self.sync_file_timing_fields();
                }
                "netHTTPURLTextField" => {
                    self.net_mode = NetworkOpenMode::HttpOrMrl;
                    self.refresh_mrl();
                }
                _ => {}
            }
        }
    }

    /// Port of `- (IBAction)expandMRLfieldAction:(id)sender;`.
    pub fn expand_mrl_field_action(&mut self, sender: Option<&NsButton>) {
        let should_expand = if let Some(btn) = sender {
            self.mrl_button.selected = btn.selected;
            btn.selected
        } else {
            self.mrl_button.selected = !self.mrl_button.selected;
            self.mrl_button.selected
        };
        self.mrl_box.hidden = !should_expand;
        self.mrl_view_height_constraint.constant = if should_expand {
            MRL_BOX_EXPANDED_HEIGHT
        } else {
            0.0
        };
    }

    /// Port of `- (IBAction)inputSlaveAction:(id)sender;`.
    pub fn input_slave_action(&mut self, sender: Option<&NsButton>) {
        if let Some(btn) = sender {
            self.file_slave_checkbox.selected = btn.selected;
        }
        let enabled = self.file_slave_checkbox.selected;
        self.file_select_slave_button.enabled = enabled;
        self.file_slave_filename_label.hidden = !enabled;
        self.file_slave_icon_well.hidden = !enabled;
        if !enabled {
            self.file_slave_path = None;
            self.file_slave_filename_label.string_value.clear();
        }
    }

    /// Sets the synchronous slave media path for the currently opened file.
    pub fn set_file_slave_path(&mut self, path: impl Into<String>) {
        let path_str = path.into();
        self.file_slave_checkbox.selected = true;
        self.file_select_slave_button.enabled = true;
        self.file_slave_filename_label.hidden = false;
        self.file_slave_icon_well.hidden = false;
        self.file_slave_filename_label.string_value = file_basename(&path_str);
        self.file_slave_path = Some(path_str);
    }

    /// Port of `- (IBAction)fileTimeCustomization:(id)sender;`.
    pub fn file_time_customization(&mut self, sender: Option<&NsButton>) {
        if let Some(btn) = sender {
            self.file_custom_timing_checkbox.selected = btn.selected;
        }
        self.sync_file_timing_fields();
    }

    /// Port of `- (void)openFileGeneric;`.
    pub fn open_file_generic(&mut self) {
        self.select_open_tab(OpenTab::File);
        self.window_visible = true;
        self.refresh_mrl();
    }

    /// Port of `- (IBAction)openFileBrowse:(id)sender;`.
    pub fn open_file_browse(&mut self, selected_path: Option<&str>) {
        if let Some(path) = selected_path {
            let trimmed = path.trim();
            if !trimmed.is_empty() {
                self.file_path = Some(trimmed.to_string());
                self.file_name_label.string_value = file_basename(trimmed);
                self.file_name_stub_label.hidden = true;
                self.refresh_mrl();
            }
        }
    }

    /// Port of `- (IBAction)openFileStreamChanged:(id)sender;`.
    pub fn open_file_stream_changed(&mut self, sender: Option<&NsButton>) {
        if let Some(btn) = sender {
            self.file_treat_as_pipe_button.selected = btn.selected;
        }
        self.refresh_mrl();
    }

    /// Port of `- (void)openDisc;`.
    pub fn open_disc(&mut self) {
        self.select_open_tab(OpenTab::Disc);
        self.window_visible = true;
        self.sync_disc_views();
        self.refresh_mrl();
    }

    /// Port of `- (IBAction)discSelectorChanged:(id)sender;`.
    pub fn disc_selector_changed(&mut self, sender: Option<&NsPopUpButton>) {
        if let Some(popup) = sender {
            self.disc_selector_popup.selected_index = popup.selected_index;
        }
        self.disc_media_kind = match self.disc_selector_popup.selected_index {
            1 => DiscMediaKind::AudioCd,
            2 => DiscMediaKind::Dvd,
            3 => DiscMediaKind::DvdWithoutMenus,
            4 => DiscMediaKind::Vcd,
            5 => DiscMediaKind::BluRay,
            _ => DiscMediaKind::NoDisc,
        };
        self.sync_disc_views();
        self.refresh_mrl();
    }

    /// Port of `- (IBAction)openSpecialMediaFolder:(id)sender;`.
    pub fn open_special_media_folder(&mut self, folder_path: Option<&str>) {
        if let Some(path) = folder_path {
            let trimmed = path.trim();
            if !trimmed.is_empty() {
                self.special_media_folder = Some(trimmed.to_string());
                self.select_open_tab(OpenTab::Disc);
                self.refresh_mrl();
            }
        }
    }

    /// Port of `- (IBAction)dvdreadOptionChanged:(id)sender;`.
    pub fn dvdread_option_changed(&mut self, sender_tag: Option<&str>) {
        match sender_tag {
            Some("disableMenus") => {
                self.disc_dvd_disable_menus_button.selected = true;
                self.disc_media_kind = DiscMediaKind::DvdWithoutMenus;
                self.disc_selector_popup.select_index(3);
                self.sync_disc_views();
            }
            Some("enableMenus") => {
                self.disc_dvd_womenus_enable_menus_button.selected = true;
                self.disc_media_kind = DiscMediaKind::Dvd;
                self.disc_selector_popup.select_index(2);
                self.sync_disc_views();
            }
            Some("title") => {
                let title = self.disc_dvd_womenus_title_stepper.double_value.round() as u32;
                self.disc_dvd_womenus_title_text_field.string_value = title.to_string();
            }
            Some("chapter") => {
                let chapter = self.disc_dvd_womenus_chapter_stepper.double_value.round() as u32;
                self.disc_dvd_womenus_chapter_text_field.string_value = chapter.to_string();
            }
            _ => {}
        }
        self.refresh_mrl();
    }

    /// Port of `- (IBAction)vcdOptionChanged:(id)sender;`.
    pub fn vcd_option_changed(&mut self, sender_tag: Option<&str>) {
        match sender_tag {
            Some("title") => {
                let title = self.disc_vcd_title_stepper.double_value.round() as u32;
                self.disc_vcd_title_text_field.string_value = title.to_string();
            }
            Some("chapter") => {
                let chapter = self.disc_vcd_chapter_stepper.double_value.round() as u32;
                self.disc_vcd_chapter_text_field.string_value = chapter.to_string();
            }
            _ => {}
        }
        self.refresh_mrl();
    }

    /// Port of `- (void)openNet;`.
    pub fn open_net(&mut self) {
        self.select_open_tab(OpenTab::Network);
        self.window_visible = true;
        self.refresh_mrl();
    }

    /// Port of `- (IBAction)openNetModeChanged:(id)sender;`.
    pub fn open_net_mode_changed(&mut self, sender: Option<&NsMatrix>) {
        if let Some(matrix) = sender {
            self.net_mode_matrix.selected_row = matrix.selected_row;
        }
        self.udp_transport_mode = if self.net_mode_matrix.selected_row == 1 {
            UdpTransportMode::Multicast
        } else {
            UdpTransportMode::Unicast
        };
        self.sync_udp_mode_fields();
        self.refresh_mrl();
    }

    /// Port of `- (IBAction)openNetStepperChanged:(id)sender;`.
    pub fn open_net_stepper_changed(&mut self, is_multicast_port: bool) {
        if is_multicast_port {
            let port = self.net_udp_mport_stepper.double_value.round() as u16;
            self.net_udp_mport_text_field.string_value = port.to_string();
        } else {
            let port = self.net_udp_port_stepper.double_value.round() as u16;
            self.net_udp_port_text_field.string_value = port.to_string();
        }
        self.refresh_mrl();
    }

    /// Port of `- (void)openNetInfoChanged:(NSNotification *)o_notification;`.
    pub fn open_net_info_changed(&mut self, _notification: &NsNotification) {
        self.net_mode = NetworkOpenMode::HttpOrMrl;
        self.refresh_mrl();
    }

    /// Port of `- (IBAction)openNetUDPButtonAction:(id)sender;`.
    pub fn open_net_udp_button_action(&mut self, sender: Option<&NsButton>) {
        let tag = sender.map(|btn| btn.title.as_str());
        match tag {
            Some("OK") => {
                self.net_mode = NetworkOpenMode::UdpOrRtp;
                self.net_udp_panel.visible = false;
                self.refresh_mrl();
            }
            Some("Cancel") => {
                self.net_udp_panel.visible = false;
            }
            _ => {
                self.net_udp_panel.visible = true;
            }
        }
    }

    /// Port of `- (void)openCapture;`.
    pub fn open_capture(&mut self) {
        self.select_open_tab(OpenTab::Capture);
        self.window_visible = true;
        self.refresh_mrl();
    }

    /// Port of `- (IBAction)openCaptureModeChanged:(id)sender;`.
    pub fn open_capture_mode_changed(&mut self, sender: Option<&NsPopUpButton>) {
        if let Some(popup) = sender {
            self.capture_mode_popup.selected_index = popup.selected_index;
        }
        self.capture_mode = if self.capture_mode_popup.selected_index == 1 {
            self.capture_tab_view.select_by_identifier("screen");
            CaptureMode::Screen
        } else {
            self.capture_tab_view.select_by_identifier("qtk");
            CaptureMode::InputDevice
        };
        self.refresh_mrl();
    }

    /// Port of `- (IBAction)screenChanged:(id)sender;`.
    pub fn screen_changed(&mut self, sender_tag: Option<&str>) {
        match sender_tag {
            Some("fps") => {
                let fps = self.screen_fps_stepper.double_value.round();
                self.screen_fps_text_field.string_value = format!("{fps:.0}");
            }
            Some("left") => {
                let left = self.screen_left_stepper.double_value.round() as i64;
                self.screen_left_text_field.string_value = left.to_string();
            }
            Some("top") => {
                let top = self.screen_top_stepper.double_value.round() as i64;
                self.screen_top_text_field.string_value = top.to_string();
            }
            Some("width") => {
                let width = self.screen_width_stepper.double_value.round() as i64;
                self.screen_width_text_field.string_value = width.to_string();
            }
            Some("height") => {
                let height = self.screen_height_stepper.double_value.round() as i64;
                self.screen_height_text_field.string_value = height.to_string();
            }
            _ => {}
        }
        self.capture_mode = CaptureMode::Screen;
        self.refresh_mrl();
    }

    /// Port of `- (IBAction)screenAudioChanged:(id)sender;`.
    pub fn screen_audio_changed(&mut self, sender: Option<&NsButton>) {
        if let Some(btn) = sender {
            self.screen_qtk_audio_checkbox.selected = btn.selected;
        }
        self.screen_qtk_audio_popup.enabled = self.screen_qtk_audio_checkbox.selected;
        self.refresh_mrl();
    }

    /// Port of `- (IBAction)qtkChanged:(id)sender;`.
    pub fn qtk_changed(&mut self, sender: Option<&NsPopUpButton>) {
        if let Some(popup) = sender {
            self.qtk_video_device_popup.selected_index = popup.selected_index;
        }
        self.capture_mode = CaptureMode::InputDevice;
        self.refresh_mrl();
    }

    /// Port of `- (IBAction)qtkAudioChanged:(id)sender;`.
    pub fn qtk_audio_changed(&mut self, sender: Option<&NsPopUpButton>) {
        if let Some(popup) = sender {
            self.qtk_audio_device_popup.selected_index = popup.selected_index;
        }
        self.capture_mode = CaptureMode::InputDevice;
        self.refresh_mrl();
    }

    /// Port of `- (IBAction)qtkToggleUIElements:(id)sender;`.
    pub fn qtk_toggle_ui_elements(&mut self, sender: Option<&NsButton>) {
        if let Some(btn) = sender {
            if btn.title == self.qtk_video_checkbox.title {
                self.qtk_video_checkbox.selected = btn.selected;
            } else if btn.title == self.qtk_audio_checkbox.title {
                self.qtk_audio_checkbox.selected = btn.selected;
            }
        }
        self.sync_qtk_ui_elements();
        self.refresh_mrl();
    }

    /// Port of `- (IBAction)subsChanged:(id)sender;`.
    pub fn subs_changed(&mut self, sender: Option<&NsButton>) {
        if let Some(btn) = sender {
            self.file_sub_checkbox.selected = btn.selected;
        }
        let enabled = self.file_sub_checkbox.selected;
        self.file_sub_settings_button.enabled = enabled;
        self.file_subtitles_filename_label.hidden = !enabled;
        self.file_subtitles_icon_well.hidden = !enabled;
        if !enabled {
            self.sub_path = None;
            self.file_subtitles_filename_label.string_value.clear();
            self.file_sub_path_text_field.string_value.clear();
        }
    }

    /// Port of `- (IBAction)subSettings:(id)sender;`.
    pub fn sub_settings(&mut self, _sender: Option<&NsButton>) {
        if self.file_sub_checkbox.selected {
            self.file_sub_sheet.visible = true;
        }
    }

    /// Port of `- (IBAction)subFileBrowse:(id)sender;`.
    pub fn sub_file_browse(&mut self, selected_path: Option<&str>) {
        if let Some(path) = selected_path {
            let trimmed = path.trim();
            if !trimmed.is_empty() {
                self.sub_path = Some(trimmed.to_string());
                self.file_sub_checkbox.selected = true;
                self.file_sub_settings_button.enabled = true;
                self.file_sub_path_text_field.string_value = trimmed.to_string();
                self.file_subtitles_filename_label.hidden = false;
                self.file_subtitles_icon_well.hidden = false;
                self.file_subtitles_filename_label.string_value = file_basename(trimmed);
            }
        }
    }

    /// Port of `- (IBAction)subOverride:(id)sender;`.
    pub fn sub_override(&mut self, sender: Option<&NsButton>) {
        if let Some(btn) = sender {
            self.file_sub_override_checkbox.selected = btn.selected;
        }
        self.sync_subtitle_override_fields();
    }

    /// Port of `- (IBAction)subCloseSheet:(id)sender;`.
    pub fn sub_close_sheet(&mut self, _sender: Option<&NsButton>) {
        self.file_sub_sheet.visible = false;
        let path = self.file_sub_path_text_field.string_value.trim();
        if path.is_empty() {
            self.sub_path = None;
            self.file_subtitles_filename_label.string_value.clear();
        } else {
            self.sub_path = Some(path.to_string());
            self.file_subtitles_filename_label.string_value = file_basename(path);
        }
    }

    /// Port of `- (IBAction)panelCancel:(id)sender;`.
    pub fn panel_cancel(&mut self, _sender: Option<&NsButton>) {
        self.window_visible = false;
        self.net_udp_panel.visible = false;
        self.file_sub_sheet.visible = false;
        self.output_settings_sheet_visible = false;
        self.pending_open_action = None;
    }

    /// Port of `- (IBAction)panelOk:(id)sender;`.
    ///
    /// Validates the active MRL, builds the resulting [`VlcOpenInputMetadata`] list
    /// including any configured playback options (slave, subtitles, custom timing),
    /// closes the dialog, and invokes any pending [`Self::open_file_with_action`] handler.
    pub fn panel_ok(&mut self, _sender: Option<&NsButton>) -> VlcResult<Vec<VlcOpenInputMetadata>> {
        self.refresh_mrl();
        let mrl = self.mrl_text_field.string_value.trim().to_string();
        if mrl.is_empty() {
            return Err(VlcError::InvalidArg(
                "cannot open media without a valid MRL".to_string(),
            ));
        }

        let mut meta = VlcOpenInputMetadata::new(mrl);
        if let Some(name) = self.preferred_item_name() {
            meta.item_name = Some(name);
        }
        meta.playback_options = self.collect_playback_options();

        let result = vec![meta];
        self.window_visible = false;
        if let Some(action) = self.pending_open_action.take() {
            action(result.clone());
        }
        Ok(result)
    }

    /// Port of `- (void)openFileWithAction:(void (^)(NSArray<VLCOpenInputMetadata *> *files))action;`.
    pub fn open_file_with_action<F>(&mut self, action: F)
    where
        F: FnOnce(Vec<VlcOpenInputMetadata>) + 'static,
    {
        self.pending_open_action = Some(Box::new(action));
        self.open_file_generic();
    }

    /// Selects a top-level tab and synchronizes `tab_view`.
    pub fn select_open_tab(&mut self, tab: OpenTab) {
        self.active_tab = tab;
        self.tab_view.select_by_identifier(tab.identifier());
    }

    /// Recomputes `mrl_text_field.string_value` from the currently active tab's controls.
    pub fn refresh_mrl(&mut self) {
        let mrl = match self.active_tab {
            OpenTab::File => self.build_file_mrl(),
            OpenTab::Disc => self.build_disc_mrl(),
            OpenTab::Network => self.build_network_mrl(),
            OpenTab::Capture => self.build_capture_mrl(),
        };
        self.mrl_text_field.string_value = mrl;
    }

    fn build_file_mrl(&self) -> String {
        let Some(path) = self.file_path.as_deref() else {
            return String::new();
        };
        if self.file_treat_as_pipe_button.selected {
            format!("stream://{path}")
        } else if path.contains("://") {
            path.to_string()
        } else {
            format!("file://{path}")
        }
    }

    fn build_disc_mrl(&self) -> String {
        if let Some(folder) = self.special_media_folder.as_deref() {
            return format!("dvdnav://{folder}");
        }
        match self.disc_media_kind {
            DiscMediaKind::NoDisc => String::new(),
            DiscMediaKind::AudioCd => "cdda:///dev/disk1".to_string(),
            DiscMediaKind::Dvd => "dvdnav:///dev/rdisk1".to_string(),
            DiscMediaKind::DvdWithoutMenus => {
                let title = self.disc_dvd_womenus_title_stepper.double_value.round() as u32;
                let chapter = self.disc_dvd_womenus_chapter_stepper.double_value.round() as u32;
                format!("dvdsimple:///dev/rdisk1#{title}:{chapter}")
            }
            DiscMediaKind::Vcd => {
                let title = self.disc_vcd_title_stepper.double_value.round() as u32;
                format!("vcd:///dev/rdisk1@{title}")
            }
            DiscMediaKind::BluRay => "bluray:///dev/rdisk1".to_string(),
        }
    }

    fn build_network_mrl(&self) -> String {
        match self.net_mode {
            NetworkOpenMode::HttpOrMrl => self.net_http_url_text_field.string_value.trim().to_string(),
            NetworkOpenMode::UdpOrRtp => {
                let proto = if self.net_udp_protocol_matrix.selected_row == 1 {
                    "rtp"
                } else {
                    "udp"
                };
                match self.udp_transport_mode {
                    UdpTransportMode::Unicast => {
                        let port = self.net_udp_port_stepper.double_value.round() as u16;
                        format!("{proto}://@:{port}")
                    }
                    UdpTransportMode::Multicast => {
                        let addr = self.net_udp_maddress_text_field.string_value.trim();
                        let port = self.net_udp_mport_stepper.double_value.round() as u16;
                        if addr.is_empty() {
                            format!("{proto}://@:{port}")
                        } else {
                            format!("{proto}://@{addr}:{port}")
                        }
                    }
                }
            }
        }
    }

    fn build_capture_mrl(&self) -> String {
        match self.capture_mode {
            CaptureMode::InputDevice => {
                if self.qtk_video_checkbox.selected {
                    format!("avcapture://{}", self.qtk_video_device_popup.selected_index)
                } else if self.qtk_audio_checkbox.selected {
                    format!("qtsound://{}", self.qtk_audio_device_popup.selected_index)
                } else {
                    String::new()
                }
            }
            CaptureMode::Screen => {
                format!("screen://{}", self.screen_popup.selected_index)
            }
        }
    }

    fn preferred_item_name(&self) -> Option<String> {
        match self.active_tab {
            OpenTab::File => self.file_path.as_deref().map(file_basename),
            OpenTab::Disc => self
                .special_media_folder
                .as_deref()
                .map(file_basename)
                .or_else(|| self.disc_selector_popup.selected_title().map(str::to_string)),
            OpenTab::Network => None,
            OpenTab::Capture => self.capture_mode_popup.selected_title().map(str::to_string),
        }
    }

    fn collect_playback_options(&self) -> Vec<String> {
        let mut options = Vec::new();
        if self.active_tab == OpenTab::File {
            if self.file_slave_checkbox.selected {
                if let Some(slave) = self.file_slave_path.as_deref() {
                    options.push(format!("input-slave={slave}"));
                }
            }
            if self.file_sub_checkbox.selected {
                if let Some(sub) = self.sub_path.as_deref() {
                    options.push(format!("sub-file={sub}"));
                    if self.file_sub_override_checkbox.selected {
                        options.push(format!("sub-delay={}", (self.file_sub_delay * 10.0).round() as i32));
                        options.push(format!("sub-fps={:.2}", self.file_sub_fps));
                    }
                }
            }
            if self.file_custom_timing_checkbox.selected {
                let start = self.file_start_time_text_field.string_value.trim();
                if !start.is_empty() {
                    options.push(format!("start-time={start}"));
                }
                let stop = self.file_stop_time_text_field.string_value.trim();
                if !stop.is_empty() {
                    options.push(format!("stop-time={stop}"));
                }
            }
        } else if self.active_tab == OpenTab::Capture && self.capture_mode == CaptureMode::Screen {
            let fps = self.screen_fps_stepper.double_value.round() as u32;
            options.push(format!("screen-fps={fps}"));
            options.push(format!(
                "screen-left={}",
                self.screen_left_stepper.double_value.round() as i64
            ));
            options.push(format!(
                "screen-top={}",
                self.screen_top_stepper.double_value.round() as i64
            ));
            options.push(format!(
                "screen-width={}",
                self.screen_width_stepper.double_value.round() as i64
            ));
            options.push(format!(
                "screen-height={}",
                self.screen_height_stepper.double_value.round() as i64
            ));
            if self.screen_follow_mouse_checkbox.selected {
                options.push("screen-follow-mouse".to_string());
            }
        }
        options
    }

    fn sync_file_timing_fields(&mut self) {
        let enabled = self.file_custom_timing_checkbox.selected;
        self.file_start_time_text_field.enabled = enabled;
        self.file_stop_time_text_field.enabled = enabled;
    }

    fn sync_subtitle_override_fields(&mut self) {
        let enabled = self.file_sub_override_checkbox.selected;
        self.file_sub_delay_text_field.enabled = enabled;
        self.file_sub_delay_stepper.enabled = enabled;
        self.file_sub_fps_text_field.enabled = enabled;
        self.file_sub_fps_stepper.enabled = enabled;
    }

    fn sync_udp_mode_fields(&mut self) {
        let multicast = self.udp_transport_mode == UdpTransportMode::Multicast;
        self.net_udp_port_text_field.enabled = !multicast;
        self.net_udp_port_stepper.enabled = !multicast;
        self.net_udp_maddress_text_field.enabled = multicast;
        self.net_udp_mport_text_field.enabled = multicast;
        self.net_udp_mport_stepper.enabled = multicast;
    }

    fn sync_disc_views(&mut self) {
        self.disc_no_disc_view.hidden = self.disc_media_kind != DiscMediaKind::NoDisc;
        self.disc_audio_cd_view.hidden = self.disc_media_kind != DiscMediaKind::AudioCd;
        self.disc_dvd_view.hidden = self.disc_media_kind != DiscMediaKind::Dvd;
        self.disc_dvd_womenus_view.hidden = self.disc_media_kind != DiscMediaKind::DvdWithoutMenus;
        self.disc_vcd_view.hidden = self.disc_media_kind != DiscMediaKind::Vcd;
        self.disc_bd_view.hidden = self.disc_media_kind != DiscMediaKind::BluRay;
    }

    fn sync_qtk_ui_elements(&mut self) {
        self.qtk_video_device_popup.enabled = self.qtk_video_checkbox.selected;
        self.qtk_audio_device_popup.enabled = self.qtk_audio_checkbox.selected;
    }
}

impl NsTabViewDelegate for VlcOpenWindowController {
    fn tab_view_did_select_tab_view_item(&mut self, _tab_view_id: &str, item_id: &str) {
        if let Some(tab) = OpenTab::from_identifier(item_id) {
            self.select_open_tab(tab);
            self.refresh_mrl();
        }
    }
}

fn file_basename(path: &str) -> String {
    path.rsplit(['/', '\\'])
        .find(|segment| !segment.is_empty())
        .unwrap_or(path)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn default_controller_initializes_collapsed_mrl_and_tabs() {
        let mut ctrl = VlcOpenWindowController::new();
        assert!(!ctrl.window_visible);
        assert!(ctrl.mrl_box.hidden);
        assert_eq!(ctrl.mrl_view_height_constraint.constant, 0.0);
        assert_eq!(ctrl.active_tab, OpenTab::File);
        assert_eq!(ctrl.tab_view.selected_identifier(), Some(VLC_OPEN_FILE_TAB_VIEW_ID));
        assert!((ctrl.file_sub_fps - 25.0).abs() < f32::EPSILON);

        ctrl.expand_mrl_field_action(None);
        assert!(!ctrl.mrl_box.hidden);
        assert!(ctrl.mrl_view_height_constraint.constant > 0.0);
    }

    #[test]
    fn file_browse_with_subtitles_and_action_callback() {
        let mut ctrl = VlcOpenWindowController::new();
        let captured = Rc::new(RefCell::new(Vec::new()));
        let captured_clone = Rc::clone(&captured);

        ctrl.open_file_with_action(move |items| {
            *captured_clone.borrow_mut() = items;
        });
        assert!(ctrl.window_visible);

        ctrl.open_file_browse(Some("/tmp/movie.mkv"));
        ctrl.sub_file_browse(Some("/tmp/movie.srt"));
        ctrl.sub_override(Some(&NsButton {
            selected: true,
            ..NsButton::default()
        }));
        ctrl.file_sub_delay = 1.5;

        let res = ctrl.panel_ok(None).expect("valid file MRL should succeed");
        assert!(!ctrl.window_visible);
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].mrl_string, "file:///tmp/movie.mkv");
        assert_eq!(res[0].item_name.as_deref(), Some("movie.mkv"));
        assert!(res[0].playback_options.contains(&"sub-file=/tmp/movie.srt".to_string()));
        assert!(res[0].playback_options.contains(&"sub-delay=15".to_string()));
        assert_eq!(*captured.borrow(), res);
    }

    #[test]
    fn tab_switching_network_udp_and_disc_views() {
        let mut ctrl = VlcOpenWindowController::new();
        ctrl.tab_view_did_select_tab_view_item("tabView", VLC_OPEN_NETWORK_TAB_VIEW_ID);
        assert_eq!(ctrl.active_tab, OpenTab::Network);

        ctrl.open_net_udp_button_action(None);
        assert!(ctrl.net_udp_panel.visible);
        ctrl.net_mode_matrix.selected_row = 1;
        ctrl.open_net_mode_changed(None);
        ctrl.net_udp_maddress_text_field.string_value = "239.255.1.1".to_string();
        ctrl.net_udp_mport_stepper.set_clamped(5004.0);
        ctrl.open_net_stepper_changed(true);
        ctrl.open_net_udp_button_action(Some(&NsButton::new("OK")));

        assert!(!ctrl.net_udp_panel.visible);
        assert_eq!(ctrl.mrl_text_field.string_value, "udp://@239.255.1.1:5004");

        ctrl.open_disc();
        ctrl.disc_selector_popup.select_index(3);
        ctrl.disc_selector_changed(None);
        assert_eq!(ctrl.disc_media_kind, DiscMediaKind::DvdWithoutMenus);
        assert!(!ctrl.disc_dvd_womenus_view.hidden);
        assert!(ctrl.disc_no_disc_view.hidden);
        assert_eq!(ctrl.mrl_text_field.string_value, "dvdsimple:///dev/rdisk1#1:1");
    }

    #[test]
    fn panel_ok_rejects_empty_mrl_and_cancel_closes_sheets() {
        let mut ctrl = VlcOpenWindowController::new();
        assert!(ctrl.panel_ok(None).is_err());

        ctrl.open_file_generic();
        ctrl.sub_file_browse(Some("/tmp/test.srt"));
        ctrl.sub_settings(None);
        assert!(ctrl.file_sub_sheet.visible);

        ctrl.panel_cancel(None);
        assert!(!ctrl.window_visible);
        assert!(!ctrl.file_sub_sheet.visible);
    }
}
