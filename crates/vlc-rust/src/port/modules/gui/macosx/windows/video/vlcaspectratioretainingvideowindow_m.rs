//! Pure-Rust port of `videolan/vlc`'s
//! `modules/gui/macosx/windows/video/VLCAspectRatioRetainingVideoWindow.m`
//! (and its companion declaration in
//! `modules/gui/macosx/windows/video/VLCAspectRatioRetainingVideoWindow.h`).
//!
//! Upstream copyright & license provenance:
//! Copyright (C) 2023 VLC authors and VideoLAN (Author: Claudio Cambra).
//! Licensed under the GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//! GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use crate::prelude::*;

/// Minimum video window content height (`VLCVideoWindowCommonMinimalHeight` in
/// `VLCVideoWindowCommon.m`).
pub const VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT: f64 = 70.0;

/// VLC boolean config variable controlling automatic window resizing when the
/// native video size changes (`"macosx-video-autoresize"`).
pub const VAR_MACOSX_VIDEO_AUTORESIZE: &str = "macosx-video-autoresize";

/// VLC boolean config variable placing video playback in desktop wallpaper mode
/// (`"video-wallpaper"`).
pub const VAR_VIDEO_WALLPAPER: &str = "video-wallpaper";

/// 2D point in Cocoa window/screen coordinates (`NSPoint`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 2D size (`NSSize`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Size {
    pub width: f64,
    pub height: f64,
}

impl Size {
    pub const fn new(width: f64, height: f64) -> Self {
        Self { width, height }
    }
}

/// Axis-aligned rectangle in Cocoa coordinates (`NSRect`, bottom-left origin).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Rect {
    pub origin: Point,
    pub size: Size,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: Point::new(x, y),
            size: Size::new(width, height),
        }
    }
}

/// Non-client window decoration insets (titlebar / borders) used to convert
/// between Cocoa frame rects and content rects.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct WindowChromeInsets {
    pub top: f64,
    pub bottom: f64,
    pub left: f64,
    pub right: f64,
}

impl WindowChromeInsets {
    pub const fn new(top: f64, bottom: f64, left: f64, right: f64) -> Self {
        Self {
            top,
            bottom,
            left,
            right,
        }
    }

    pub const fn with_titlebar(titlebar_height: f64) -> Self {
        Self {
            top: titlebar_height,
            bottom: 0.0,
            left: 0.0,
            right: 0.0,
        }
    }
}

/// Relevant player state queried from `VLCPlayerController`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct PlayerControllerState {
    pub active_video_playback: bool,
    pub aspect_ratio_is_locked: bool,
}

/// Relevant view controller state queried from `VLCMainVideoViewController`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VideoViewControllerState {
    pub view_hidden: bool,
    /// Equivalent to `[self.videoViewController.view convertRect:[self.videoViewController.view bounds] toView:nil]`.
    pub view_bounds_in_window: Rect,
}

/// Inherited VLC configuration flags (`var_InheritBool`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct WindowVarConfig {
    pub macosx_video_autoresize: bool,
    pub video_wallpaper: bool,
}

impl Default for WindowVarConfig {
    fn default() -> Self {
        Self {
            macosx_video_autoresize: true,
            video_wallpaper: false,
        }
    }
}

impl WindowVarConfig {
    /// Updates a named VLC window variable from a [`VlcValue`].
    pub fn apply_vlc_var(&mut self, name: &str, value: &VlcValue) -> VlcResult<()> {
        let VlcValue::Bool(flag) = *value else {
            return Err(VlcError::BadVar);
        };
        match name {
            VAR_MACOSX_VIDEO_AUTORESIZE => {
                self.macosx_video_autoresize = flag;
                Ok(())
            }
            VAR_VIDEO_WALLPAPER => {
                self.video_wallpaper = flag;
                Ok(())
            }
            _ => Err(VlcError::NoVar),
        }
    }
}

/// Pure-Rust port of `VLCAspectRatioRetainingVideoWindow`.
///
/// Retains the native video aspect ratio during interactive window resizing and
/// keeps the window anchored by its top-left corner while clamped to the
/// visible screen bounds on automatic resize.
#[derive(Debug, Clone, PartialEq)]
pub struct VlcAspectRatioRetainingVideoWindow {
    pub window_id: u64,
    pub native_video_size: Size,
    pub frame: Rect,
    pub min_size: Size,
    pub screen_visible_frame: Rect,
    pub chrome_insets: WindowChromeInsets,
    pub is_in_native_fullscreen: bool,
    pub fullscreen: bool,
    pub in_fullscreen_transition: bool,
    pub player_controller: PlayerControllerState,
    pub video_view_controller: VideoViewControllerState,
    pub config: WindowVarConfig,
    /// Records the most recent animated `setFrame:display:` target `(frame, display)`.
    pub last_animated_frame: Option<(Rect, bool)>,
}

impl Default for VlcAspectRatioRetainingVideoWindow {
    fn default() -> Self {
        Self {
            window_id: 1,
            native_video_size: Size::default(),
            frame: Rect::new(0.0, 0.0, 640.0, 360.0),
            min_size: Size::new(160.0, VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT),
            screen_visible_frame: Rect::new(0.0, 0.0, 1920.0, 1080.0),
            chrome_insets: WindowChromeInsets::default(),
            is_in_native_fullscreen: false,
            fullscreen: false,
            in_fullscreen_transition: false,
            player_controller: PlayerControllerState::default(),
            video_view_controller: VideoViewControllerState::default(),
            config: WindowVarConfig::default(),
            last_animated_frame: None,
        }
    }
}

impl VlcAspectRatioRetainingVideoWindow {
    pub fn new(
        window_id: u64,
        frame: Rect,
        min_size: Size,
        screen_visible_frame: Rect,
        chrome_insets: WindowChromeInsets,
    ) -> Self {
        Self {
            window_id,
            frame,
            min_size,
            screen_visible_frame,
            chrome_insets,
            ..Self::default()
        }
    }

    /// Converts a rectangle in window base coordinates to screen coordinates
    /// (`[NSWindow convertRectToScreen:]`).
    pub fn convert_rect_to_screen(&self, rect: Rect) -> Rect {
        Rect::new(
            self.frame.origin.x + rect.origin.x,
            self.frame.origin.y + rect.origin.y,
            rect.size.width,
            rect.size.height,
        )
    }

    /// Returns the window frame rectangle required for a given content rectangle
    /// (`[NSWindow frameRectForContentRect:]`).
    pub fn frame_rect_for_content_rect(&self, content_rect: Rect) -> Rect {
        Rect::new(
            content_rect.origin.x - self.chrome_insets.left,
            content_rect.origin.y - self.chrome_insets.bottom,
            content_rect.size.width + self.chrome_insets.left + self.chrome_insets.right,
            content_rect.size.height + self.chrome_insets.bottom + self.chrome_insets.top,
        )
    }

    /// Returns the content rectangle inside a given window frame rectangle
    /// (`[NSWindow contentRectForFrameRect:]`).
    pub fn content_rect_for_frame_rect(&self, frame_rect: Rect) -> Rect {
        Rect::new(
            frame_rect.origin.x + self.chrome_insets.left,
            frame_rect.origin.y + self.chrome_insets.bottom,
            (frame_rect.size.width - self.chrome_insets.left - self.chrome_insets.right).max(0.0),
            (frame_rect.size.height - self.chrome_insets.bottom - self.chrome_insets.top).max(0.0),
        )
    }

    /// Computes the clamped window frame rectangle for a proposed video view
    /// content `size`, keeping the window's top-left corner fixed where
    /// possible (`- (NSRect)getWindowRectForProposedVideoViewSize:(NSSize)size`).
    pub fn get_window_rect_for_proposed_video_view_size(&self, size: Size) -> Rect {
        let window_min_size = self.min_size;
        let screen_frame = self.screen_visible_frame;

        let topleft_base = Rect::new(0.0, self.frame.size.height, 0.0, 0.0);
        let topleft_screen = self.convert_rect_to_screen(topleft_base).origin;

        let mut f_width = size.width;
        let mut f_height = size.height;
        if f_width < window_min_size.width {
            f_width = window_min_size.width;
        }
        if f_height < VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT {
            f_height = VLC_VIDEO_WINDOW_COMMON_MINIMAL_HEIGHT;
        }

        // Calculate the window's new size
        let mut new_frame =
            self.frame_rect_for_content_rect(Rect::new(0.0, 0.0, f_width, f_height));
        new_frame.origin.x = topleft_screen.x;
        new_frame.origin.y = topleft_screen.y - new_frame.size.height;

        // Make sure the window doesn't exceed the screen size the window is on
        if new_frame.size.width > screen_frame.size.width {
            new_frame.size.width = screen_frame.size.width;
            new_frame.origin.x = screen_frame.origin.x;
        }
        if new_frame.size.height > screen_frame.size.height {
            new_frame.size.height = screen_frame.size.height;
            new_frame.origin.y = screen_frame.origin.y;
        }
        if new_frame.origin.y < screen_frame.origin.y {
            new_frame.origin.y = screen_frame.origin.y;
        }

        let right_screen_point = screen_frame.origin.x + screen_frame.size.width;
        let right_window_point = new_frame.origin.x + new_frame.size.width;
        if right_window_point > right_screen_point {
            new_frame.origin.x -= right_window_point - right_screen_point;
        }

        new_frame
    }

    /// Resizes the window to fit `native_video_size` unless currently in
    /// fullscreen or a fullscreen transition (`- (void)resizeWindow`).
    pub fn resize_window(&mut self) {
        // VLC_WINDOW_SET_SIZE is triggered when exiting fullscreen. This event is ignored here
        // to avoid interference with the animation.
        if self.is_in_native_fullscreen || self.fullscreen || self.in_fullscreen_transition {
            return;
        }

        let window_rect =
            self.get_window_rect_for_proposed_video_view_size(self.native_video_size);
        self.frame = window_rect;
        self.last_animated_frame = Some((window_rect, true));
    }

    /// Updates `native_video_size` and resizes the window if macOS video
    /// auto-resize is enabled and video wallpaper mode is disabled
    /// (`- (void)setNativeVideoSize:(NSSize)size`).
    pub fn set_native_video_size(&mut self, size: Size) {
        self.native_video_size = size;

        if self.config.macosx_video_autoresize && !self.config.video_wallpaper {
            self.resize_window();
        }
    }

    /// Adjusts `proposed_frame_size` to preserve `native_video_size` aspect
    /// ratio during user resize when playback is active, the video view is
    /// visible, not in fullscreen, and aspect ratio is locked
    /// (`- (NSSize)windowWillResize:(NSWindow *)window toSize:(NSSize)proposedFrameSize`).
    pub fn window_will_resize(&self, window_id: u64, mut proposed_frame_size: Size) -> Size {
        if !self.player_controller.active_video_playback
            || self.native_video_size.width == 0.0
            || self.native_video_size.height == 0.0
            || window_id != self.window_id
        {
            return proposed_frame_size;
        }

        // Needed when entering Lion fullscreen mode
        if self.in_fullscreen_transition || self.fullscreen || self.is_in_native_fullscreen {
            return proposed_frame_size;
        }

        if self.video_view_controller.view_hidden {
            return proposed_frame_size;
        }

        if self.player_controller.aspect_ratio_is_locked {
            let video_window_frame = self.frame;
            let view_rect = self.video_view_controller.view_bounds_in_window;
            let content_rect = self.content_rect_for_frame_rect(video_window_frame);
            let margin_y =
                view_rect.origin.y + video_window_frame.size.height - content_rect.size.height;
            let margin_x = content_rect.size.width - view_rect.size.width;

            proposed_frame_size.height = (proposed_frame_size.width - margin_x)
                * self.native_video_size.height
                / self.native_video_size.width
                + margin_y;
        }

        proposed_frame_size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_window_rect_clamps_minimums_and_screen_bounds() {
        let win = VlcAspectRatioRetainingVideoWindow::new(
            1,
            Rect::new(1700.0, 500.0, 300.0, 200.0),
            Size::new(200.0, 100.0),
            Rect::new(0.0, 25.0, 1920.0, 1055.0),
            WindowChromeInsets::with_titlebar(28.0),
        );

        // Top-left was (1700, 700). Proposed tiny size clamps to min width 200 and height 70.
        // Frame height becomes 70 + 28 = 98, origin.y = 700 - 98 = 602.
        let small = win.get_window_rect_for_proposed_video_view_size(Size::new(50.0, 20.0));
        assert_eq!(small, Rect::new(1700.0, 602.0, 200.0, 98.0));

        // Oversized width pushes right edge past 1920 and clamps width to 1920, origin.x to 0.
        // Oversized height clamps height to 1055, origin.y to 25.
        let huge = win.get_window_rect_for_proposed_video_view_size(Size::new(2500.0, 1500.0));
        assert_eq!(huge, Rect::new(0.0, 25.0, 1920.0, 1055.0));

        // Moderate width at x=1700 overflows right edge (1700 + 400 = 2100 > 1920) -> shifts left by 180.
        let right_shift =
            win.get_window_rect_for_proposed_video_view_size(Size::new(400.0, 200.0));
        assert_eq!(right_shift, Rect::new(1520.0, 472.0, 400.0, 228.0));
    }

    #[test]
    fn resize_window_skips_fullscreen_and_animates_otherwise() {
        let mut win = VlcAspectRatioRetainingVideoWindow::default();
        win.native_video_size = Size::new(1280.0, 720.0);
        let original_frame = win.frame;

        win.is_in_native_fullscreen = true;
        win.resize_window();
        assert_eq!(win.frame, original_frame);
        assert_eq!(win.last_animated_frame, None);

        win.is_in_native_fullscreen = false;
        win.fullscreen = true;
        win.resize_window();
        assert_eq!(win.last_animated_frame, None);

        win.fullscreen = false;
        win.in_fullscreen_transition = true;
        win.resize_window();
        assert_eq!(win.last_animated_frame, None);

        win.in_fullscreen_transition = false;
        win.resize_window();
        assert_eq!(win.frame.size, Size::new(1280.0, 720.0));
        assert_eq!(win.last_animated_frame, Some((win.frame, true)));
    }

    #[test]
    fn set_native_video_size_respects_config_flags() {
        let mut win = VlcAspectRatioRetainingVideoWindow::default();
        win.config
            .apply_vlc_var(VAR_MACOSX_VIDEO_AUTORESIZE, &VlcValue::Bool(false))
            .unwrap();
        win.set_native_video_size(Size::new(800.0, 600.0));
        assert_eq!(win.native_video_size, Size::new(800.0, 600.0));
        assert_eq!(win.last_animated_frame, None);

        win.config
            .apply_vlc_var(VAR_MACOSX_VIDEO_AUTORESIZE, &VlcValue::Bool(true))
            .unwrap();
        win.config
            .apply_vlc_var(VAR_VIDEO_WALLPAPER, &VlcValue::Bool(true))
            .unwrap();
        win.set_native_video_size(Size::new(1024.0, 576.0));
        assert_eq!(win.last_animated_frame, None);

        win.config
            .apply_vlc_var(VAR_VIDEO_WALLPAPER, &VlcValue::Bool(false))
            .unwrap();
        win.set_native_video_size(Size::new(1024.0, 576.0));
        assert_eq!(win.frame.size, Size::new(1024.0, 576.0));
        assert!(win.last_animated_frame.is_some());
    }

    #[test]
    fn window_will_resize_preserves_aspect_ratio_with_margins() {
        let mut win = VlcAspectRatioRetainingVideoWindow::new(
            42,
            Rect::new(100.0, 100.0, 820.0, 500.0),
            Size::new(200.0, 100.0),
            Rect::new(0.0, 0.0, 1920.0, 1080.0),
            WindowChromeInsets::with_titlebar(30.0),
        );
        win.native_video_size = Size::new(1600.0, 900.0);
        win.player_controller = PlayerControllerState {
            active_video_playback: true,
            aspect_ratio_is_locked: true,
        };
        // content_rect = (820, 470). Suppose video view has 20px side margin and 10px bottom inset:
        // margin_x = 820 - 800 = 20, margin_y = 10 + 500 - 470 = 40.
        win.video_view_controller = VideoViewControllerState {
            view_hidden: false,
            view_bounds_in_window: Rect::new(10.0, 10.0, 800.0, 460.0),
        };

        let resized = win.window_will_resize(42, Size::new(1620.0, 700.0));
        // (1620 - 20) * 900 / 1600 + 40 = 900 + 40 = 940
        assert_eq!(resized, Size::new(1620.0, 940.0));
    }

    #[test]
    fn window_will_resize_returns_proposed_when_bypassed() {
        let mut win = VlcAspectRatioRetainingVideoWindow::default();
        win.window_id = 7;
        win.native_video_size = Size::new(1920.0, 1080.0);
        win.player_controller = PlayerControllerState {
            active_video_playback: true,
            aspect_ratio_is_locked: true,
        };
        let proposed = Size::new(1000.0, 800.0);

        // Wrong window id
        assert_eq!(win.window_will_resize(99, proposed), proposed);

        // Inactive playback
        win.player_controller.active_video_playback = false;
        assert_eq!(win.window_will_resize(7, proposed), proposed);
        win.player_controller.active_video_playback = true;

        // Zero video size
        win.native_video_size = Size::new(0.0, 1080.0);
        assert_eq!(win.window_will_resize(7, proposed), proposed);
        win.native_video_size = Size::new(1920.0, 1080.0);

        // Hidden video view
        win.video_view_controller.view_hidden = true;
        assert_eq!(win.window_will_resize(7, proposed), proposed);
        win.video_view_controller.view_hidden = false;

        // Fullscreen transition
        win.in_fullscreen_transition = true;
        assert_eq!(win.window_will_resize(7, proposed), proposed);
        win.in_fullscreen_transition = false;

        // Aspect ratio unlocked
        win.player_controller.aspect_ratio_is_locked = false;
        assert_eq!(win.window_will_resize(7, proposed), proposed);
    }
}
