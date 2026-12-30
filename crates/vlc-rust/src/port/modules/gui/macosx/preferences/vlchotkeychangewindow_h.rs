//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/preferences/VLCHotkeyChangeWindow.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/preferences/VLCHotkeyChangeWindow.h`
//! - Copyright (C) 2008-2014 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne at videolan dot org>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   LGPL-2.1-or-later compatible VideoLAN project source.

use std::fmt;
use std::sync::{Arc, Weak};

use crate::prelude::*;

/// Delegate interface mirroring Objective-C `@protocol VLCHotkeyChangeWindowDelegate <NSObject>`.
///
/// Implemented by macOS preferences controllers that receive newly captured
/// hotkey strings from [`VLCHotkeyChangeWindow`].
pub trait VLCHotkeyChangeWindowDelegate {
    /// Mirrors `- (BOOL)changeHotkeyTo:(NSString *)key`.
    ///
    /// Returns `true` if the proposed hotkey descriptor `key` was accepted,
    /// or `false` if it was rejected or could not be applied.
    fn change_hotkey_to(&self, key: &str) -> bool;
}

/// Window state mirroring `@interface VLCHotkeyChangeWindow : NSWindow`.
///
/// Holds a non-owning weak reference to a [`VLCHotkeyChangeWindowDelegate`],
/// matching `@property (nonatomic, weak) id<VLCHotkeyChangeWindowDelegate> hotkeyDelegate;`.
#[derive(Clone, Default)]
pub struct VLCHotkeyChangeWindow {
    hotkey_delegate: Option<Weak<dyn VLCHotkeyChangeWindowDelegate>>,
}

impl VLCHotkeyChangeWindow {
    /// Creates a new `VLCHotkeyChangeWindow` with no `hotkey_delegate` assigned.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns a strong handle to the currently bound delegate if one is set
    /// and still alive, mirroring Objective-C weak property zeroing (`nil` -> `None`).
    pub fn hotkey_delegate(&self) -> Option<Arc<dyn VLCHotkeyChangeWindowDelegate>> {
        self.hotkey_delegate.as_ref().and_then(Weak::upgrade)
    }

    /// Sets or clears the weak `hotkey_delegate` reference directly.
    pub fn set_hotkey_delegate(
        &mut self,
        delegate: Option<Weak<dyn VLCHotkeyChangeWindowDelegate>>,
    ) {
        self.hotkey_delegate = delegate;
    }

    /// Binds a concrete delegate `Arc<D>` weakly as the window's `hotkey_delegate`.
    pub fn bind_hotkey_delegate<D>(&mut self, delegate: &Arc<D>)
    where
        D: VLCHotkeyChangeWindowDelegate + 'static,
    {
        let weak: Weak<D> = Arc::downgrade(delegate);
        self.hotkey_delegate = Some(weak);
    }

    /// Clears the weak `hotkey_delegate` reference (`nil`).
    pub fn clear_hotkey_delegate(&mut self) {
        self.hotkey_delegate = None;
    }

    /// Returns `true` if a `hotkey_delegate` is bound and its backing object is still alive.
    pub fn has_live_delegate(&self) -> bool {
        self.hotkey_delegate
            .as_ref()
            .is_some_and(|weak| weak.strong_count() > 0)
    }

    /// Forwards a hotkey string to the bound delegate (`[self.hotkeyDelegate changeHotkeyTo:key]`).
    ///
    /// Returns `false` when no delegate is bound or the weak reference has been released,
    /// matching Objective-C message dispatch to `nil`.
    pub fn change_hotkey_to(&self, key: &str) -> bool {
        match self.hotkey_delegate() {
            Some(delegate) => delegate.change_hotkey_to(key),
            None => false,
        }
    }

    /// Validates `key` and dispatches it to the bound delegate if alive.
    ///
    /// Returns `Err(VlcError::InvalidArg(_))` if `key` is empty.
    pub fn dispatch_hotkey_change(&self, key: &str) -> VlcResult<bool> {
        if key.is_empty() {
            return Err(VlcError::InvalidArg(
                "hotkey descriptor must not be empty".to_string(),
            ));
        }
        Ok(self.change_hotkey_to(key))
    }
}

impl fmt::Debug for VLCHotkeyChangeWindow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VLCHotkeyChangeWindow")
            .field("has_live_delegate", &self.has_live_delegate())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct MockHotkeyDelegate {
        accept: bool,
        recorded_keys: Mutex<Vec<String>>,
    }

    impl MockHotkeyDelegate {
        fn new(accept: bool) -> Self {
            Self {
                accept,
                recorded_keys: Mutex::new(Vec::new()),
            }
        }

        fn keys(&self) -> Vec<String> {
            self.recorded_keys.lock().expect("lock poisoned").clone()
        }
    }

    impl VLCHotkeyChangeWindowDelegate for MockHotkeyDelegate {
        fn change_hotkey_to(&self, key: &str) -> bool {
            self.recorded_keys
                .lock()
                .expect("lock poisoned")
                .push(key.to_string());
            self.accept
        }
    }

    #[test]
    fn default_window_has_no_delegate_and_returns_false() {
        let window = VLCHotkeyChangeWindow::new();
        assert!(window.hotkey_delegate().is_none());
        assert!(!window.has_live_delegate());
        assert!(!window.change_hotkey_to("Space"));
        assert_eq!(window.dispatch_hotkey_change("Space"), Ok(false));
    }

    #[test]
    fn bind_and_dispatch_forwards_key_to_delegate() {
        let mut window = VLCHotkeyChangeWindow::new();
        let delegate = Arc::new(MockHotkeyDelegate::new(true));

        window.bind_hotkey_delegate(&delegate);
        assert!(window.has_live_delegate());
        assert!(window.hotkey_delegate().is_some());

        assert_eq!(window.dispatch_hotkey_change("Command-Shift-Space"), Ok(true));
        assert!(window.change_hotkey_to("Ctrl-Alt-F1"));
        assert_eq!(
            delegate.keys(),
            vec![
                "Command-Shift-Space".to_string(),
                "Ctrl-Alt-F1".to_string(),
            ]
        );
    }

    #[test]
    fn weak_delegate_zeros_out_when_owner_dropped() {
        let mut window = VLCHotkeyChangeWindow::new();
        {
            let delegate = Arc::new(MockHotkeyDelegate::new(true));
            window.bind_hotkey_delegate(&delegate);
            assert!(window.has_live_delegate());
        }

        assert!(!window.has_live_delegate());
        assert!(window.hotkey_delegate().is_none());
        assert!(!window.change_hotkey_to("Esc"));
        assert_eq!(window.dispatch_hotkey_change("Esc"), Ok(false));
    }

    #[test]
    fn clear_delegate_and_empty_key_validation() {
        let mut window = VLCHotkeyChangeWindow::new();
        let delegate = Arc::new(MockHotkeyDelegate::new(false));
        window.bind_hotkey_delegate(&delegate);

        assert_eq!(window.dispatch_hotkey_change("Enter"), Ok(false));
        assert_eq!(delegate.keys(), vec!["Enter".to_string()]);

        assert!(matches!(
            window.dispatch_hotkey_change(""),
            Err(VlcError::InvalidArg(_))
        ));

        window.clear_hotkey_delegate();
        assert!(!window.has_live_delegate());
        assert!(!window.change_hotkey_to("Tab"));
        assert_eq!(delegate.keys(), vec!["Enter".to_string()]);
    }
}
