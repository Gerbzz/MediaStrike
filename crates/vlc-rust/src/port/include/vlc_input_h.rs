//! Pure-Rust port of `videolan/vlc` `include/vlc_input.h` (Core input structures).
//!
//! Upstream provenance:
//! - Source: `include/vlc_input.h` in `videolan/vlc`
//! - Copyright (C) 1999-2015 VLC authors and VideoLAN
//! - Authors: Christophe Massiot, Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::Arc;

use crate::prelude::*;

/// Opaque input resource handle (`input_resource_t`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct InputResource {
    _private: (),
}

impl InputResource {
    /// Creates a new opaque `InputResource` placeholder.
    pub const fn new() -> Self {
        Self { _private: () }
    }
}

/// C-compatible type alias for [`InputResource`].
pub type input_resource_t = InputResource;

// ---------------------------------------------------------------------------
// Seek point: (generalisation of chapters)
// ---------------------------------------------------------------------------

/// Chapter / seek point (`seekpoint_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seekpoint {
    /// Time offset in VLC ticks (`-1` when unset, matching `vlc_seekpoint_New`).
    pub i_time_offset: VlcTick,
    /// Optional human-readable chapter/seekpoint name.
    pub psz_name: Option<String>,
}

impl Default for Seekpoint {
    fn default() -> Self {
        Self {
            i_time_offset: -1,
            psz_name: None,
        }
    }
}

impl Seekpoint {
    /// Allocates/constructs an empty seekpoint (`i_time_offset = -1`, `psz_name = None`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Constructs a seekpoint with the given time offset and name.
    pub fn with_name(time_offset: VlcTick, name: impl Into<String>) -> Self {
        Self {
            i_time_offset: time_offset,
            psz_name: Some(name.into()),
        }
    }

    /// Deep-clones this seekpoint.
    pub fn duplicate(&self) -> Self {
        self.clone()
    }
}

/// C-compatible type alias for [`Seekpoint`].
pub type seekpoint_t = Seekpoint;

/// Rust equivalent of `vlc_seekpoint_New`.
pub fn vlc_seekpoint_New() -> Seekpoint {
    Seekpoint::new()
}

/// Rust equivalent of `vlc_seekpoint_Delete` (explicitly drops the seekpoint).
pub fn vlc_seekpoint_Delete(_point: Seekpoint) {}

/// Rust equivalent of `vlc_seekpoint_Duplicate`.
pub fn vlc_seekpoint_Duplicate(src: &Seekpoint) -> Seekpoint {
    src.duplicate()
}

// ---------------------------------------------------------------------------
// Title
// ---------------------------------------------------------------------------

/// Menu title (`INPUT_TITLE_MENU`).
pub const INPUT_TITLE_MENU: u32 = 0x01;
/// Interactive title where playback position has no meaning (`INPUT_TITLE_INTERACTIVE`).
pub const INPUT_TITLE_INTERACTIVE: u32 = 0x02;
/// Main title (`INPUT_TITLE_MAIN`).
pub const INPUT_TITLE_MAIN: u32 = 0x04;

/// Input title descriptor (`input_title_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputTitle {
    /// Optional title name.
    pub psz_name: Option<String>,
    /// Length in microseconds (`VlcTick`) if known, else `0`.
    pub i_length: VlcTick,
    /// Bitmask of `INPUT_TITLE_*` flags (`INPUT_TITLE_MENU`, `INPUT_TITLE_INTERACTIVE`, `INPUT_TITLE_MAIN`).
    pub i_flags: u32,
    /// Ordered seekpoints (chapters) belonging to this title.
    pub seekpoint: Vec<Seekpoint>,
}

impl InputTitle {
    /// Constructs an empty `InputTitle` (`i_flags = 0`, `i_length = 0`, no seekpoints).
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of seekpoints (corresponding to `input_title_t::i_seekpoint`).
    pub fn i_seekpoint(&self) -> usize {
        self.seekpoint.len()
    }

    /// Appends a seekpoint to this title.
    pub fn add_seekpoint(&mut self, point: Seekpoint) {
        self.seekpoint.push(point);
    }

    /// Returns `true` if `INPUT_TITLE_MENU` is set.
    pub const fn is_menu(&self) -> bool {
        (self.i_flags & INPUT_TITLE_MENU) != 0
    }

    /// Returns `true` if `INPUT_TITLE_INTERACTIVE` is set.
    pub const fn is_interactive(&self) -> bool {
        (self.i_flags & INPUT_TITLE_INTERACTIVE) != 0
    }

    /// Returns `true` if `INPUT_TITLE_MAIN` is set.
    pub const fn is_main(&self) -> bool {
        (self.i_flags & INPUT_TITLE_MAIN) != 0
    }

    /// Deep-clones this title and all of its seekpoints.
    pub fn duplicate(&self) -> Self {
        Self {
            psz_name: self.psz_name.clone(),
            i_length: self.i_length,
            i_flags: self.i_flags,
            seekpoint: self.seekpoint.iter().map(Seekpoint::duplicate).collect(),
        }
    }
}

/// C-compatible type alias for [`InputTitle`].
pub type input_title_t = InputTitle;

/// Rust equivalent of `vlc_input_title_New`.
pub fn vlc_input_title_New() -> InputTitle {
    InputTitle::new()
}

/// Rust equivalent of `vlc_input_title_Delete` (explicitly drops the title).
pub fn vlc_input_title_Delete(_t: InputTitle) {}

/// Rust equivalent of `vlc_input_title_Duplicate`.
pub fn vlc_input_title_Duplicate(t: &InputTitle) -> InputTitle {
    t.duplicate()
}

// ---------------------------------------------------------------------------
// Attachments
// ---------------------------------------------------------------------------

/// Input attachment payload (`input_attachment_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct InputAttachment {
    /// Attachment name (e.g. font filename or cover art identifier).
    pub psz_name: Option<String>,
    /// MIME media type (e.g. `"image/png"`, `"application/x-truetype-font"`).
    pub psz_mime: Option<String>,
    /// Optional human-readable description.
    pub psz_description: Option<String>,
    /// Raw attachment payload bytes (`p_data` / `i_data` in C).
    pub data: Vec<u8>,
}

impl InputAttachment {
    /// Constructs a new `InputAttachment`.
    pub fn new(
        name: Option<&str>,
        mime: Option<&str>,
        description: Option<&str>,
        data: Option<&[u8]>,
    ) -> Self {
        Self {
            psz_name: name.map(str::to_owned),
            psz_mime: mime.map(str::to_owned),
            psz_description: description.map(str::to_owned),
            data: data.map_or_else(Vec::new, |bytes| bytes.to_vec()),
        }
    }

    /// Returns the byte length of the attachment payload (`i_data` in C).
    pub fn i_data(&self) -> usize {
        self.data.len()
    }
}

/// C-compatible type alias for [`InputAttachment`].
pub type input_attachment_t = InputAttachment;

/// Creates a new reference-counted [`InputAttachment`] (`vlc_input_attachment_New`).
pub fn vlc_input_attachment_New(
    psz_name: Option<&str>,
    psz_mime: Option<&str>,
    psz_description: Option<&str>,
    p_data: Option<&[u8]>,
) -> Arc<InputAttachment> {
    Arc::new(InputAttachment::new(
        psz_name,
        psz_mime,
        psz_description,
        p_data,
    ))
}

/// Increments the reference count of an attachment (`vlc_input_attachment_Hold`).
pub fn vlc_input_attachment_Hold(a: &Arc<InputAttachment>) -> Arc<InputAttachment> {
    Arc::clone(a)
}

/// Releases one reference to an attachment (`vlc_input_attachment_Release`).
pub fn vlc_input_attachment_Release(_a: Arc<InputAttachment>) {}

// ---------------------------------------------------------------------------
// Input rate
// ---------------------------------------------------------------------------

/// Minimal playback rate value (`INPUT_RATE_MIN`).
pub const INPUT_RATE_MIN: f32 = 0.03125;
/// Maximal playback rate value (`INPUT_RATE_MAX`).
pub const INPUT_RATE_MAX: f32 = 31.25;
/// Nominal (1x) playback rate value.
pub const INPUT_RATE_DEFAULT: f32 = 1.0;

/// Clamps an input playback rate to `[INPUT_RATE_MIN, INPUT_RATE_MAX]`.
///
/// Non-finite (`NaN`) values fall back to [`INPUT_RATE_DEFAULT`].
pub fn clamp_input_rate(rate: f32) -> f32 {
    if rate.is_nan() {
        INPUT_RATE_DEFAULT
    } else {
        rate.clamp(INPUT_RATE_MIN, INPUT_RATE_MAX)
    }
}

/// Validates that `rate` is finite and within `[INPUT_RATE_MIN, INPUT_RATE_MAX]`.
pub fn validate_input_rate(rate: f32) -> VlcResult<f32> {
    if !rate.is_finite() || !(INPUT_RATE_MIN..=INPUT_RATE_MAX).contains(&rate) {
        return Err(VlcError::InvalidArg(format!(
            "input rate {rate} out of range [{INPUT_RATE_MIN}, {INPUT_RATE_MAX}]"
        )));
    }
    Ok(rate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seekpoint_new_and_duplicate() {
        let empty = vlc_seekpoint_New();
        assert_eq!(empty.i_time_offset, -1);
        assert_eq!(empty.psz_name, None);

        let mut chapter = Seekpoint::with_name(vlc_tick_from_sec(42), "Chapter 1");
        let cloned = vlc_seekpoint_Duplicate(&chapter);
        chapter.psz_name = Some("Mutated".to_string());
        assert_eq!(cloned.i_time_offset, 42_000_000);
        assert_eq!(cloned.psz_name.as_deref(), Some("Chapter 1"));
        vlc_seekpoint_Delete(chapter);
        vlc_seekpoint_Delete(empty);
    }

    #[test]
    fn input_title_flags_and_duplicate() {
        let mut title = vlc_input_title_New();
        assert_eq!(title.i_length, 0);
        assert_eq!(title.i_flags, 0);
        assert_eq!(title.i_seekpoint(), 0);

        title.psz_name = Some("Main Feature".to_string());
        title.i_length = vlc_tick_from_ms(120_000);
        title.i_flags = INPUT_TITLE_MAIN | INPUT_TITLE_INTERACTIVE;
        title.add_seekpoint(Seekpoint::with_name(0, "Start"));
        title.add_seekpoint(Seekpoint::with_name(vlc_tick_from_sec(60), "Middle"));

        assert!(title.is_main());
        assert!(title.is_interactive());
        assert!(!title.is_menu());

        let dup = vlc_input_title_Duplicate(&title);
        assert_eq!(dup, title);
        assert_eq!(dup.i_seekpoint(), 2);
        assert_eq!(dup.seekpoint[1].psz_name.as_deref(), Some("Middle"));
        vlc_input_title_Delete(title);
    }

    #[test]
    fn attachment_hold_and_release() {
        let payload = [0x89, 0x50, 0x4E, 0x47];
        let att = vlc_input_attachment_New(
            Some("cover.png"),
            Some("image/png"),
            Some("Album cover"),
            Some(&payload),
        );
        assert_eq!(Arc::strong_count(&att), 1);
        assert_eq!(att.i_data(), 4);
        assert_eq!(att.psz_name.as_deref(), Some("cover.png"));
        assert_eq!(att.psz_mime.as_deref(), Some("image/png"));
        assert_eq!(att.psz_description.as_deref(), Some("Album cover"));

        let held = vlc_input_attachment_Hold(&att);
        assert_eq!(Arc::strong_count(&att), 2);
        vlc_input_attachment_Release(held);
        assert_eq!(Arc::strong_count(&att), 1);
        vlc_input_attachment_Release(att);
    }

    #[test]
    fn input_rate_bounds_and_validation() {
        assert_eq!(INPUT_RATE_MIN, 0.03125);
        assert_eq!(INPUT_RATE_MAX, 31.25);
        assert_eq!(clamp_input_rate(0.001), INPUT_RATE_MIN);
        assert_eq!(clamp_input_rate(100.0), INPUT_RATE_MAX);
        assert_eq!(clamp_input_rate(f32::NAN), INPUT_RATE_DEFAULT);

        assert_eq!(validate_input_rate(1.5), Ok(1.5));
        assert!(validate_input_rate(0.0).is_err());
        assert!(validate_input_rate(32.0).is_err());
        assert!(validate_input_rate(f32::INFINITY).is_err());
    }
}
