//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/BlockStreamInterface.hpp`.
//!
//! Copyright (C) 2015-2019 VideoLabs, VideoLAN and VLC Authors
//! SPDX-License-Identifier: LGPL-2.1-or-later
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.

use crate::prelude::*;

/// Abstract interface for sequentially reading media blocks (`block_t` / [`VlcFrame`])
/// from an adaptive streaming source.
///
/// Mirrors `adaptive::BlockStreamInterface` from
/// `modules/demux/adaptive/BlockStreamInterface.hpp`.
pub trait BlockStreamInterface {
    /// Reads and returns the next available media block, or `None` when no
    /// further blocks are available (equivalent to returning `nullptr` in C++).
    fn read_next_block(&mut self) -> Option<VlcFrame>;
}

impl<T: BlockStreamInterface + ?Sized> BlockStreamInterface for &mut T {
    fn read_next_block(&mut self) -> Option<VlcFrame> {
        (**self).read_next_block()
    }
}

impl<T: BlockStreamInterface + ?Sized> BlockStreamInterface for Box<T> {
    fn read_next_block(&mut self) -> Option<VlcFrame> {
        (**self).read_next_block()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    struct VecBlockStream {
        blocks: VecDeque<VlcFrame>,
    }

    impl VecBlockStream {
        fn new(blocks: Vec<VlcFrame>) -> Self {
            Self {
                blocks: VecDeque::from(blocks),
            }
        }
    }

    impl BlockStreamInterface for VecBlockStream {
        fn read_next_block(&mut self) -> Option<VlcFrame> {
            self.blocks.pop_front()
        }
    }

    #[test]
    fn reads_blocks_in_fifo_order_until_eof() {
        let mut f1 = VlcFrame::new(vec![1, 2, 3]);
        f1.pts = vlc_tick_from_ms(100);
        let mut f2 = VlcFrame::new(vec![4, 5]);
        f2.pts = vlc_tick_from_ms(200);

        let mut stream = VecBlockStream::new(vec![f1.clone(), f2.clone()]);
        assert_eq!(stream.read_next_block(), Some(f1));
        assert_eq!(stream.read_next_block(), Some(f2));
        assert_eq!(stream.read_next_block(), None);
        assert_eq!(stream.read_next_block(), None);
    }

    #[test]
    fn works_through_trait_object_and_mut_ref() {
        let frame = VlcFrame::new(vec![0xAA, 0xBB]);
        let mut boxed: Box<dyn BlockStreamInterface> =
            Box::new(VecBlockStream::new(vec![frame.clone()]));

        let mut_ref: &mut Box<dyn BlockStreamInterface> = &mut boxed;
        assert_eq!(mut_ref.read_next_block(), Some(frame));
        assert_eq!(boxed.read_next_block(), None);
    }

    #[test]
    fn empty_stream_returns_none_immediately() {
        let mut stream = VecBlockStream::new(Vec::new());
        assert!(stream.read_next_block().is_none());
    }
}
