//! Pure-Rust port of `videolan/vlc` `modules/gui/macosx/preferences/VLCSimplePreferencesPane.h`.
//!
//! Upstream provenance:
//! - File: `modules/gui/macosx/preferences/VLCSimplePreferencesPane.h`
//! - Copyright (C) 2008-2019 VLC authors and VideoLAN
//! - Author: Serhii Bykov <esphynox@gmail.com>
//! - License: GPL-2.0-or-later (compatible with MediaStrike `LGPL-2.1-or-later` / `GPL-2.0-or-later` provenance)
//!
//! Defines the lifecycle interface (`@protocol VLCSimplePreferencesPane`) implemented by
//! macOS simple preferences panes for initializing, resetting, and persisting user settings.

/// Lifecycle contract for a VLC simple preferences pane.
///
/// Mirrors the Objective-C protocol `@protocol VLCSimplePreferencesPane <NSObject>` from
/// `modules/gui/macosx/preferences/VLCSimplePreferencesPane.h`.
///
/// Implementors represent an individual preferences category pane (such as interface,
/// audio, video, subtitles, input/codecs, or hotkeys) whose controls are populated from,
/// reset to, and saved back into VLC's configuration store.
pub trait VlcSimplePreferencesPane {
    /// Initializes and populates the pane's controls from current preference values.
    ///
    /// Upstream selector: `- (void)setupControls`.
    fn setup_controls(&mut self);

    /// Resets the pane's controls back to their saved or default values.
    ///
    /// Upstream selector: `- (void)resetControls`.
    fn reset_controls(&mut self);

    /// Persists any modified settings from the pane's controls.
    ///
    /// Upstream selector: `- (void)saveChangedSettings`.
    fn save_changed_settings(&mut self);
}

/// Enumerates the lifecycle actions defined by [`VlcSimplePreferencesPane`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SimplePreferencesPaneAction {
    /// Corresponds to [`VlcSimplePreferencesPane::setup_controls`].
    SetupControls,
    /// Corresponds to [`VlcSimplePreferencesPane::reset_controls`].
    ResetControls,
    /// Corresponds to [`VlcSimplePreferencesPane::save_changed_settings`].
    SaveChangedSettings,
}

impl SimplePreferencesPaneAction {
    /// Returns the canonical Objective-C selector name from the upstream header.
    pub const fn selector_name(self) -> &'static str {
        match self {
            Self::SetupControls => "setupControls",
            Self::ResetControls => "resetControls",
            Self::SaveChangedSettings => "saveChangedSettings",
        }
    }

    /// Dispatches this lifecycle action onto a [`VlcSimplePreferencesPane`] instance.
    pub fn apply<P: VlcSimplePreferencesPane + ?Sized>(self, pane: &mut P) {
        match self {
            Self::SetupControls => pane.setup_controls(),
            Self::ResetControls => pane.reset_controls(),
            Self::SaveChangedSettings => pane.save_changed_settings(),
        }
    }
}

/// Applies a [`SimplePreferencesPaneAction`] sequentially to a collection of panes.
pub fn apply_to_panes<'a, I, P>(panes: I, action: SimplePreferencesPaneAction)
where
    I: IntoIterator<Item = &'a mut P>,
    P: VlcSimplePreferencesPane + ?Sized + 'a,
{
    for pane in panes {
        action.apply(pane);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockPreferencesPane {
        stored_volume: i32,
        control_volume: i32,
        setup_count: usize,
        reset_count: usize,
        save_count: usize,
    }

    impl MockPreferencesPane {
        fn new(initial_volume: i32) -> Self {
            Self {
                stored_volume: initial_volume,
                control_volume: 0,
                setup_count: 0,
                reset_count: 0,
                save_count: 0,
            }
        }
    }

    impl VlcSimplePreferencesPane for MockPreferencesPane {
        fn setup_controls(&mut self) {
            self.control_volume = self.stored_volume;
            self.setup_count += 1;
        }

        fn reset_controls(&mut self) {
            self.control_volume = self.stored_volume;
            self.reset_count += 1;
        }

        fn save_changed_settings(&mut self) {
            if self.control_volume != self.stored_volume {
                self.stored_volume = self.control_volume;
                self.save_count += 1;
            }
        }
    }

    #[test]
    fn lifecycle_controls_setup_reset_and_save() {
        let mut pane = MockPreferencesPane::new(75);

        pane.setup_controls();
        assert_eq!(pane.control_volume, 75);
        assert_eq!(pane.setup_count, 1);

        // Simulate user changing control value, then discarding via reset.
        pane.control_volume = 30;
        pane.reset_controls();
        assert_eq!(pane.control_volume, 75);
        assert_eq!(pane.stored_volume, 75);
        assert_eq!(pane.reset_count, 1);

        // Saving without changes should be a no-op on stored state.
        pane.save_changed_settings();
        assert_eq!(pane.save_count, 0);

        // Modify and save.
        pane.control_volume = 90;
        pane.save_changed_settings();
        assert_eq!(pane.stored_volume, 90);
        assert_eq!(pane.save_count, 1);
    }

    #[test]
    fn dynamic_dispatch_across_trait_objects() {
        let mut log_a: Vec<&'static str> = Vec::new();
        let mut log_b: Vec<&'static str> = Vec::new();

        struct RecordingPane<'a>(&'a mut Vec<&'static str>);

        impl VlcSimplePreferencesPane for RecordingPane<'_> {
            fn setup_controls(&mut self) {
                self.0.push("setup");
            }

            fn reset_controls(&mut self) {
                self.0.push("reset");
            }

            fn save_changed_settings(&mut self) {
                self.0.push("save");
            }
        }

        {
            let mut panes: Vec<Box<dyn VlcSimplePreferencesPane + '_>> = vec![
                Box::new(RecordingPane(&mut log_a)),
                Box::new(RecordingPane(&mut log_b)),
            ];

            apply_to_panes(
                panes.iter_mut().map(|p| p.as_mut()),
                SimplePreferencesPaneAction::SetupControls,
            );
            apply_to_panes(
                panes.iter_mut().map(|p| p.as_mut()),
                SimplePreferencesPaneAction::ResetControls,
            );
            apply_to_panes(
                panes.iter_mut().map(|p| p.as_mut()),
                SimplePreferencesPaneAction::SaveChangedSettings,
            );
        }

        assert_eq!(log_a, vec!["setup", "reset", "save"]);
        assert_eq!(log_b, vec!["setup", "reset", "save"]);
    }

    #[test]
    fn selector_names_match_upstream_protocol() {
        assert_eq!(
            SimplePreferencesPaneAction::SetupControls.selector_name(),
            "setupControls"
        );
        assert_eq!(
            SimplePreferencesPaneAction::ResetControls.selector_name(),
            "resetControls"
        );
        assert_eq!(
            SimplePreferencesPaneAction::SaveChangedSettings.selector_name(),
            "saveChangedSettings"
        );
    }
}
