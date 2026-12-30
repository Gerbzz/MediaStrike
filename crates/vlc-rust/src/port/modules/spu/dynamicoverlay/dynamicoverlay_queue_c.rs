//! Pure-Rust port of `videolan/vlc` `modules/spu/dynamicoverlay/dynamicoverlay_queue.c`.
//!
//! Dynamic overlay plugin command queue (`queue_t` and `Queue*` operations).
//!
//! Upstream provenance:
//! - File: `modules/spu/dynamicoverlay/dynamicoverlay_queue.c`
//! - Copyright (C) 2008-2009 VLC authors and VideoLAN
//! - Authors: Søren Bøg <avacore@videolan.org>, Jean-Paul Saman <jpsaman@videolan.org>
//! - License: LGPL-2.1-or-later (compatible with GPL-2.0-or-later)

use std::collections::VecDeque;

use crate::prelude::*;

/// Minimal text style metadata mirroring `text_style_t` fields used by
/// `commandparams_t` in `dynamicoverlay.h`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextStyle {
    pub font_name: Option<String>,
    pub font_size: i32,
    pub font_color: u32,
    pub font_alpha: u8,
    pub background_color: u32,
    pub background_alpha: u8,
    pub outline_color: u32,
    pub outline_alpha: u8,
    pub shadow_color: u32,
    pub shadow_alpha: u8,
    pub style_flags: u32,
}

/// Overlay command parameters (`commandparams_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandParams {
    /// Overlay identifier (`i_id`).
    pub id: usize,
    /// Shared memory identifier (`i_shmid`).
    pub shmid: i32,
    /// Chroma fourcc (`fourcc`).
    pub fourcc: VlcFourcc,
    /// Horizontal position (`i_x`).
    pub x: i32,
    /// Vertical position (`i_y`).
    pub y: i32,
    /// Overlay width (`i_width`).
    pub width: i32,
    /// Overlay height (`i_height`).
    pub height: i32,
    /// Alpha opacity value (`i_alpha`).
    pub alpha: i32,
    /// Text style (`fontstyle`).
    pub fontstyle: TextStyle,
    /// Visibility flag (`b_visible`).
    pub visible: bool,
}

/// Command descriptor metadata (`commanddesc_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandDesc {
    /// Command keyword (`psz_command`).
    pub command: String,
    /// Whether this command participates in atomic batching (`b_atomic`).
    pub atomic: bool,
}

/// Queued dynamic overlay command entry (`command_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Command {
    /// Descriptor of the command (`p_command`).
    pub command: Option<CommandDesc>,
    /// Execution status code (`i_status`).
    pub status: i32,
    /// Input parameters (`params`).
    pub params: CommandParams,
    /// Output result parameters (`results`).
    pub results: CommandParams,
}

impl Command {
    /// Creates a new `Command` with the given descriptor and parameters.
    pub fn new(command: Option<CommandDesc>, params: CommandParams) -> Self {
        Self {
            command,
            status: 0,
            params,
            results: CommandParams::default(),
        }
    }
}

/// FIFO queue of dynamic overlay commands (`queue_t`).
///
/// Mirrors the singly-linked head/tail queue from `dynamicoverlay_queue.c`
/// using a safe `VecDeque<Command>` with O(1) enqueue/dequeue and non-recursive
/// drop cleanup.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandQueue {
    entries: VecDeque<Command>,
}

impl CommandQueue {
    /// Creates a new empty `CommandQueue`.
    pub fn new() -> Self {
        Self {
            entries: VecDeque::new(),
        }
    }

    /// Initializes or resets the queue to an empty state (`QueueInit`).
    pub fn init(&mut self) -> VlcResult<()> {
        self.entries.clear();
        Ok(())
    }

    /// Destroys all queued commands and resets the queue (`QueueDestroy`).
    pub fn destroy(&mut self) -> VlcResult<()> {
        self.entries.clear();
        Ok(())
    }

    /// Enqueues a command at the tail of the queue (`QueueEnqueue`).
    pub fn enqueue(&mut self, cmd: Command) -> VlcResult<()> {
        self.entries.push_back(cmd);
        Ok(())
    }

    /// Dequeues and returns the command at the head of the queue (`QueueDequeue`).
    pub fn dequeue(&mut self) -> Option<Command> {
        self.entries.pop_front()
    }

    /// Transfers all commands from `source` to the tail of `self` (`QueueTransfer`),
    /// leaving `source` empty.
    pub fn transfer(&mut self, source: &mut CommandQueue) -> VlcResult<()> {
        if source.entries.is_empty() {
            return Ok(());
        }
        self.entries.append(&mut source.entries);
        Ok(())
    }

    /// Returns the number of commands currently in the queue.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the queue contains no commands.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns a reference to the head command without removing it.
    pub fn front(&self) -> Option<&Command> {
        self.entries.front()
    }

    /// Returns a reference to the tail command without removing it.
    pub fn back(&self) -> Option<&Command> {
        self.entries.back()
    }

    /// Iterates over queued commands from head to tail.
    pub fn iter(&self) -> std::collections::vec_deque::Iter<'_, Command> {
        self.entries.iter()
    }
}

/// Initializes a command queue (`QueueInit`).
pub fn queue_init(queue: &mut CommandQueue) -> VlcResult<()> {
    queue.init()
}

/// Destroys all entries in a command queue (`QueueDestroy`).
pub fn queue_destroy(queue: &mut CommandQueue) -> VlcResult<()> {
    queue.destroy()
}

/// Appends a command to the tail of the queue (`QueueEnqueue`).
pub fn queue_enqueue(queue: &mut CommandQueue, cmd: Command) -> VlcResult<()> {
    queue.enqueue(cmd)
}

/// Removes and returns the head command from the queue (`QueueDequeue`).
pub fn queue_dequeue(queue: &mut CommandQueue) -> Option<Command> {
    queue.dequeue()
}

/// Moves all commands from `source` to the tail of `sink` (`QueueTransfer`).
pub fn queue_transfer(sink: &mut CommandQueue, source: &mut CommandQueue) -> VlcResult<()> {
    sink.transfer(source)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_cmd(id: usize, name: &str, atomic: bool) -> Command {
        Command::new(
            Some(CommandDesc {
                command: name.to_string(),
                atomic,
            }),
            CommandParams {
                id,
                fourcc: VlcFourcc::from_bytes(*b"RGBA"),
                width: 320,
                height: 240,
                alpha: 255,
                visible: true,
                ..CommandParams::default()
            },
        )
    }

    #[test]
    fn test_queue_init_and_destroy() {
        let mut q = CommandQueue::new();
        assert!(q.is_empty());
        assert_eq!(queue_init(&mut q), Ok(()));

        assert_eq!(queue_enqueue(&mut q, make_cmd(1, "DataSharedMem", false)), Ok(()));
        assert_eq!(queue_enqueue(&mut q, make_cmd(2, "SetVisibility", true)), Ok(()));
        assert_eq!(q.len(), 2);

        assert_eq!(queue_destroy(&mut q), Ok(()));
        assert!(q.is_empty());
        assert_eq!(q.len(), 0);
        assert!(queue_dequeue(&mut q).is_none());

        // Re-initializing after enqueue clears prior entries cleanly.
        assert_eq!(queue_enqueue(&mut q, make_cmd(3, "GenImage", false)), Ok(()));
        assert_eq!(queue_init(&mut q), Ok(()));
        assert!(q.is_empty());
    }

    #[test]
    fn test_queue_enqueue_dequeue_fifo() {
        let mut q = CommandQueue::new();
        queue_init(&mut q).expect("init");

        assert!(queue_dequeue(&mut q).is_none());

        for id in 10..14 {
            queue_enqueue(&mut q, make_cmd(id, "SetPosition", false)).expect("enqueue");
        }

        assert_eq!(q.len(), 4);
        assert_eq!(q.front().map(|c| c.params.id), Some(10));
        assert_eq!(q.back().map(|c| c.params.id), Some(13));

        for expected_id in 10..14 {
            let cmd = queue_dequeue(&mut q).expect("expected queued command");
            assert_eq!(cmd.params.id, expected_id);
            assert_eq!(cmd.params.fourcc, VlcFourcc::from_bytes(*b"RGBA"));
        }

        assert!(q.is_empty());
        assert!(queue_dequeue(&mut q).is_none());
    }

    #[test]
    fn test_queue_transfer_states() {
        let mut sink = CommandQueue::new();
        let mut source = CommandQueue::new();

        // 1. Transferring from empty source is a no-op.
        assert_eq!(queue_transfer(&mut sink, &mut source), Ok(()));
        assert!(sink.is_empty());
        assert!(source.is_empty());

        // 2. Transferring into empty sink moves all elements in FIFO order.
        queue_enqueue(&mut source, make_cmd(1, "StartAtomic", true)).unwrap();
        queue_enqueue(&mut source, make_cmd(2, "SetAlpha", true)).unwrap();
        assert_eq!(queue_transfer(&mut sink, &mut source), Ok(()));
        assert!(source.is_empty());
        assert_eq!(sink.len(), 2);

        // 3. Transferring into non-empty sink appends source after sink tail.
        queue_enqueue(&mut source, make_cmd(3, "SetTextAlpha", false)).unwrap();
        queue_enqueue(&mut source, make_cmd(4, "EndAtomic", false)).unwrap();
        assert_eq!(queue_transfer(&mut sink, &mut source), Ok(()));
        assert!(source.is_empty());

        let ids: Vec<usize> = sink.iter().map(|c| c.params.id).collect();
        assert_eq!(ids, vec![1, 2, 3, 4]);
    }

    #[test]
    fn test_command_defaults() {
        let cmd = Command::default();
        assert!(cmd.command.is_none());
        assert_eq!(cmd.status, 0);
        assert_eq!(cmd.params.id, 0);
        assert!(!cmd.params.visible);
        assert_eq!(cmd.params.fourcc, VlcFourcc::default());
        assert_eq!(cmd.results, CommandParams::default());
    }
}
