//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/macosx/windows/video/VLCVideoOutputProvider.h`.
//!
//! Upstream provenance:
//! - Original file: `modules/gui/macosx/windows/video/VLCVideoOutputProvider.h`
//! - Copyright (C) 2012-2014 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne, David Fuhrmann
//! - License: GPL-2.0-or-later (with LGPL-2.1-or-later crate provenance)
//!
//! Declares the macOS video output window provider interface (`VLCVideoOutputProvider`),
//! forward-referenced view/window/controls-bar types (`VLCVoutView`,
//! `VLCVideoWindowCommon`, `VLCControlsBarCommon`), and notification/userInfo
//! string constants for window level and float-on-top state updates.

use std::collections::HashMap;

use crate::prelude::*;

/// Signed integer type mirroring Cocoa `NSInteger`.
pub type NsInteger = isize;

/// Opaque, safe identifier mirroring `NSValue *` keyed from `vlc_window_t *`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct WindowKey(pub u64);

impl WindowKey {
    /// Creates a new `WindowKey` from a numeric handle/pointer key.
    pub const fn new(raw: u64) -> Self {
        Self(raw)
    }

    /// Returns the underlying numeric key.
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Notification posted when helper or video windows should update their window level.
/// Mirrors `extern NSString * const VLCWindowShouldUpdateLevel`.
pub const VLC_WINDOW_SHOULD_UPDATE_LEVEL: &str = "VLCWindowShouldUpdateLevel";

/// `userInfo` dictionary key carrying the target window level (`NSNumber` / `NsInteger`).
/// Mirrors `extern NSString * const VLCWindowLevelKey`.
pub const VLC_WINDOW_LEVEL_KEY: &str = "VLCWindowLevelKey";

/// Notification posted when a video window's float-on-top state changes.
/// Mirrors `extern NSString * const VLCWindowFloatOnTopChangedNotificationName`.
pub const VLC_WINDOW_FLOAT_ON_TOP_CHANGED_NOTIFICATION_NAME: &str = "VLCWindowFloatOnTopChanged";

/// `userInfo` dictionary key carrying the boolean float-on-top enabled flag.
/// Mirrors `extern NSString * const VLCWindowFloatOnTopEnabledNotificationKey`.
pub const VLC_WINDOW_FLOAT_ON_TOP_ENABLED_NOTIFICATION_KEY: &str = "VLCWindowFloatOnTopEnabled";

/// Standard Cocoa normal window level (`NSNormalWindowLevel`).
pub const NS_NORMAL_WINDOW_LEVEL: NsInteger = 0;

/// Standard Cocoa floating window level (`NSFloatingWindowLevel`).
pub const NS_FLOATING_WINDOW_LEVEL: NsInteger = 3;

/// Standard Cocoa status window level (`NSStatusWindowLevel`).
pub const NS_STATUS_WINDOW_LEVEL: NsInteger = 25;

/// 2D size mirroring Cocoa `NSSize` (`CGSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsSize {
    pub width: f64,
    pub height: f64,
}

impl NsSize {
    /// Constructs an `NsSize` from width and height.
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }

    /// Returns `true` if both dimensions are finite and strictly positive.
    pub fn is_valid(self) -> bool {
        self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }
}

/// 2D origin point mirroring Cocoa `NSPoint` (`CGPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsPoint {
    pub x: f64,
    pub y: f64,
}

impl NsPoint {
    /// Constructs an `NsPoint` from coordinates `(x, y)`.
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D rectangle mirroring Cocoa `NSRect` (`CGRect`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct NsRect {
    pub origin: NsPoint,
    pub size: NsSize,
}

impl NsRect {
    /// Constructs an `NsRect` matching `NSMakeRect(x, y, width, height)`.
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: NsPoint::new(x, y),
            size: NsSize::new(width, height),
        }
    }
}

/// Safe descriptor mirroring the `vlc_window_t *` handle passed into
/// `VLCVideoOutputProvider` methods.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcWindowRef {
    pub key: WindowKey,
    pub title: String,
    pub proposed_rect: NsRect,
    pub fullscreen: bool,
    pub level: NsInteger,
}

impl VlcWindowRef {
    /// Creates a new `VlcWindowRef` for a given `WindowKey`.
    pub fn new(key: WindowKey) -> Self {
        Self {
            key,
            title: String::new(),
            proposed_rect: NsRect::default(),
            fullscreen: false,
            level: NS_NORMAL_WINDOW_LEVEL,
        }
    }
}

/// Forward-declared `@class VLCControlsBarCommon` representation.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcControlsBarCommon {
    pub visible: bool,
    pub fullscreen_controls: bool,
}

/// Forward-declared `@class VLCVoutView` representation.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVoutView {
    pub view_id: u64,
    pub window_key: WindowKey,
    pub frame: NsRect,
    pub has_active_video: bool,
}

impl VlcVoutView {
    /// Creates a new `VlcVoutView` bound to `window_key` with an initial `frame`.
    pub const fn new(view_id: u64, window_key: WindowKey, frame: NsRect) -> Self {
        Self {
            view_id,
            window_key,
            frame,
            has_active_video: true,
        }
    }
}

/// Forward-declared `@class VLCVideoWindowCommon` representation.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcVideoWindowCommon {
    pub window_id: u64,
    pub vout_view: Option<VlcVoutView>,
    pub controls_bar: VlcControlsBarCommon,
    pub frame: NsRect,
    pub native_video_size: NsSize,
    pub window_level: NsInteger,
    pub fullscreen: bool,
    pub last_fullscreen_animated: bool,
    pub float_on_top: bool,
}

impl VlcVideoWindowCommon {
    /// Creates a default `VlcVideoWindowCommon` instance.
    pub fn new(window_id: u64) -> Self {
        Self {
            window_id,
            vout_view: None,
            controls_bar: VlcControlsBarCommon::default(),
            frame: NsRect::default(),
            native_video_size: NsSize::default(),
            window_level: NS_NORMAL_WINDOW_LEVEL,
            fullscreen: false,
            last_fullscreen_animated: false,
            float_on_top: false,
        }
    }
}

/// Notification payload emitted by `VLCVideoOutputProvider` for level and
/// float-on-top changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowNotification {
    pub name: &'static str,
    pub window_key: Option<WindowKey>,
    pub level: Option<NsInteger>,
    pub float_on_top_enabled: Option<bool>,
}

/// Interface contract mirroring `@interface VLCVideoOutputProvider : NSObject`.
pub trait VideoOutputProvider {
    /// `@property (readonly, nonatomic) NSInteger currentStatusWindowLevel;`
    fn current_status_window_level(&self) -> NsInteger;

    /// `@property (readonly) NSDictionary<NSValue *, VLCVideoWindowCommon *> *voutWindows;`
    fn vout_windows(&self) -> &HashMap<WindowKey, VlcVideoWindowCommon>;

    /// `- (VLCVoutView *)setupVoutForWindow:(vlc_window_t *)p_wnd withProposedVideoViewPosition:(NSRect)videoViewPosition;`
    fn setup_vout_for_window(
        &mut self,
        wnd: &VlcWindowRef,
        video_view_position: NsRect,
    ) -> VlcResult<VlcVoutView>;

    /// `- (VLCVideoWindowCommon *)setupVideoWindow;`
    fn setup_video_window(&mut self) -> VlcResult<VlcVideoWindowCommon>;

    /// `- (void)removeVoutForDisplay:(NSValue *)o_key;`
    fn remove_vout_for_display(&mut self, key: WindowKey) -> VlcResult<()>;

    /// `- (void)setNativeVideoSize:(NSSize)size forWindow:(vlc_window_t *)p_wnd;`
    fn set_native_video_size(&mut self, size: NsSize, wnd: &VlcWindowRef) -> VlcResult<()>;

    /// `- (void)setWindowLevel:(NSInteger)i_level forWindow:(vlc_window_t *)p_wnd;`
    fn set_window_level(&mut self, level: NsInteger, wnd: &VlcWindowRef) -> VlcResult<()>;

    /// `- (void)setFullscreen:(int)i_full forWindow:(vlc_window_t *)p_wnd withAnimation:(BOOL)b_animation;`
    fn set_fullscreen(
        &mut self,
        full: i32,
        wnd: &VlcWindowRef,
        animation: bool,
    ) -> VlcResult<()>;

    /// `- (void)updateWindowLevelForHelperWindows:(NSInteger)i_level;`
    fn update_window_level_for_helper_windows(&mut self, level: NsInteger);

    /// `- (VLCVideoWindowCommon *)videoWindowForVoutView:(VLCVoutView *)voutView;`
    fn video_window_for_vout_view(&self, vout_view: &VlcVoutView) -> Option<&VlcVideoWindowCommon>;
}

/// Safe pure-Rust implementation of the `VLCVideoOutputProvider` header contract.
#[derive(Debug, Clone)]
pub struct VlcVideoOutputProvider {
    current_status_window_level: NsInteger,
    vout_windows: HashMap<WindowKey, VlcVideoWindowCommon>,
    next_id: u64,
    notifications: Vec<WindowNotification>,
}

impl Default for VlcVideoOutputProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcVideoOutputProvider {
    /// Creates an initialized `VlcVideoOutputProvider` at normal window level.
    pub fn new() -> Self {
        Self {
            current_status_window_level: NS_NORMAL_WINDOW_LEVEL,
            vout_windows: HashMap::new(),
            next_id: 1,
            notifications: Vec::new(),
        }
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    /// Returns recorded window notifications (e.g., `VLC_WINDOW_SHOULD_UPDATE_LEVEL`,
    /// `VLC_WINDOW_FLOAT_ON_TOP_CHANGED_NOTIFICATION_NAME`).
    pub fn notifications(&self) -> &[WindowNotification] {
        &self.notifications
    }

    /// Drains recorded window notifications.
    pub fn take_notifications(&mut self) -> Vec<WindowNotification> {
        std::mem::take(&mut self.notifications)
    }
}

impl VideoOutputProvider for VlcVideoOutputProvider {
    fn current_status_window_level(&self) -> NsInteger {
        self.current_status_window_level
    }

    fn vout_windows(&self) -> &HashMap<WindowKey, VlcVideoWindowCommon> {
        &self.vout_windows
    }

    fn setup_vout_for_window(
        &mut self,
        wnd: &VlcWindowRef,
        video_view_position: NsRect,
    ) -> VlcResult<VlcVoutView> {
        if wnd.key.raw() == 0 {
            return Err(VlcError::InvalidArg("vlc_window_t key must be non-zero".into()));
        }

        let mut window = self.setup_video_window()?;
        let view_id = self.alloc_id();
        let vout_view = VlcVoutView::new(view_id, wnd.key, video_view_position);

        window.frame = video_view_position;
        window.native_video_size = video_view_position.size;
        window.window_level = wnd.level;
        window.fullscreen = wnd.fullscreen;
        window.float_on_top = wnd.level >= NS_STATUS_WINDOW_LEVEL;
        window.vout_view = Some(vout_view.clone());

        self.vout_windows.insert(wnd.key, window);
        Ok(vout_view)
    }

    fn setup_video_window(&mut self) -> VlcResult<VlcVideoWindowCommon> {
        let window_id = self.alloc_id();
        let mut window = VlcVideoWindowCommon::new(window_id);
        window.window_level = self.current_status_window_level;
        Ok(window)
    }

    fn remove_vout_for_display(&mut self, key: WindowKey) -> VlcResult<()> {
        if self.vout_windows.remove(&key).is_none() {
            return Err(VlcError::NotFound(format!(
                "no vout window registered for key {}",
                key.raw()
            )));
        }

        if self.vout_windows.is_empty() {
            self.update_window_level_for_helper_windows(NS_NORMAL_WINDOW_LEVEL);
        }
        Ok(())
    }

    fn set_native_video_size(&mut self, size: NsSize, wnd: &VlcWindowRef) -> VlcResult<()> {
        if !size.is_valid() {
            return Err(VlcError::InvalidArg(
                "native video size must be finite and positive".into(),
            ));
        }

        let window = self.vout_windows.get_mut(&wnd.key).ok_or_else(|| {
            VlcError::NotFound(format!("window key {} not found", wnd.key.raw()))
        })?;
        window.native_video_size = size;
        Ok(())
    }

    fn set_window_level(&mut self, level: NsInteger, wnd: &VlcWindowRef) -> VlcResult<()> {
        let window = self.vout_windows.get_mut(&wnd.key).ok_or_else(|| {
            VlcError::NotFound(format!("window key {} not found", wnd.key.raw()))
        })?;

        let float_on_top = level >= NS_STATUS_WINDOW_LEVEL;
        let float_changed = window.float_on_top != float_on_top;
        window.window_level = level;
        window.float_on_top = float_on_top;

        if float_changed {
            self.notifications.push(WindowNotification {
                name: VLC_WINDOW_FLOAT_ON_TOP_CHANGED_NOTIFICATION_NAME,
                window_key: Some(wnd.key),
                level: Some(level),
                float_on_top_enabled: Some(float_on_top),
            });
        }

        self.update_window_level_for_helper_windows(level);
        Ok(())
    }

    fn set_fullscreen(
        &mut self,
        full: i32,
        wnd: &VlcWindowRef,
        animation: bool,
    ) -> VlcResult<()> {
        let window = self.vout_windows.get_mut(&wnd.key).ok_or_else(|| {
            VlcError::NotFound(format!("window key {} not found", wnd.key.raw()))
        })?;

        window.fullscreen = full != 0;
        window.last_fullscreen_animated = animation;
        window.controls_bar.fullscreen_controls = window.fullscreen;
        Ok(())
    }

    fn update_window_level_for_helper_windows(&mut self, level: NsInteger) {
        self.current_status_window_level = level;
        self.notifications.push(WindowNotification {
            name: VLC_WINDOW_SHOULD_UPDATE_LEVEL,
            window_key: None,
            level: Some(level),
            float_on_top_enabled: None,
        });
    }

    fn video_window_for_vout_view(&self, vout_view: &VlcVoutView) -> Option<&VlcVideoWindowCommon> {
        self.vout_windows
            .get(&vout_view.window_key)
            .filter(|win| {
                win.vout_view
                    .as_ref()
                    .is_some_and(|v| v.view_id == vout_view.view_id)
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notification_constants_match_upstream_names() {
        assert_eq!(VLC_WINDOW_SHOULD_UPDATE_LEVEL, "VLCWindowShouldUpdateLevel");
        assert_eq!(VLC_WINDOW_LEVEL_KEY, "VLCWindowLevelKey");
        assert_eq!(
            VLC_WINDOW_FLOAT_ON_TOP_CHANGED_NOTIFICATION_NAME,
            "VLCWindowFloatOnTopChanged"
        );
        assert_eq!(
            VLC_WINDOW_FLOAT_ON_TOP_ENABLED_NOTIFICATION_KEY,
            "VLCWindowFloatOnTopEnabled"
        );
    }

    #[test]
    fn setup_lookup_and_remove_vout_window_lifecycle() {
        let mut provider = VlcVideoOutputProvider::new();
        assert_eq!(provider.current_status_window_level(), NS_NORMAL_WINDOW_LEVEL);
        assert!(provider.vout_windows().is_empty());

        let wnd = VlcWindowRef::new(WindowKey::new(42));
        let rect = NsRect::new(10.0, 20.0, 1280.0, 720.0);
        let view = provider.setup_vout_for_window(&wnd, rect).expect("setup vout");

        assert_eq!(view.window_key, WindowKey::new(42));
        assert_eq!(view.frame, rect);
        assert_eq!(provider.vout_windows().len(), 1);

        let win = provider
            .video_window_for_vout_view(&view)
            .expect("window lookup by view");
        assert_eq!(win.frame, rect);
        assert_eq!(win.native_video_size, NsSize::new(1280.0, 720.0));

        provider
            .remove_vout_for_display(WindowKey::new(42))
            .expect("remove vout");
        assert!(provider.vout_windows().is_empty());
        assert!(provider.video_window_for_vout_view(&view).is_none());
    }

    #[test]
    fn window_level_fullscreen_and_native_size_updates() {
        let mut provider = VlcVideoOutputProvider::new();
        let wnd = VlcWindowRef::new(WindowKey::new(7));
        provider
            .setup_vout_for_window(&wnd, NsRect::new(0.0, 0.0, 640.0, 480.0))
            .unwrap();

        provider
            .set_native_video_size(NsSize::new(1920.0, 1080.0), &wnd)
            .unwrap();
        provider.set_fullscreen(1, &wnd, true).unwrap();
        provider
            .set_window_level(NS_STATUS_WINDOW_LEVEL, &wnd)
            .unwrap();

        let win = provider.vout_windows().get(&wnd.key).unwrap();
        assert_eq!(win.native_video_size, NsSize::new(1920.0, 1080.0));
        assert!(win.fullscreen);
        assert!(win.last_fullscreen_animated);
        assert!(win.float_on_top);
        assert_eq!(provider.current_status_window_level(), NS_STATUS_WINDOW_LEVEL);

        let notes = provider.take_notifications();
        assert_eq!(notes.len(), 2);
        assert_eq!(notes[0].name, VLC_WINDOW_FLOAT_ON_TOP_CHANGED_NOTIFICATION_NAME);
        assert_eq!(notes[0].float_on_top_enabled, Some(true));
        assert_eq!(notes[1].name, VLC_WINDOW_SHOULD_UPDATE_LEVEL);
        assert_eq!(notes[1].level, Some(NS_STATUS_WINDOW_LEVEL));
    }

    #[test]
    fn invalid_inputs_return_expected_errors() {
        let mut provider = VlcVideoOutputProvider::new();
        let zero_wnd = VlcWindowRef::new(WindowKey::new(0));
        assert!(matches!(
            provider.setup_vout_for_window(&zero_wnd, NsRect::default()),
            Err(VlcError::InvalidArg(_))
        ));

        let missing = VlcWindowRef::new(WindowKey::new(999));
        assert!(matches!(
            provider.set_native_video_size(NsSize::new(0.0, 100.0), &missing),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            provider.remove_vout_for_display(WindowKey::new(999)),
            Err(VlcError::NotFound(_))
        ));
    }
}
