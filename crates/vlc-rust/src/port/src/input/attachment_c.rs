//! Pure-Rust port of `videolan/vlc` `src/input/attachment.c` (and `include/vlc_input.h`
//! attachment definitions).
//!
//! Upstream provenance:
//! - Source file: `src/input/attachment.c`
//! - Copyright (C) 1999-2020 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later.
//!
//! Provides atomically reference-counted immutable input attachments (`InputAttachment` /
//! `input_attachment_t`) carrying a name, MIME type, description, and binary payload.

use std::ops::Deref;
use std::sync::Arc;

use crate::prelude::*;

/// Immutable payload and metadata of a VLC input attachment (`struct input_attachment_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct InputAttachmentData {
    /// Attachment filename or identifier (`psz_name`).
    pub name: String,
    /// MIME media type (`psz_mime`).
    pub mime: String,
    /// Human-readable description (`psz_description`).
    pub description: String,
    /// Raw attachment payload bytes (`p_data`, length `i_data`).
    pub data: Vec<u8>,
}

/// Atomically reference-counted input attachment handle.
///
/// Mirrors `struct input_attachment_priv` (`input_attachment_t` + `vlc_atomic_rc_t`)
/// using safe `std::sync::Arc` atomic reference counting:
/// - Creation initializes the reference count to `1`.
/// - [`InputAttachment::hold`] / [`vlc_input_attachment_Hold`] increments the reference count.
/// - Dropping or calling [`vlc_input_attachment_Release`] decrements the reference count and
///   releases the underlying strings and byte buffer when it reaches `0`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct InputAttachment {
    inner: Arc<InputAttachmentData>,
}

/// Upstream C type alias for [`InputAttachment`].
pub type input_attachment_t = InputAttachment;

impl InputAttachment {
    /// Creates a new input attachment with reference count `1`.
    ///
    /// Mirrors `vlc_input_attachment_New`: `None` metadata fields default to `""`, and
    /// `None` data produces an empty payload.
    pub fn new(
        name: Option<&str>,
        mime: Option<&str>,
        description: Option<&str>,
        data: Option<&[u8]>,
    ) -> Self {
        let payload = data.map(<[u8]>::to_vec).unwrap_or_default();
        Self {
            inner: Arc::new(InputAttachmentData {
                name: name.unwrap_or("").to_owned(),
                mime: mime.unwrap_or("").to_owned(),
                description: description.unwrap_or("").to_owned(),
                data: payload,
            }),
        }
    }

    /// Creates a new input attachment copying exactly `data_len` bytes from `data`.
    ///
    /// Matches the `(p_data, i_data)` contract of `vlc_input_attachment_New`:
    /// - If `data_len == 0`, an empty buffer is allocated regardless of whether `data` is `None`.
    /// - If `data_len > 0`, `data` must be `Some(slice)` with `slice.len() >= data_len`.
    pub fn try_new(
        name: Option<&str>,
        mime: Option<&str>,
        description: Option<&str>,
        data: Option<&[u8]>,
        data_len: usize,
    ) -> VlcResult<Self> {
        let payload = if data_len == 0 {
            Vec::new()
        } else {
            let Some(bytes) = data else {
                return Err(VlcError::InvalidArg(
                    "attachment data must be provided when data_len > 0".to_owned(),
                ));
            };
            if bytes.len() < data_len {
                return Err(VlcError::InvalidArg(format!(
                    "attachment data slice length {} is smaller than requested {data_len}",
                    bytes.len()
                )));
            }
            bytes[..data_len].to_vec()
        };

        Ok(Self {
            inner: Arc::new(InputAttachmentData {
                name: name.unwrap_or("").to_owned(),
                mime: mime.unwrap_or("").to_owned(),
                description: description.unwrap_or("").to_owned(),
                data: payload,
            }),
        })
    }

    /// Creates a new input attachment directly from owned strings and a byte vector.
    pub fn from_vec(
        name: impl Into<String>,
        mime: impl Into<String>,
        description: impl Into<String>,
        data: Vec<u8>,
    ) -> Self {
        Self {
            inner: Arc::new(InputAttachmentData {
                name: name.into(),
                mime: mime.into(),
                description: description.into(),
                data,
            }),
        }
    }

    /// Increments the atomic reference count and returns a new handle to the same attachment.
    ///
    /// Mirrors `vlc_input_attachment_Hold`.
    #[inline]
    pub fn hold(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
        }
    }

    /// Releases an optional attachment handle, decrementing the atomic reference count.
    ///
    /// Passing `None` is a no-op, matching `if (!a) return;` in `vlc_input_attachment_Release`.
    #[inline]
    pub fn release(attachment: Option<Self>) {
        drop(attachment);
    }

    /// Returns the attachment name (`psz_name`).
    #[inline]
    pub fn name(&self) -> &str {
        &self.inner.name
    }

    /// Returns the attachment MIME type (`psz_mime`).
    #[inline]
    pub fn mime(&self) -> &str {
        &self.inner.mime
    }

    /// Returns the attachment description (`psz_description`).
    #[inline]
    pub fn description(&self) -> &str {
        &self.inner.description
    }

    /// Returns the attachment payload bytes (`p_data`).
    #[inline]
    pub fn data(&self) -> &[u8] {
        &self.inner.data
    }

    /// Returns the byte length of the attachment payload (`i_data`).
    #[inline]
    pub fn data_len(&self) -> usize {
        self.inner.data.len()
    }

    /// Returns `true` if the attachment payload is empty.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.inner.data.is_empty()
    }

    /// Returns the current strong atomic reference count.
    #[inline]
    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }

    /// Returns `true` if two handles point to the same underlying allocation.
    #[inline]
    pub fn ptr_eq(lhs: &Self, rhs: &Self) -> bool {
        Arc::ptr_eq(&lhs.inner, &rhs.inner)
    }
}

impl Deref for InputAttachment {
    type Target = InputAttachmentData;

    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

/// Allocates a new input attachment (`vlc_input_attachment_New`).
pub fn vlc_input_attachment_New(
    name: Option<&str>,
    mime: Option<&str>,
    description: Option<&str>,
    data: Option<&[u8]>,
) -> InputAttachment {
    InputAttachment::new(name, mime, description, data)
}

/// Allocates a new input attachment with explicit byte count validation.
pub fn vlc_input_attachment_NewWithLen(
    name: Option<&str>,
    mime: Option<&str>,
    description: Option<&str>,
    data: Option<&[u8]>,
    data_len: usize,
) -> VlcResult<InputAttachment> {
    InputAttachment::try_new(name, mime, description, data, data_len)
}

/// Atomically retains an input attachment (`vlc_input_attachment_Hold`).
pub fn vlc_input_attachment_Hold(attachment: &InputAttachment) -> InputAttachment {
    attachment.hold()
}

/// Releases an input attachment reference (`vlc_input_attachment_Release`).
pub fn vlc_input_attachment_Release(attachment: Option<InputAttachment>) {
    InputAttachment::release(attachment);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_defaults_none_fields_to_empty() {
        let att = vlc_input_attachment_New(None, None, None, None);
        assert_eq!(att.name(), "");
        assert_eq!(att.mime(), "");
        assert_eq!(att.description(), "");
        assert!(att.data().is_empty());
        assert_eq!(att.data_len(), 0);
        assert!(att.is_empty());
        assert_eq!(att.ref_count(), 1);
    }

    #[test]
    fn new_copies_metadata_and_payload_independently() {
        let mut buf = vec![0x89, 0x50, 0x4E, 0x47];
        let att = vlc_input_attachment_New(
            Some("cover.png"),
            Some("image/png"),
            Some("Album cover"),
            Some(&buf),
        );
        buf.fill(0xFF);

        assert_eq!(att.name(), "cover.png");
        assert_eq!(att.mime(), "image/png");
        assert_eq!(att.description(), "Album cover");
        assert_eq!(att.data(), &[0x89, 0x50, 0x4E, 0x47]);
        assert_eq!(att.data_len(), 4);
        assert!(!att.is_empty());
    }

    #[test]
    fn hold_and_release_manage_atomic_refcount() {
        let att1 = vlc_input_attachment_New(
            Some("font.ttf"),
            Some("application/x-truetype-font"),
            Some("Subtitle font"),
            Some(b"OTTO"),
        );
        assert_eq!(att1.ref_count(), 1);

        let att2 = vlc_input_attachment_Hold(&att1);
        assert_eq!(att1.ref_count(), 2);
        assert_eq!(att2.ref_count(), 2);
        assert!(InputAttachment::ptr_eq(&att1, &att2));

        let att3 = att2.hold();
        assert_eq!(att1.ref_count(), 3);

        vlc_input_attachment_Release(None);
        assert_eq!(att1.ref_count(), 3);

        vlc_input_attachment_Release(Some(att3));
        assert_eq!(att1.ref_count(), 2);

        vlc_input_attachment_Release(Some(att2));
        assert_eq!(att1.ref_count(), 1);
        assert_eq!(att1.data(), b"OTTO");
    }

    #[test]
    fn try_new_validates_explicit_length() {
        let empty =
            vlc_input_attachment_NewWithLen(Some("empty"), None, None, None, 0).expect("zero len");
        assert!(empty.is_empty());

        let prefix = vlc_input_attachment_NewWithLen(
            Some("slice"),
            Some("application/octet-stream"),
            None,
            Some(&[1, 2, 3, 4, 5]),
            3,
        )
        .expect("valid prefix len");
        assert_eq!(prefix.data(), &[1, 2, 3]);

        let missing = vlc_input_attachment_NewWithLen(Some("bad"), None, None, None, 4);
        assert!(matches!(missing, Err(VlcError::InvalidArg(_))));

        let too_short =
            vlc_input_attachment_NewWithLen(Some("short"), None, None, Some(&[1, 2]), 4);
        assert!(matches!(too_short, Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn attachment_is_thread_safe_across_holds() {
        let att = vlc_input_attachment_New(
            Some("chapters.xml"),
            Some("application/xml"),
            None,
            Some(b"<Chapters/>"),
        );
        let held = vlc_input_attachment_Hold(&att);
        let handle = std::thread::spawn(move || {
            assert_eq!(held.name(), "chapters.xml");
            assert_eq!(held.data(), b"<Chapters/>");
            held.ref_count()
        });

        let seen_rc = handle.join().expect("thread join");
        assert!(seen_rc >= 1);
        assert_eq!(att.ref_count(), 1);
    }
}
