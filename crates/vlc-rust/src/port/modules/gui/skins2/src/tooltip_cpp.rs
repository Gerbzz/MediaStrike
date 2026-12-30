//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/tooltip.cpp`
//! (and its interface contract from `modules/gui/skins2/src/tooltip.hpp`).
//!
//! Original copyright (C) 2003 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! Upstream provenance: GPL-2.0-or-later (compatible with MediaStrike's
//! LGPL-2.1-or-later / GPL-2.0-or-later VLC port).

#[allow(unused_imports)]
use crate::prelude::*;
use std::cell::RefCell;
use std::rc::{Rc, Weak};

/// Default tooltip background fill color (`#FFFFD0`, light yellow).
pub const TOOLTIP_BG_COLOR: u32 = 0x00ff_ffd0;
/// Default tooltip border and text color (`#000000`, black).
pub const TOOLTIP_BORDER_COLOR: u32 = 0x0000_0000;
/// Default text color passed to `GenericFont::draw_string`.
pub const TOOLTIP_TEXT_COLOR: u32 = 0x0000_0000;
/// Horizontal padding added around the rendered text bitmap width (`5px` left + `5px` right).
pub const TOOLTIP_PADDING_X: i32 = 10;
/// Vertical padding added to the font size for the tooltip box height.
pub const TOOLTIP_PADDING_Y: i32 = 8;
/// Horizontal destination offset when blitting the text bitmap onto the tooltip graphic.
pub const TOOLTIP_TEXT_OFFSET_X: i32 = 5;
/// Vertical destination offset when blitting the text bitmap onto the tooltip graphic.
pub const TOOLTIP_TEXT_OFFSET_Y: i32 = 5;
/// Sentinel coordinate value indicating the tooltip is not currently positioned/visible.
pub const TOOLTIP_UNSET_POS: i32 = -1;

/// Generic bitmap interface mirroring skins2 `GenericBitmap`.
///
/// Each pixel in `data()` is stored as 4 bytes in `B, G, R, A` order.
pub trait GenericBitmap {
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    fn data(&self) -> &[u8];
}

/// Generic font interface mirroring skins2 `GenericFont`.
pub trait GenericFont {
    fn init(&mut self) -> bool;

    /// Render `text` onto a newly allocated bitmap.
    /// If `max_width != -1`, the text is truncated with `...`.
    fn draw_string(
        &self,
        text: &str,
        color: u32,
        max_width: i32,
    ) -> Option<Box<dyn GenericBitmap>>;

    /// Font height / size in pixels.
    fn size(&self) -> i32;
}

/// OS-specific graphics surface mirroring skins2 `OSGraphics`.
pub trait OSGraphics {
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);
    fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32);
    #[allow(clippy::too_many_arguments)]
    fn draw_bitmap(
        &mut self,
        bitmap: &dyn GenericBitmap,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
        blend: bool,
    );
}

/// OS-specific tooltip window mirroring skins2 `OSTooltip`.
pub trait OSTooltip {
    fn show(&mut self, left: i32, top: i32, graphics: &dyn OSGraphics);
    fn hide(&mut self);
}

/// OS-specific timer mirroring skins2 `OSTimer`.
pub trait OSTimer {
    /// (Re)start the timer with `delay_ms` milliseconds.
    /// If `one_shot` is `true`, stop after the first execution.
    fn start(&mut self, delay_ms: i32, one_shot: bool);

    /// Stop the timer.
    fn stop(&mut self);
}

/// Callback invoked when a timer fires (mirrors `CmdGeneric::execute()`).
pub type TimerCallback = Box<dyn FnMut()>;

/// Abstract factory for OS-specific skins2 objects mirroring `OSFactory`.
pub trait OSFactory {
    fn create_os_graphics(&mut self, width: i32, height: i32) -> Box<dyn OSGraphics>;
    fn create_os_timer(&mut self, callback: TimerCallback) -> Box<dyn OSTimer>;
    fn create_os_tooltip(&mut self) -> Box<dyn OSTooltip>;
    fn mouse_pos(&self) -> (i32, i32);
    fn screen_width(&self) -> i32;
    fn screen_height(&self) -> i32;
}

/// Observer interface for `VarText` updates (mirrors `Observer<VarText>`).
pub trait VarTextObserver {
    fn on_var_text_update(&mut self, text: &str);
}

struct VarTextInner {
    text: String,
    next_id: u64,
    observers: Vec<(u64, Weak<RefCell<dyn VarTextObserver>>)>,
}

/// Observable text variable mirroring skins2 `VarText` / `Subject<VarText>`.
#[derive(Clone)]
pub struct VarText {
    inner: Rc<RefCell<VarTextInner>>,
}

impl Default for VarText {
    fn default() -> Self {
        Self::new("")
    }
}

impl VarText {
    /// Create a new `VarText` with an initial string value.
    pub fn new(initial: impl Into<String>) -> Self {
        Self {
            inner: Rc::new(RefCell::new(VarTextInner {
                text: initial.into(),
                next_id: 1,
                observers: Vec::new(),
            })),
        }
    }

    /// Return the current text value.
    pub fn get(&self) -> String {
        self.inner.borrow().text.clone()
    }

    /// Update the text value and notify all live observers.
    pub fn set(&self, new_text: impl Into<String>) {
        let text = new_text.into();
        let snapshot: Vec<Rc<RefCell<dyn VarTextObserver>>> = {
            let mut state = self.inner.borrow_mut();
            state.text = text.clone();
            state.observers.retain(|(_, weak)| weak.strong_count() > 0);
            state
                .observers
                .iter()
                .filter_map(|(_, weak)| weak.upgrade())
                .collect()
        };
        for observer in snapshot {
            observer.borrow_mut().on_var_text_update(&text);
        }
    }

    /// Register an observer and return its subscription ID.
    pub fn add_observer(&self, observer: Weak<RefCell<dyn VarTextObserver>>) -> u64 {
        let mut state = self.inner.borrow_mut();
        let id = state.next_id;
        state.next_id = state.next_id.saturating_add(1);
        state.observers.push((id, observer));
        id
    }

    /// Unregister an observer by subscription ID.
    pub fn del_observer(&self, observer_id: u64) {
        if let Ok(mut state) = self.inner.try_borrow_mut() {
            state.observers.retain(|(id, _)| *id != observer_id);
        }
    }

    /// Return the count of currently registered live observers.
    pub fn observer_count(&self) -> usize {
        let mut state = self.inner.borrow_mut();
        state.observers.retain(|(_, weak)| weak.strong_count() > 0);
        state.observers.len()
    }
}

/// Compute screen coordinates `(x, y)` for a tooltip of size `(width, height)`
/// given mouse position `(mouse_x, mouse_y)` and screen dimensions `(screen_width, screen_height)`.
///
/// Faithfully reproduces the geometry and edge-clamping logic from
/// `Tooltip::CmdShow::execute()` in `modules/gui/skins2/src/tooltip.cpp`.
pub fn compute_tooltip_position(
    mouse_x: i32,
    mouse_y: i32,
    width: i32,
    height: i32,
    screen_width: i32,
    screen_height: i32,
) -> (i32, i32) {
    let mut x = mouse_x - (width / 2 + 4);
    let mut y = mouse_y + (height + 5);

    if x + width > screen_width {
        x -= x + width - screen_width;
    } else if x < 0 {
        x = 0;
    }

    if y + height > screen_height {
        y -= 2 * height + 20;
    }

    (x, y)
}

/// Skins2 tooltip controller (`Tooltip` in `modules/gui/skins2/src/tooltip.cpp`).
pub struct Tooltip {
    factory: Rc<RefCell<dyn OSFactory>>,
    font: Box<dyn GenericFont>,
    delay_ms: i32,
    timer: Box<dyn OSTimer>,
    os_tooltip: Box<dyn OSTooltip>,
    image: Option<Box<dyn OSGraphics>>,
    x_pos: i32,
    y_pos: i32,
    observed_var: Option<(Weak<RefCell<VarTextInner>>, u64)>,
}

impl Tooltip {
    /// Create a standalone `Tooltip` with the given OS factory, font, and delay (in ms).
    ///
    /// Note: For automatic `OSTimer` callback dispatch and `VarText` observation,
    /// use [`Tooltip::new_observed`].
    pub fn new(
        factory: Rc<RefCell<dyn OSFactory>>,
        font: Box<dyn GenericFont>,
        delay_ms: i32,
    ) -> Self {
        Self::try_new(factory, font, delay_ms).expect("tooltip delay must be non-negative")
    }

    /// Fallible constructor validating `delay_ms >= 0` against `VlcError::InvalidArg`.
    pub fn try_new(
        factory: Rc<RefCell<dyn OSFactory>>,
        font: Box<dyn GenericFont>,
        delay_ms: i32,
    ) -> VlcResult<Self> {
        if delay_ms < 0 {
            return Err(VlcError::InvalidArg(format!(
                "tooltip delay cannot be negative: {delay_ms} ms"
            )));
        }
        let (timer, os_tooltip) = {
            let mut fac = factory.borrow_mut();
            let timer = fac.create_os_timer(Box::new(|| {}));
            let os_tooltip = fac.create_os_tooltip();
            (timer, os_tooltip)
        };
        Ok(Self {
            factory,
            font,
            delay_ms,
            timer,
            os_tooltip,
            image: None,
            x_pos: TOOLTIP_UNSET_POS,
            y_pos: TOOLTIP_UNSET_POS,
            observed_var: None,
        })
    }

    /// Create a `Tooltip` wired to both its `OSTimer` (`CmdShow`) callback and a
    /// `VarText` observable variable, matching the C++ `Tooltip::Tooltip(...)` constructor.
    pub fn new_observed(
        factory: Rc<RefCell<dyn OSFactory>>,
        font: Box<dyn GenericFont>,
        delay_ms: i32,
        tooltip_text: &VarText,
    ) -> VlcResult<Rc<RefCell<Self>>> {
        if delay_ms < 0 {
            return Err(VlcError::InvalidArg(format!(
                "tooltip delay cannot be negative: {delay_ms} ms"
            )));
        }

        let os_tooltip = factory.borrow_mut().create_os_tooltip();
        let placeholder_timer = factory.borrow_mut().create_os_timer(Box::new(|| {}));

        let tooltip = Rc::new(RefCell::new(Self {
            factory: Rc::clone(&factory),
            font,
            delay_ms,
            timer: placeholder_timer,
            os_tooltip,
            image: None,
            x_pos: TOOLTIP_UNSET_POS,
            y_pos: TOOLTIP_UNSET_POS,
            observed_var: None,
        }));

        // Wire CmdShow callback using Weak so Drop is never blocked by a cycle.
        let weak_for_timer = Rc::downgrade(&tooltip);
        let real_timer = factory.borrow_mut().create_os_timer(Box::new(move || {
            if let Some(rc) = weak_for_timer.upgrade() {
                rc.borrow_mut().execute_show();
            }
        }));
        tooltip.borrow_mut().timer = real_timer;

        // Observe the tooltip text variable (mirrors addObserver(this)).
        let weak_tooltip: Weak<RefCell<Tooltip>> = Rc::downgrade(&tooltip);
        let weak_for_var: Weak<RefCell<dyn VarTextObserver>> = weak_tooltip;
        let observer_id = tooltip_text.add_observer(weak_for_var);
        tooltip.borrow_mut().observed_var =
            Some((Rc::downgrade(&tooltip_text.inner), observer_id));

        Ok(tooltip)
    }

    /// Delay before popping the tooltip, in milliseconds.
    pub fn delay_ms(&self) -> i32 {
        self.delay_ms
    }

    /// Delay before popping the tooltip, converted to `VlcTick`.
    pub fn delay_tick(&self) -> VlcTick {
        vlc_tick_from_ms(self.delay_ms as i64)
    }

    /// Current tooltip screen coordinates if positioned/visible, or `None` when hidden.
    pub fn position(&self) -> Option<(i32, i32)> {
        if self.x_pos == TOOLTIP_UNSET_POS || self.y_pos == TOOLTIP_UNSET_POS {
            None
        } else {
            Some((self.x_pos, self.y_pos))
        }
    }

    /// Whether a rendered tooltip image currently exists.
    pub fn has_image(&self) -> bool {
        self.image.is_some()
    }

    /// Draw the tooltip and show it after the configured delay (`Tooltip::show()`).
    pub fn show(&mut self) {
        // (Re)start the one-shot timer.
        self.timer.start(self.delay_ms, true);
    }

    /// Hide the tooltip and cancel the timer if waiting for display (`Tooltip::hide()`).
    pub fn hide(&mut self) {
        self.timer.stop();
        self.os_tooltip.hide();
        self.x_pos = TOOLTIP_UNSET_POS;
        self.y_pos = TOOLTIP_UNSET_POS;
    }

    /// Method called when the observed `VarText` variable is modified (`Tooltip::onUpdate`).
    pub fn on_update(&mut self, text: &str) {
        // Redisplay the tooltip
        self.display_text(text);
    }

    /// Rebuild the tooltip image and redraw immediately if already visible (`Tooltip::displayText`).
    pub fn display_text(&mut self, text: &str) {
        // Rebuild the image
        self.make_image(text);

        // Redraw the window if it is already visible
        if self.x_pos != TOOLTIP_UNSET_POS {
            if let Some(ref image) = self.image {
                self.os_tooltip
                    .show(self.x_pos, self.y_pos, image.as_ref());
            }
        }
    }

    /// Build `self.image` with the given text (`Tooltip::makeImage`).
    pub fn make_image(&mut self, text: &str) {
        // Render the text on a bitmap
        let Some(bmp_tip) = self.font.draw_string(text, TOOLTIP_TEXT_COLOR, -1) else {
            return;
        };

        let w = bmp_tip.width() + TOOLTIP_PADDING_X;
        let h = self.font.size() + TOOLTIP_PADDING_Y;

        // Create the image of the tooltip
        let mut graphics = self.factory.borrow_mut().create_os_graphics(w, h);
        graphics.fill_rect(0, 0, w, h, TOOLTIP_BG_COLOR);
        graphics.draw_rect(0, 0, w, h, TOOLTIP_BORDER_COLOR);
        graphics.draw_bitmap(
            bmp_tip.as_ref(),
            0,
            0,
            TOOLTIP_TEXT_OFFSET_X,
            TOOLTIP_TEXT_OFFSET_Y,
            -1,
            -1,
            true,
        );
        self.image = Some(graphics);
    }

    /// Callback executed when the display timer fires (`Tooltip::CmdShow::execute()`).
    pub fn execute_show(&mut self) {
        let Some(ref image) = self.image else {
            return;
        };

        if self.x_pos == TOOLTIP_UNSET_POS {
            let (mouse_x, mouse_y, scr_width, scr_height) = {
                let fac = self.factory.borrow();
                let (mx, my) = fac.mouse_pos();
                (mx, my, fac.screen_width(), fac.screen_height())
            };
            let w = image.width();
            let h = image.height();

            let (x, y) = compute_tooltip_position(mouse_x, mouse_y, w, h, scr_width, scr_height);
            self.x_pos = x;
            self.y_pos = y;
        }

        // Show the tooltip window
        self.os_tooltip
            .show(self.x_pos, self.y_pos, image.as_ref());
    }
}

impl VarTextObserver for Tooltip {
    fn on_var_text_update(&mut self, text: &str) {
        self.on_update(text);
    }
}

impl Drop for Tooltip {
    fn drop(&mut self) {
        // Unregister from observed VarText (mirrors delObserver(this) in ~Tooltip()).
        if let Some((weak_var, observer_id)) = self.observed_var.take() {
            if let Some(var_rc) = weak_var.upgrade() {
                if let Ok(mut state) = var_rc.try_borrow_mut() {
                    state.observers.retain(|(id, _)| *id != observer_id);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum DrawOp {
        FillRect(i32, i32, i32, i32, u32),
        DrawRect(i32, i32, i32, i32, u32),
        DrawBitmap {
            bmp_w: i32,
            bmp_h: i32,
            x_src: i32,
            y_src: i32,
            x_dest: i32,
            y_dest: i32,
            width: i32,
            height: i32,
            blend: bool,
        },
    }

    struct MockBitmap {
        w: i32,
        h: i32,
        pixels: Vec<u8>,
    }

    impl GenericBitmap for MockBitmap {
        fn width(&self) -> i32 {
            self.w
        }
        fn height(&self) -> i32 {
            self.h
        }
        fn data(&self) -> &[u8] {
            &self.pixels
        }
    }

    struct MockFont {
        font_size: i32,
        fail_draw: bool,
    }

    impl GenericFont for MockFont {
        fn init(&mut self) -> bool {
            true
        }
        fn draw_string(
            &self,
            text: &str,
            _color: u32,
            _max_width: i32,
        ) -> Option<Box<dyn GenericBitmap>> {
            if self.fail_draw {
                return None;
            }
            let w = (text.len() as i32) * 7;
            let h = self.font_size;
            Some(Box::new(MockBitmap {
                w,
                h,
                pixels: vec![0; (w.max(0) * h.max(0) * 4) as usize],
            }))
        }
        fn size(&self) -> i32 {
            self.font_size
        }
    }

    #[derive(Default)]
    struct MockLog {
        graphics_ops: Vec<(i32, i32, Vec<DrawOp>)>,
        shown_calls: Vec<(i32, i32, i32, i32)>,
        hide_calls: usize,
        timer_starts: Vec<(i32, bool)>,
        timer_stops: usize,
        timer_callback: Option<TimerCallback>,
    }

    struct MockGraphics {
        w: i32,
        h: i32,
        ops: Rc<RefCell<Vec<DrawOp>>>,
        log: Rc<RefCell<MockLog>>,
    }

    impl OSGraphics for MockGraphics {
        fn width(&self) -> i32 {
            self.w
        }
        fn height(&self) -> i32 {
            self.h
        }
        fn fill_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
            let op = DrawOp::FillRect(left, top, width, height, color);
            self.ops.borrow_mut().push(op.clone());
            if let Some(last) = self.log.borrow_mut().graphics_ops.last_mut() {
                last.2.push(op);
            }
        }
        fn draw_rect(&mut self, left: i32, top: i32, width: i32, height: i32, color: u32) {
            let op = DrawOp::DrawRect(left, top, width, height, color);
            self.ops.borrow_mut().push(op.clone());
            if let Some(last) = self.log.borrow_mut().graphics_ops.last_mut() {
                last.2.push(op);
            }
        }
        fn draw_bitmap(
            &mut self,
            bitmap: &dyn GenericBitmap,
            x_src: i32,
            y_src: i32,
            x_dest: i32,
            y_dest: i32,
            width: i32,
            height: i32,
            blend: bool,
        ) {
            let op = DrawOp::DrawBitmap {
                bmp_w: bitmap.width(),
                bmp_h: bitmap.height(),
                x_src,
                y_src,
                x_dest,
                y_dest,
                width,
                height,
                blend,
            };
            self.ops.borrow_mut().push(op.clone());
            if let Some(last) = self.log.borrow_mut().graphics_ops.last_mut() {
                last.2.push(op);
            }
        }
    }

    struct MockTooltip {
        log: Rc<RefCell<MockLog>>,
    }

    impl OSTooltip for MockTooltip {
        fn show(&mut self, left: i32, top: i32, graphics: &dyn OSGraphics) {
            self.log
                .borrow_mut()
                .shown_calls
                .push((left, top, graphics.width(), graphics.height()));
        }
        fn hide(&mut self) {
            self.log.borrow_mut().hide_calls += 1;
        }
    }

    struct MockTimer {
        log: Rc<RefCell<MockLog>>,
    }

    impl OSTimer for MockTimer {
        fn start(&mut self, delay_ms: i32, one_shot: bool) {
            self.log.borrow_mut().timer_starts.push((delay_ms, one_shot));
        }
        fn stop(&mut self) {
            self.log.borrow_mut().timer_stops += 1;
        }
    }

    struct MockFactory {
        mouse: (i32, i32),
        scr_w: i32,
        scr_h: i32,
        log: Rc<RefCell<MockLog>>,
    }

    impl MockFactory {
        fn new(mouse: (i32, i32), scr_w: i32, scr_h: i32) -> (Rc<RefCell<Self>>, Rc<RefCell<MockLog>>) {
            let log = Rc::new(RefCell::new(MockLog::default()));
            let factory = Rc::new(RefCell::new(Self {
                mouse,
                scr_w,
                scr_h,
                log: Rc::clone(&log),
            }));
            (factory, log)
        }
    }

    impl OSFactory for MockFactory {
        fn create_os_graphics(&mut self, width: i32, height: i32) -> Box<dyn OSGraphics> {
            self.log
                .borrow_mut()
                .graphics_ops
                .push((width, height, Vec::new()));
            Box::new(MockGraphics {
                w: width,
                h: height,
                ops: Rc::new(RefCell::new(Vec::new())),
                log: Rc::clone(&self.log),
            })
        }
        fn create_os_timer(&mut self, callback: TimerCallback) -> Box<dyn OSTimer> {
            self.log.borrow_mut().timer_callback = Some(callback);
            Box::new(MockTimer {
                log: Rc::clone(&self.log),
            })
        }
        fn create_os_tooltip(&mut self) -> Box<dyn OSTooltip> {
            Box::new(MockTooltip {
                log: Rc::clone(&self.log),
            })
        }
        fn mouse_pos(&self) -> (i32, i32) {
            self.mouse
        }
        fn screen_width(&self) -> i32 {
            self.scr_w
        }
        fn screen_height(&self) -> i32 {
            self.scr_h
        }
    }

    #[test]
    fn test_make_image_rendering_and_null_bitmap_guard() {
        let (factory, log) = MockFactory::new((100, 100), 800, 600);
        let mut tooltip = Tooltip::new(
            factory,
            Box::new(MockFont {
                font_size: 12,
                fail_draw: false,
            }),
            500,
        );

        assert!(!tooltip.has_image());
        assert_eq!(tooltip.delay_ms(), 500);
        assert_eq!(tooltip.delay_tick(), vlc_tick_from_ms(500));

        tooltip.make_image("Play");
        assert!(tooltip.has_image());

        let guard = log.borrow();
        assert_eq!(guard.graphics_ops.len(), 1);
        let (w, h, ops) = &guard.graphics_ops[0];
        // "Play" -> 4 * 7 = 28; w = 28 + 10 = 38; h = 12 + 8 = 20
        assert_eq!((*w, *h), (38, 20));
        assert_eq!(
            ops,
            &vec![
                DrawOp::FillRect(0, 0, 38, 20, TOOLTIP_BG_COLOR),
                DrawOp::DrawRect(0, 0, 38, 20, TOOLTIP_BORDER_COLOR),
                DrawOp::DrawBitmap {
                    bmp_w: 28,
                    bmp_h: 12,
                    x_src: 0,
                    y_src: 0,
                    x_dest: 5,
                    y_dest: 5,
                    width: -1,
                    height: -1,
                    blend: true,
                },
            ]
        );
        drop(guard);

        // When draw_string returns None, make_image exits early without creating graphics.
        let (factory2, log2) = MockFactory::new((0, 0), 800, 600);
        let mut tooltip2 = Tooltip::new(
            factory2,
            Box::new(MockFont {
                font_size: 12,
                fail_draw: true,
            }),
            100,
        );
        tooltip2.make_image("Ignored");
        assert!(!tooltip2.has_image());
        assert!(log2.borrow().graphics_ops.is_empty());
    }

    #[test]
    fn test_compute_tooltip_position_edges() {
        // Normal centered position: x = 200 - (40/2 + 4) = 176, y = 100 + (20 + 5) = 125
        assert_eq!(compute_tooltip_position(200, 100, 40, 20, 800, 600), (176, 125));

        // Left edge clamp: x = 5 - 24 = -19 -> clamped to 0
        assert_eq!(compute_tooltip_position(5, 100, 40, 20, 800, 600), (0, 125));

        // Right edge clamp: x = 795 - 24 = 771; 771 + 40 = 811 > 800 -> 800 - 40 = 760
        assert_eq!(compute_tooltip_position(795, 100, 40, 20, 800, 600), (760, 125));

        // Bottom edge flip: y = 580 + 25 = 605; 605 + 20 = 625 > 600 -> 605 - (40 + 20) = 545
        assert_eq!(compute_tooltip_position(200, 580, 40, 20, 800, 600), (176, 545));
    }

    #[test]
    fn test_show_hide_and_timer_lifecycle() {
        let (factory, log) = MockFactory::new((300, 200), 1024, 768);
        let mut tooltip = Tooltip::new(
            factory.clone(),
            Box::new(MockFont {
                font_size: 10,
                fail_draw: false,
            }),
            750,
        );

        tooltip.show();
        assert_eq!(log.borrow().timer_starts, vec![(750, true)]);
        assert_eq!(tooltip.position(), None);

        // Executing before an image is built is a safe no-op.
        tooltip.execute_show();
        assert!(log.borrow().shown_calls.is_empty());

        // Build image, then fire CmdShow.
        tooltip.make_image("Pause");
        tooltip.execute_show();
        // "Pause" -> 5 * 7 = 35; w = 45, h = 18
        // x = 300 - (45/2 + 4) = 300 - 26 = 274
        // y = 200 + (18 + 5) = 223
        assert_eq!(tooltip.position(), Some((274, 223)));
        assert_eq!(log.borrow().shown_calls, vec![(274, 223, 45, 18)]);

        // Move mouse; second execute_show reuses existing (x_pos, y_pos) because x_pos != -1.
        factory.borrow_mut().mouse = (50, 50);
        tooltip.execute_show();
        assert_eq!(tooltip.position(), Some((274, 223)));
        assert_eq!(log.borrow().shown_calls.len(), 2);

        tooltip.hide();
        assert_eq!(log.borrow().timer_stops, 1);
        assert_eq!(log.borrow().hide_calls, 1);
        assert_eq!(tooltip.position(), None);
    }

    #[test]
    fn test_var_text_observer_and_live_redraw() {
        let (factory, log) = MockFactory::new((400, 300), 1280, 720);
        let var_text = VarText::new("");
        let tooltip = Tooltip::new_observed(
            factory,
            Box::new(MockFont {
                font_size: 12,
                fail_draw: false,
            }),
            300,
            &var_text,
        )
        .expect("valid delay");

        assert_eq!(var_text.observer_count(), 1);

        // Updating VarText while hidden builds image but does not call OSTooltip::show.
        var_text.set("Volume");
        assert!(tooltip.borrow().has_image());
        assert_eq!(tooltip.borrow().position(), None);
        assert!(log.borrow().shown_calls.is_empty());

        // Trigger timer callback wired by new_observed.
        let mut cb = log.borrow_mut().timer_callback.take().expect("timer cb");
        cb();
        assert_eq!(log.borrow().shown_calls.len(), 1);
        let first_pos = tooltip.borrow().position().expect("visible");

        // Updating VarText while visible rebuilds image and redraws at the same position.
        var_text.set("Volume 80%");
        assert_eq!(log.borrow().shown_calls.len(), 2);
        assert_eq!(
            log.borrow().shown_calls[1],
            (first_pos.0, first_pos.1, 10 * 7 + 10, 20)
        );

        // Dropping callback + tooltip removes the observer cleanly.
        drop(cb);
        drop(tooltip);
        assert_eq!(var_text.observer_count(), 0);
        assert!(Tooltip::try_new(
            MockFactory::new((0, 0), 800, 600).0,
            Box::new(MockFont {
                font_size: 12,
                fail_draw: false,
            }),
            -1
        )
        .is_err());
    }
}
