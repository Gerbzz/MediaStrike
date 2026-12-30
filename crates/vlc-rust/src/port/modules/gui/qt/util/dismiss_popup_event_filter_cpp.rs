//! Pure-Rust port of `videolan/vlc` `modules/gui/qt/util/dismiss_popup_event_filter.cpp`.
//!
//! Original upstream provenance:
//! - File: `modules/gui/qt/util/dismiss_popup_event_filter.cpp`
//! - Origin: KDE Plasma (`plasma-workspace/shell/shellcorona.cpp`)
//! - Upstream license: `LGPL-2.0-or-later` (distributed in `videolan/vlc` under
//!   `LGPL-2.1-or-later` / `GPL-2.0-or-later`).
//!
//! Monitors mouse button press and release events to dismiss the active popup
//! widget when the user clicks outside of it (e.g. on a non-widget `QWindow`
//! such as a Qt Quick surface on Wayland), eating subsequent mouse press and
//! release events until all mouse buttons are released.

use crate::prelude::*;

/// Opaque identifier for a `QObject` instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct ObjectId(pub u64);

/// Opaque identifier for a `QWindow` instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct WindowId(pub u64);

/// Opaque identifier for a `QWidget` instance.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct WidgetId(pub u64);

/// Typed representation of the `QObject *watched` passed to `eventFilter`.
///
/// Mirrors the `qobject_cast<QWindow *>(watched)` and
/// `qobject_cast<QWidget *>(watched)` checks in the upstream C++ code.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WatchedObject {
    /// Watched object is a `QWindow` (including `QQuickWindow`).
    Window(WindowId),
    /// Watched object is a `QWidget`.
    Widget(WidgetId),
    /// Watched object is another `QObject` subclass (neither `QWindow` nor `QWidget`).
    Other(ObjectId),
}

impl WatchedObject {
    /// Mirrors `qobject_cast<QWindow *>(watched)`.
    #[inline]
    pub const fn as_window(self) -> Option<WindowId> {
        match self {
            Self::Window(id) => Some(id),
            Self::Widget(_) | Self::Other(_) => None,
        }
    }

    /// Mirrors `qobject_cast<QWidget *>(watched)`.
    #[inline]
    pub const fn as_widget(self) -> Option<WidgetId> {
        match self {
            Self::Widget(id) => Some(id),
            Self::Window(_) | Self::Other(_) => None,
        }
    }
}

/// Bitmask mirroring `Qt::MouseButtons`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MouseButtons(pub u32);

impl MouseButtons {
    /// Mirrors `Qt::NoButton`.
    pub const NO_BUTTON: Self = Self(0);
    /// Mirrors `Qt::LeftButton`.
    pub const LEFT_BUTTON: Self = Self(1 << 0);
    /// Mirrors `Qt::RightButton`.
    pub const RIGHT_BUTTON: Self = Self(1 << 1);
    /// Mirrors `Qt::MiddleButton`.
    pub const MIDDLE_BUTTON: Self = Self(1 << 2);

    /// Returns `true` when no mouse buttons are currently pressed (`Qt::NoButton`).
    #[inline]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Combines two button bitmasks.
    #[inline]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Removes the specified buttons from this bitmask.
    #[inline]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

/// Subset of `QEvent` / `QMouseEvent` inspected by `DismissPopupEventFilter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtEvent {
    /// Mirrors `QEvent::MouseButtonPress`.
    MouseButtonPress { buttons: MouseButtons },
    /// Mirrors `QEvent::MouseButtonRelease` with remaining pressed `buttons()`.
    MouseButtonRelease { buttons: MouseButtons },
    /// Any other `QEvent::Type`.
    Other,
}

/// Minimal interface of an active popup `QWidget` needed by `DismissPopupEventFilter`.
pub trait PopupWidget {
    /// Mirrors `QWidget::windowHandle()`.
    fn window_handle(&self) -> Option<WindowId>;

    /// Mirrors `QWidget::close()`.
    fn close(&mut self);
}

/// Application context providing `QApplication::activePopupWidget()`.
pub trait PopupApplication {
    type Popup: PopupWidget;

    /// Returns the currently active popup widget, or `None` if no popup is open.
    fn active_popup_widget(&mut self) -> Option<&mut Self::Popup>;
}

/// Concrete in-memory `QWidget` popup model implementing [`PopupWidget`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BasicPopup {
    pub widget_id: WidgetId,
    pub window_handle: Option<WindowId>,
    pub closed: bool,
}

impl BasicPopup {
    /// Creates an open popup widget associated with an optional backing `QWindow`.
    pub const fn new(widget_id: WidgetId, window_handle: Option<WindowId>) -> Self {
        Self {
            widget_id,
            window_handle,
            closed: false,
        }
    }
}

impl PopupWidget for BasicPopup {
    fn window_handle(&self) -> Option<WindowId> {
        self.window_handle
    }

    fn close(&mut self) {
        self.closed = true;
    }
}

/// Concrete in-memory `QApplication` popup state implementing [`PopupApplication`].
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct BasicPopupApp {
    pub active_popup: Option<BasicPopup>,
}

impl BasicPopupApp {
    /// Creates an application context with an optional active popup widget.
    pub const fn new(active_popup: Option<BasicPopup>) -> Self {
        Self { active_popup }
    }
}

impl PopupApplication for BasicPopupApp {
    type Popup = BasicPopup;

    fn active_popup_widget(&mut self) -> Option<&mut Self::Popup> {
        self.active_popup.as_mut().filter(|popup| !popup.closed)
    }
}

/// Pure-Rust equivalent of `DismissPopupEventFilter` (`QObject` event filter).
///
/// Dismisses the active popup widget when a `MouseButtonPress` targets an
/// object that is neither the popup's `windowHandle()` nor a `QWidget`, and
/// consumes mouse press/release events until `Qt::NoButton` is observed.
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq)]
pub struct DismissPopupEventFilter {
    parent: Option<ObjectId>,
    filter_mouse_events: bool,
}

impl DismissPopupEventFilter {
    /// Constructs a new filter, mirroring
    /// `DismissPopupEventFilter::DismissPopupEventFilter(QObject *parent)`.
    pub const fn new(parent: Option<ObjectId>) -> Self {
        Self {
            parent,
            filter_mouse_events: false,
        }
    }

    /// Returns the optional parent `QObject` identifier.
    #[inline]
    pub const fn parent(&self) -> Option<ObjectId> {
        self.parent
    }

    /// Returns whether the filter is currently swallowing mouse events until
    /// all mouse buttons are released (`m_filterMouseEvents`).
    #[inline]
    pub const fn is_filtering_mouse_events(&self) -> bool {
        self.filter_mouse_events
    }

    /// Mirrors `bool DismissPopupEventFilter::eventFilter(QObject *watched, QEvent *event)`.
    ///
    /// Returns `true` if the event was consumed (filtered out) and `false` to
    /// allow normal propagation.
    pub fn event_filter<A: PopupApplication>(
        &mut self,
        app: &mut A,
        watched: WatchedObject,
        event: QtEvent,
    ) -> bool {
        match event {
            QtEvent::MouseButtonPress { .. } => {
                if self.filter_mouse_events {
                    // Eat events until all mouse buttons are released.
                    return true;
                }

                let Some(popup) = app.active_popup_widget() else {
                    return false;
                };

                let window = watched.as_window();
                if popup.window_handle() == window {
                    // The popup window handles mouse events before the widget.
                    return false;
                }

                if watched.as_widget().is_some() {
                    // Let the popup widget handle the mouse press event.
                    return false;
                }

                popup.close();
                self.filter_mouse_events = true;
                true
            }
            QtEvent::MouseButtonRelease { buttons } => {
                if self.filter_mouse_events {
                    // Eat events until all mouse buttons are released.
                    if buttons == MouseButtons::NO_BUTTON {
                        self.filter_mouse_events = false;
                    }
                    return true;
                }
                false
            }
            QtEvent::Other => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_false_when_no_active_popup() {
        let mut filter = DismissPopupEventFilter::new(Some(ObjectId(1)));
        let mut app = BasicPopupApp::default();

        assert_eq!(filter.parent(), Some(ObjectId(1)));
        assert!(!filter.event_filter(
            &mut app,
            WatchedObject::Window(WindowId(42)),
            QtEvent::MouseButtonPress {
                buttons: MouseButtons::LEFT_BUTTON,
            },
        ));
        assert!(!filter.is_filtering_mouse_events());
        assert!(!filter.event_filter(
            &mut app,
            WatchedObject::Window(WindowId(42)),
            QtEvent::MouseButtonRelease {
                buttons: MouseButtons::NO_BUTTON,
            },
        ));
        assert!(!filter.event_filter(
            &mut app,
            WatchedObject::Other(ObjectId(7)),
            QtEvent::Other,
        ));
    }

    #[test]
    fn allows_press_on_popup_window_or_widget() {
        let mut filter = DismissPopupEventFilter::default();
        let mut app = BasicPopupApp::new(Some(BasicPopup::new(
            WidgetId(100),
            Some(WindowId(10)),
        )));

        // Press on the popup's own windowHandle() is passed through.
        assert!(!filter.event_filter(
            &mut app,
            WatchedObject::Window(WindowId(10)),
            QtEvent::MouseButtonPress {
                buttons: MouseButtons::LEFT_BUTTON,
            },
        ));
        assert!(!app.active_popup.as_ref().unwrap().closed);
        assert!(!filter.is_filtering_mouse_events());

        // Press on a QWidget is passed through to the widget.
        assert!(!filter.event_filter(
            &mut app,
            WatchedObject::Widget(WidgetId(100)),
            QtEvent::MouseButtonPress {
                buttons: MouseButtons::LEFT_BUTTON,
            },
        ));
        assert!(!app.active_popup.as_ref().unwrap().closed);
        assert!(!filter.is_filtering_mouse_events());
    }

    #[test]
    fn dismisses_popup_on_outside_window_and_eats_until_all_buttons_released() {
        let mut filter = DismissPopupEventFilter::default();
        let mut app = BasicPopupApp::new(Some(BasicPopup::new(
            WidgetId(100),
            Some(WindowId(10)),
        )));

        let both = MouseButtons::LEFT_BUTTON.union(MouseButtons::RIGHT_BUTTON);
        // Click on another QWindow (e.g. Qt Quick main window).
        assert!(filter.event_filter(
            &mut app,
            WatchedObject::Window(WindowId(99)),
            QtEvent::MouseButtonPress { buttons: both },
        ));
        assert!(app.active_popup.as_ref().unwrap().closed);
        assert!(filter.is_filtering_mouse_events());

        // Subsequent press events are eaten regardless of target while filtering.
        assert!(filter.event_filter(
            &mut app,
            WatchedObject::Widget(WidgetId(100)),
            QtEvent::MouseButtonPress { buttons: both },
        ));
        assert!(filter.is_filtering_mouse_events());

        // Releasing only one button keeps filtering active while eating the release.
        let remaining = both.without(MouseButtons::LEFT_BUTTON);
        assert!(filter.event_filter(
            &mut app,
            WatchedObject::Window(WindowId(99)),
            QtEvent::MouseButtonRelease { buttons: remaining },
        ));
        assert!(filter.is_filtering_mouse_events());

        // Releasing the final button stops filtering and still eats this release.
        assert!(filter.event_filter(
            &mut app,
            WatchedObject::Window(WindowId(99)),
            QtEvent::MouseButtonRelease {
                buttons: MouseButtons::NO_BUTTON,
            },
        ));
        assert!(!filter.is_filtering_mouse_events());

        // Subsequent press is no longer eaten.
        assert!(!filter.event_filter(
            &mut app,
            WatchedObject::Window(WindowId(99)),
            QtEvent::MouseButtonPress {
                buttons: MouseButtons::LEFT_BUTTON,
            },
        ));
    }

    #[test]
    fn dismisses_popup_on_other_qobject_and_ignores_unrelated_events() {
        let mut filter = DismissPopupEventFilter::default();
        let mut app = BasicPopupApp::new(Some(BasicPopup::new(
            WidgetId(50),
            Some(WindowId(20)),
        )));

        assert!(filter.event_filter(
            &mut app,
            WatchedObject::Other(ObjectId(555)),
            QtEvent::MouseButtonPress {
                buttons: MouseButtons::MIDDLE_BUTTON,
            },
        ));
        assert!(app.active_popup.as_ref().unwrap().closed);
        assert!(filter.is_filtering_mouse_events());

        // Non-mouse events are never consumed even while filtering mouse events.
        assert!(!filter.event_filter(
            &mut app,
            WatchedObject::Other(ObjectId(555)),
            QtEvent::Other,
        ));
        assert!(filter.is_filtering_mouse_events());
    }
}
