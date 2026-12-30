//! Minimal MP4 box iterator.
//!
//! Pure-Rust port of `videolan/vlc` `modules/demux/mp4/minibox.h`.
//!
//! Copyright (C) 2017 VideoLabs, VLC authors and VideoLAN.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).

use crate::prelude::*;

/// A single parsed MP4 box view yielded by [`Mp4BoxIterator`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Mp4Box<'a> {
    /// Four-character box type (`i_type`).
    pub box_type: VlcFourcc,
    /// Box payload slice excluding the 8-byte box header (`p_payload`, `i_payload`).
    pub payload: &'a [u8],
}

/// Minimal stateful iterator over concatenated ISO Base Media / MP4 boxes.
///
/// Mirrors `mp4_box_iterator_t` from `modules/demux/mp4/minibox.h`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Mp4BoxIterator<'a> {
    /// Remaining unparsed input bytes (`p_buffer`, `i_buffer`).
    pub buffer: &'a [u8],
    /// Payload of the most recently yielded box (`p_payload`, `i_payload`).
    pub payload: &'a [u8],
    /// Type of the most recently yielded (or inspected) box (`i_type`).
    pub box_type: VlcFourcc,
}

impl<'a> Mp4BoxIterator<'a> {
    /// Creates a new iterator positioned at the start of `data`.
    pub const fn new(data: &'a [u8]) -> Self {
        Self {
            buffer: data,
            payload: &[],
            box_type: VlcFourcc(0),
        }
    }

    /// Initializes (or resets) the iterator over `data`.
    ///
    /// Mirrors `mp4_box_iterator_Init`.
    pub fn init(&mut self, data: &'a [u8]) {
        self.buffer = data;
        self.payload = &[];
        self.box_type = VlcFourcc(0);
    }

    /// Advances to the next box in `self.buffer`.
    ///
    /// Returns `true` and updates [`Self::payload`], [`Self::box_type`], and
    /// [`Self::buffer`] when a valid box header and complete payload are
    /// present; returns `false` otherwise.
    ///
    /// Mirrors `mp4_box_iterator_Next` (including the upstream `buffer.len() > 8`
    /// precondition).
    pub fn next_box(&mut self) -> bool {
        if self.buffer.len() > 8 {
            let size = u32::from_be_bytes([
                self.buffer[0],
                self.buffer[1],
                self.buffer[2],
                self.buffer[3],
            ]) as usize;
            self.box_type = VlcFourcc::from_bytes([
                self.buffer[4],
                self.buffer[5],
                self.buffer[6],
                self.buffer[7],
            ]);
            if size >= 8 && size <= self.buffer.len() {
                self.payload = &self.buffer[8..size];
                // Update for next run.
                self.buffer = &self.buffer[size..];
                return true;
            }
        }
        false
    }

    /// Returns the remaining unparsed bytes in the iterator.
    pub const fn remaining(&self) -> &'a [u8] {
        self.buffer
    }

    /// Returns the payload slice of the current box.
    pub const fn payload(&self) -> &'a [u8] {
        self.payload
    }

    /// Returns the FourCC type of the current box.
    pub const fn box_type(&self) -> VlcFourcc {
        self.box_type
    }
}

impl<'a> Iterator for Mp4BoxIterator<'a> {
    type Item = Mp4Box<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.next_box() {
            Some(Mp4Box {
                box_type: self.box_type,
                payload: self.payload,
            })
        } else {
            None
        }
    }
}

/// Initializes an [`Mp4BoxIterator`] over `data`.
///
/// Mirrors `mp4_box_iterator_Init`.
pub fn mp4_box_iterator_init<'a>(it: &mut Mp4BoxIterator<'a>, data: &'a [u8]) {
    it.init(data);
}

/// Advances an [`Mp4BoxIterator`] to the next box.
///
/// Mirrors `mp4_box_iterator_Next`.
pub fn mp4_box_iterator_next(it: &mut Mp4BoxIterator<'_>) -> bool {
    it.next_box()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_box(fourcc: [u8; 4], payload: &[u8]) -> Vec<u8> {
        let size = (8 + payload.len()) as u32;
        let mut out = Vec::with_capacity(size as usize);
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(&fourcc);
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn iterates_multiple_boxes_and_payloads() {
        let mut stream = Vec::new();
        stream.extend_from_slice(&make_box(*b"ftyp", b"isom"));
        stream.extend_from_slice(&make_box(*b"free", b"ab"));

        let boxes: Vec<Mp4Box<'_>> = Mp4BoxIterator::new(&stream).collect();
        assert_eq!(
            boxes,
            vec![
                Mp4Box {
                    box_type: VlcFourcc::from_bytes(*b"ftyp"),
                    payload: b"isom",
                },
                Mp4Box {
                    box_type: VlcFourcc::from_bytes(*b"free"),
                    payload: b"ab",
                },
            ]
        );
    }

    #[test]
    fn requires_more_than_8_bytes_like_upstream() {
        let empty_box = make_box(*b"skip", b"");
        assert_eq!(empty_box.len(), 8);
        let mut it = Mp4BoxIterator::new(&empty_box);
        assert!(!mp4_box_iterator_next(&mut it));

        let one_byte_box = make_box(*b"skip", b"x");
        mp4_box_iterator_init(&mut it, &one_byte_box);
        assert!(mp4_box_iterator_next(&mut it));
        assert_eq!(it.box_type(), VlcFourcc::from_bytes(*b"skip"));
        assert_eq!(it.payload(), b"x");
        assert!(it.remaining().is_empty());
        assert!(!mp4_box_iterator_next(&mut it));
    }

    #[test]
    fn rejects_invalid_and_truncated_sizes() {
        // Size < 8 (size = 4) inside a buffer of length > 8.
        let mut too_small = Vec::new();
        too_small.extend_from_slice(&4u32.to_be_bytes());
        too_small.extend_from_slice(b"moov");
        too_small.extend_from_slice(&[0u8; 4]);
        let mut it = Mp4BoxIterator::new(&too_small);
        assert!(!it.next_box());

        // Size > buffer.len() (claims 32 bytes, only 12 present).
        let mut truncated = Vec::new();
        truncated.extend_from_slice(&32u32.to_be_bytes());
        truncated.extend_from_slice(b"mdat");
        truncated.extend_from_slice(b"1234");
        it.init(&truncated);
        assert!(!it.next_box());
    }

    #[test]
    fn reinit_clears_previous_payload_and_iterates_new_data() {
        let first = make_box(*b"udta", b"hello");
        let second = make_box(*b"meta", b"world!");

        let mut it = Mp4BoxIterator::default();
        it.init(&first);
        assert!(it.next_box());
        assert_eq!(it.payload(), b"hello");

        it.init(&second);
        assert!(it.payload().is_empty());
        assert_eq!(it.box_type(), VlcFourcc(0));
        assert!(it.next_box());
        assert_eq!(it.box_type(), VlcFourcc::from_bytes(*b"meta"));
        assert_eq!(it.payload(), b"world!");
    }
}
