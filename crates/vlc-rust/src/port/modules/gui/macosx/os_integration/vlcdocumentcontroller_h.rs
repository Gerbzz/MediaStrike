//! Pure-Rust port of `videolan/vlc`
//! `modules/gui/macosx/os-integration/VLCDocumentController.h`.
//!
//! Upstream source: `modules/gui/macosx/os-integration/VLCDocumentController.h`
//! Copyright (C) 2016 VLC authors and VideoLAN
//! Authors: David Fuhrmann <david dot fuhrmann at googlemail dot com>
//! License: GNU General Public License v2.0 or later (GPL-2.0-or-later),
//! compatible with VLC's LGPL-2.1-or-later / GPL-2.0-or-later licensing.

use std::collections::BTreeMap;

#[allow(unused_imports)]
use crate::prelude::*;

/// `NSUserDefaults` dictionary key storing resume points for recently played media.
pub const RECENTLY_PLAYED_MEDIA_KEY: &str = "recentlyPlayedMedia";

/// `NSUserDefaults` array key storing the ordered list of recently played media MRLs.
pub const RECENTLY_PLAYED_MEDIA_LIST_KEY: &str = "recentlyPlayedMediaList";

/// Rust trait interface mirroring Cocoa's `NSDocumentController` contract
/// inherited by `@interface VLCDocumentController : NSDocumentController`.
pub trait NsDocumentController {
    /// Returns the ordered list of recent document URLs/MRLs (`recentDocumentURLs`).
    fn recent_document_urls(&self) -> &[String];

    /// Records a newly opened document URL/MRL in the recent-documents list
    /// (`noteNewRecentDocumentURL:`), moving existing entries to the front.
    fn note_new_recent_document_url(&mut self, url: &str) -> VlcResult<()>;

    /// Clears the recent-documents list (`clearRecentDocuments:`).
    fn clear_recent_documents(&mut self);
}

/// Pure-Rust representation of `@interface VLCDocumentController : NSDocumentController`
/// declared in `modules/gui/macosx/os-integration/VLCDocumentController.h`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VlcDocumentController {
    recent_document_urls: Vec<String>,
    recently_played_media: BTreeMap<String, VlcValue>,
    recently_played_media_list: Vec<String>,
}

/// Exact Objective-C type alias matching `VLCDocumentController`.
pub type VLCDocumentController = VlcDocumentController;

impl VlcDocumentController {
    /// Allocates and initializes a new `VLCDocumentController` (`[[VLCDocumentController alloc] init]`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Cocoa-style initializer alias (`init`).
    pub fn init() -> Self {
        Self::new()
    }

    /// Returns the resume-point map mirrored from `NSUserDefaults` (`recentlyPlayedMedia`).
    pub fn recently_played_media(&self) -> &BTreeMap<String, VlcValue> {
        &self.recently_played_media
    }

    /// Returns the ordered recent media list mirrored from `NSUserDefaults` (`recentlyPlayedMediaList`).
    pub fn recently_played_media_list(&self) -> &[String] {
        &self.recently_played_media_list
    }

    /// Records a recently played media MRL and optional resume position, also updating the
    /// inherited `NSDocumentController` recent-document URLs.
    pub fn record_recent_media(
        &mut self,
        mrl: &str,
        resume_position: Option<VlcValue>,
    ) -> VlcResult<()> {
        let trimmed = mrl.trim();
        self.note_new_recent_document_url(trimmed)?;

        self.recently_played_media_list
            .retain(|item| item != trimmed);
        self.recently_played_media_list
            .insert(0, trimmed.to_string());

        if let Some(pos) = resume_position {
            self.recently_played_media
                .insert(trimmed.to_string(), pos);
        }

        Ok(())
    }

    /// Clears recent documents along with VLC's `recentlyPlayedMedia` and
    /// `recentlyPlayedMediaList` defaults entries (`- (IBAction)clearRecentDocuments:(id)sender`).
    pub fn clear_recent_documents(&mut self) {
        self.recently_played_media.clear();
        self.recently_played_media_list.clear();
        self.recent_document_urls.clear();
    }
}

impl NsDocumentController for VlcDocumentController {
    fn recent_document_urls(&self) -> &[String] {
        &self.recent_document_urls
    }

    fn note_new_recent_document_url(&mut self, url: &str) -> VlcResult<()> {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return Err(VlcError::InvalidArg(
                "recent document URL must not be empty".to_string(),
            ));
        }
        self.recent_document_urls.retain(|existing| existing != trimmed);
        self.recent_document_urls.insert(0, trimmed.to_string());
        Ok(())
    }

    fn clear_recent_documents(&mut self) {
        VlcDocumentController::clear_recent_documents(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_controller_starts_with_empty_recent_state() {
        let controller = VLCDocumentController::init();
        assert!(controller.recent_document_urls().is_empty());
        assert!(controller.recently_played_media().is_empty());
        assert!(controller.recently_played_media_list().is_empty());
    }

    #[test]
    fn note_new_recent_document_url_validates_and_deduplicates() {
        let mut controller = VLCDocumentController::new();
        assert!(matches!(
            controller.note_new_recent_document_url("   "),
            Err(VlcError::InvalidArg(_))
        ));

        controller
            .note_new_recent_document_url("file:///movies/first.mkv")
            .expect("valid first url");
        controller
            .note_new_recent_document_url("file:///movies/second.mkv")
            .expect("valid second url");
        controller
            .note_new_recent_document_url("file:///movies/first.mkv")
            .expect("re-insert first url at front");

        assert_eq!(
            controller.recent_document_urls(),
            &[
                "file:///movies/first.mkv".to_string(),
                "file:///movies/second.mkv".to_string(),
            ]
        );
    }

    #[test]
    fn clear_recent_documents_clears_inherited_and_vlc_recent_media() {
        let mut controller = VLCDocumentController::new();
        controller
            .record_recent_media("file:///audio/track.flac", Some(VlcValue::Int(42)))
            .expect("valid media MRL");
        assert_eq!(controller.recent_document_urls().len(), 1);
        assert_eq!(
            controller
                .recently_played_media()
                .get("file:///audio/track.flac"),
            Some(&VlcValue::Int(42))
        );
        assert_eq!(
            controller.recently_played_media_list(),
            &["file:///audio/track.flac".to_string()]
        );

        let as_base: &mut dyn NsDocumentController = &mut controller;
        as_base.clear_recent_documents();

        assert!(controller.recent_document_urls().is_empty());
        assert!(controller.recently_played_media().is_empty());
        assert!(controller.recently_played_media_list().is_empty());
    }
}
