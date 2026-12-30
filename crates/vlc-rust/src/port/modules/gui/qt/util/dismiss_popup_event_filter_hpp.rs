//! Pure-Rust port of `videolan/vlc` header:
//! `modules/gui/qt/util/dismiss_popup_event_filter.hpp`
//!
//! # Provenance & License
//! - Upstream VLC path: `modules/gui/qt/util/dismiss_popup_event_filter.hpp`
//! - Origin: KDE Plasma project (`plasma-workspace/shell/shellcorona.cpp`)
//! - Upstream copyright holders:
//!   - 2008 Aaron Seigo `<aseigo@kde.org>`
//!   - 2013 Sebastian Kügler `<sebas@kde.org>`
//!   - 2013 Ivan Cukic `<ivan.cukic@kde.org>`
//!   - 2013 Marco Martin `<mart@kde.org>`
//! - Upstream license: `LGPL-2.0-or-later` (distributed in `videolan/vlc` under
//!   `LGPL-2.1-or-later` / `GPL-2.0-or-later`).
//!
//! # Overview
//! `DismissPopupEventFilter` monitors mouse button press and release events in
//! mixed QtQuick / QtWidgets applications (such as VLC's Qt interface on Wayland)
//! and dismisses the active popup widget when the user clicks outside of it,
//! eating subsequent mouse events until all mouse buttons are released.

#[allow(unused_imports)]
use crate::prelude::*;

/// Bitmask value representing `Qt::NoButton` (no mouse buttons pressed).
pub const QT_NO_BUTTON: u32 = 0;

/// Bitmask value representing `Qt::LeftButton`.
pub const QT_LEFT_BUTTON: u32 = 1 << 0;

/// Bitmask value representing `Qt::RightButton`.
pub const QT_RIGHT_BUTTON: u32 = 1 << 1;

/// Bitmask value representing `Qt::MiddleButton`.
pub const QT_MIDDLE_BUTTON: u32 = 1 << 2;

/// Subset of `QEvent::Type` relevant to popup dismissal filtering.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtEventType {
    /// `QEvent::MouseButtonPress`
    MouseButtonPress,
    /// `QEvent::MouseButtonRelease`
    MouseButtonRelease,
    /// Any other `QEvent::Type` code ignored by `DismissPopupEventFilter`.
    Other(u32),
}

/// Pure-Rust representation of the `QEvent` / `QMouseEvent` inspected by
/// `DismissPopupEventFilter::eventFilter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct QtEvent {
    /// Event kind (`event->type()`).
    pub event_type: QtEventType,
    /// Currently pressed mouse button bitmask (`mouseEvent->buttons()`).
    pub buttons: u32,
}

impl QtEvent {
    /// Creates a `MouseButtonPress` event with the given button bitmask.
    pub const fn mouse_button_press(buttons: u32) -> Self {
        Self {
            event_type: QtEventType::MouseButtonPress,
            buttons,
        }
    }

    /// Creates a `MouseButtonRelease` event with the given remaining button bitmask.
    pub const fn mouse_button_release(buttons: u32) -> Self {
        Self {
            event_type: QtEventType::MouseButtonRelease,
            buttons,
        }
    }

    /// Creates a non-mouse event that the filter does not intercept.
    pub const fn other(event_code: u32) -> Self {
        Self {
            event_type: QtEventType::Other(event_code),
            buttons: QT_NO_BUTTON,
        }
    }
}

/// Pure-Rust abstraction for the `QObject *watched` parameter passed to
/// `DismissPopupEventFilter::eventFilter`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum QtWatchedObject {
    /// A `QWindow *` (`qobject_cast<QWindow *>(watched)` succeeded) with its handle id.
    Window { window_id: u64 },
    /// A `QWidget *` (`qobject_cast<QWidget *>(watched)` succeeded) with its object id.
    Widget { widget_id: u64 },
    /// Any other `QObject *` (e.g., a QtQuick `QQuickWindow`/`QQuickItem` non-widget surface).
    Other { object_id: u64 },
}

/// Host bridge exposing `QApplication::activePopupWidget()` queries and dismissal
/// without requiring a live Qt runtime.
pub trait PopupWidgetHost {
    /// Returns the window handle id of `QApplication::activePopupWidget()->windowHandle()`
    /// if an active popup widget exists, or `None` if no popup is active.
    fn active_popup_window_id(&self) -> Option<u64>;

    /// Closes the currently active popup widget (`popup->close()`).
    fn close_active_popup(&mut self);
}

/// Monitors mouse button press events and dismisses the active popup widget
/// when the user clicks outside of it.
///
/// Mirrors C++ `class DismissPopupEventFilter : public QObject` declared in
/// `modules/gui/qt/util/dismiss_popup_event_filter.hpp`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct DismissPopupEventFilter {
    /// Optional `QObject *parent` handle passed to `DismissPopupEventFilter(QObject *parent)`.
    parent: Option<u64>,
    /// Tracks whether mouse press/release events are currently being eaten
    /// until all mouse buttons are released (`m_filterMouseEvents`).
    filter_mouse_events: bool,
}

impl DismissPopupEventFilter {
    /// Constructs a new `DismissPopupEventFilter` with an optional parent handle
    /// and `m_filterMouseEvents = false`.
    pub const fn new(parent: Option<u64>) -> Self {
        Self {
            parent,
            filter_mouse_events: false,
        }
    }

    /// Returns the optional `QObject *parent` handle associated with this filter.
    pub const fn parent(&self) -> Option<u64> {
        self.parent
    }

    /// Returns `true` while the filter is eating mouse events waiting for all
    /// mouse buttons to be released (`m_filterMouseEvents`).
    pub const fn is_filtering_mouse_events(&self) -> bool {
        self.filter_mouse_events
    }

    /// Resets `m_filterMouseEvents` back to `false`.
    pub fn reset(&mut self) {
        self.filter_mouse_events = false;
    }

    /// Port of `bool DismissPopupEventFilter::eventFilter(QObject *watched, QEvent *event)`.
    ///
    /// Returns `true` if the event was consumed (eaten) and should not propagate
    /// further, or `false` to allow normal delivery.
    pub fn event_filter<H: PopupWidgetHost>(
        &mut self,
        watched: &QtWatchedObject,
        event: &QtEvent,
        host: &mut H,
    ) -> bool {
        match event.event_type {
            QtEventType::MouseButtonPress => {
                if self.filter_mouse_events {
                    // Eat events until all mouse buttons are released.
                    return true;
                }

                let Some(popup_window_id) = host.active_popup_window_id() else {
                    return false;
                };

                match watched {
                    QtWatchedObject::Window { window_id } if *window_id == popup_window_id => {
                        // The popup window handles mouse events before the widget.
                        false
                    }
                    QtWatchedObject::Widget { .. } => {
                        // Let the popup widget handle the mouse press event.
                        false
                    }
                    _ => {
                        host.close_active_popup();
                        self.filter_mouse_events = true;
                        true
                    }
                }
            }
            QtEventType::MouseButtonRelease => {
                if self.filter_mouse_events {
                    // Eat events until all mouse buttons are released.
                    if event.buttons == QT_NO_BUTTON {
                        self.filter_mouse_events = false;
                    }
                    return true;
                }
                false
            }
            QtEventType::Other(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct TestPopupHost {
        active_popup_window: Option<u64>,
        close_calls: usize,
    }

    impl PopupWidgetHost for TestPopupHost {
        fn active_popup_window_id(&self) -> Option<u64> {
            self.active_popup_window
        }

        fn close_active_popup(&mut self) {
            self.close_calls += 1;
            self.active_popup_window = None;
        }
    }

    #[test]
    fn default_state_and_no_active_popup() {
        let mut filter = DismissPopupEventFilter::new(Some(42));
        assert_eq!(filter.parent(), Some(42));
        assert!(!filter.is_filtering_mouse_events());

        let mut host = TestPopupHost::default();
        let watched = QtWatchedObject::Other { object_id: 99 };
        let press = QtEvent::mouse_button_press(QT_LEFT_BUTTON);

        assert!(!filter.event_filter(&watched, &press, &mut host));
        assert_eq!(host.close_calls, 0);
        assert!(!filter.is_filtering_mouse_events());
    }

    #[test]
    fn popup_window_and_widget_clicks_pass_through() {
        let mut filter = DismissPopupEventFilter::default();
        let mut host = TestPopupHost {
            active_popup_window: Some(700),
            close_calls: 0,
        };
        let press = QtEvent::mouse_button_press(QT_LEFT_BUTTON);

        // Clicking on the popup's own QWindow must not dismiss it.
        assert!(!filter.event_filter(
            &QtWatchedObject::Window { window_id: 700 },
            &press,
            &mut host,
        ));
        // Clicking on a QWidget must let the widget handle the press.
        assert!(!filter.event_filter(
            &QtWatchedObject::Widget { widget_id: 12 },
            &press,
            &mut host,
        ));
        assert_eq!(host.close_calls, 0);
        assert!(!filter.is_filtering_mouse_events());
    }

    #[test]
    fn outside_click_dismisses_popup_and_eats_until_all_buttons_released() {
        let mut filter = DismissPopupEventFilter::new(None);
        let mut host = TestPopupHost {
            active_popup_window: Some(700),
            close_calls: 0,
        };

        // Click on a non-widget / non-popup QWindow (e.g. QtQuick window) closes popup.
        let outside = QtWatchedObject::Window { window_id: 800 };
        let press = QtEvent::mouse_button_press(QT_LEFT_BUTTON);
        assert!(filter.event_filter(&outside, &press, &mut host));
        assert_eq!(host.close_calls, 1);
        assert!(host.active_popup_window.is_none());
        assert!(filter.is_filtering_mouse_events());

        // Subsequent press while filtering is eaten even without an active popup.
        let second_press = QtEvent::mouse_button_press(QT_LEFT_BUTTON | QT_RIGHT_BUTTON);
        assert!(filter.event_filter(&outside, &second_press, &mut host));
        assert!(filter.is_filtering_mouse_events());

        // Partial release (right button still held) eats event and keeps filtering.
        let partial_release = QtEvent::mouse_button_release(QT_RIGHT_BUTTON);
        assert!(filter.event_filter(&outside, &partial_release, &mut host));
        assert!(filter.is_filtering_mouse_events());

        // Final release (QT_NO_BUTTON) eats event and clears filter flag.
        let final_release = QtEvent::mouse_button_release(QT_NO_BUTTON);
        assert!(filter.event_filter(&outside, &final_release, &mut host));
        assert!(!filter.is_filtering_mouse_events());

        // Subsequent unrelated release is passed through.
        assert!(!filter.event_filter(&outside, &final_release, &mut host));
    }

    #[test]
    fn non_mouse_events_are_never_consumed() {
        let mut filter = DismissPopupEventFilter::new(None);
        let mut host = TestPopupHost {
            active_popup_window: Some(10),
            close_calls: 0,
        };
        let other = QtEvent::other(123);
        let watched = QtWatchedObject::Other { object_id: 5 };

        assert!(!filter.event_filter(&watched, &other, &mut host));
        assert_eq!(host.close_calls, 0);
        filter.reset();
        assert!(!filter.is_filtering_mouse_events());
    }
}
