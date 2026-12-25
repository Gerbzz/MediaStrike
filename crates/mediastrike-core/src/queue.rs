use std::path::{Path, PathBuf};

pub const MAX_QUEUE_ITEMS: usize = 1_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RepeatMode {
    #[default]
    Off,
    All,
    One,
}

impl RepeatMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Repeat off",
            Self::All => "Repeat all",
            Self::One => "Repeat one",
        }
    }

    pub fn as_key(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::All => "all",
            Self::One => "one",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key {
            "all" => Self::All,
            "one" => Self::One,
            _ => Self::Off,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct MediaQueue {
    items: Vec<PathBuf>,
    current: Option<usize>,
    repeat: RepeatMode,
}

impl MediaQueue {
    pub fn items(&self) -> &[PathBuf] {
        &self.items
    }

    pub fn current(&self) -> Option<usize> {
        self.current
    }

    pub fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    pub fn set_repeat(&mut self, repeat: RepeatMode) {
        self.repeat = repeat;
    }

    pub fn cycle_repeat(&mut self) {
        self.repeat = self.repeat.next();
    }

    /// Returns the first newly enqueued index. Duplicate paths remain separate playlist entries.
    pub fn enqueue(&mut self, paths: impl IntoIterator<Item = PathBuf>) -> Option<usize> {
        let first = self.items.len();
        self.items
            .extend(paths.into_iter().take(MAX_QUEUE_ITEMS - first));
        (self.items.len() > first).then_some(first)
    }

    pub fn path(&self, index: usize) -> Option<&Path> {
        self.items.get(index).map(PathBuf::as_path)
    }

    /// Commit selection only after the player successfully opens the target.
    pub fn select(&mut self, index: usize) -> bool {
        if index >= self.items.len() {
            return false;
        }
        self.current = Some(index);
        true
    }

    pub fn next_index(&self) -> Option<usize> {
        match self.current {
            None if !self.items.is_empty() => Some(0),
            Some(index) if index + 1 < self.items.len() => Some(index + 1),
            Some(_) if self.repeat == RepeatMode::All => Some(0),
            _ => None,
        }
    }

    pub fn previous_index(&self) -> Option<usize> {
        match self.current {
            Some(index) if index > 0 => Some(index - 1),
            Some(0) if self.repeat == RepeatMode::All && !self.items.is_empty() => {
                Some(self.items.len() - 1)
            }
            _ => None,
        }
    }

    pub fn finished_index(&self) -> Option<usize> {
        if self.repeat == RepeatMode::One {
            self.current
        } else {
            self.next_index()
        }
    }

    /// Removes the entry at `index` and adjusts `current` cleanly.
    pub fn remove(&mut self, index: usize) -> Option<PathBuf> {
        if index >= self.items.len() {
            return None;
        }
        let removed = self.items.remove(index);
        self.current = match self.current {
            Some(_) if self.items.is_empty() => None,
            Some(curr) if index < curr => Some(curr - 1),
            Some(curr) if index == curr => {
                if curr < self.items.len() {
                    Some(curr)
                } else {
                    Some(self.items.len() - 1)
                }
            }
            other => other,
        };
        Some(removed)
    }

    /// Reorders an entry from `from` to `to`, keeping `current` pointing at the same item.
    pub fn move_item(&mut self, from: usize, to: usize) -> bool {
        if from >= self.items.len() || to >= self.items.len() {
            return false;
        }
        if from == to {
            return true;
        }
        let item = self.items.remove(from);
        self.items.insert(to, item);
        if let Some(curr) = self.current {
            self.current = Some(if curr == from {
                to
            } else if from < curr && curr <= to {
                curr - 1
            } else if to <= curr && curr < from {
                curr + 1
            } else {
                curr
            });
        }
        true
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.current = None;
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_QUEUE_ITEMS, MediaQueue, RepeatMode};
    use std::path::PathBuf;

    fn files(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn keeps_selection_until_a_new_file_is_opened() {
        let mut queue = MediaQueue::default();
        assert_eq!(queue.enqueue(files(&["a.mp4", "b.mp4"])), Some(0));
        assert_eq!(queue.current(), None);
        assert_eq!(queue.next_index(), Some(0));
        assert!(!queue.select(4));
        assert_eq!(queue.current(), None);
        assert!(queue.select(0));
        assert_eq!(queue.next_index(), Some(1));
        assert_eq!(queue.previous_index(), None);
        assert!(queue.select(1));
        assert_eq!(queue.next_index(), None);
        assert_eq!(queue.previous_index(), Some(0));
    }

    #[test]
    fn repeat_modes_distinguish_manual_skip_from_end_of_stream() {
        let mut queue = MediaQueue::default();
        queue.enqueue(files(&["a.mp4", "b.mp4"]));
        queue.select(1);
        assert_eq!(queue.finished_index(), None);
        queue.cycle_repeat();
        assert_eq!(queue.repeat(), RepeatMode::All);
        assert_eq!(queue.next_index(), Some(0));
        assert_eq!(queue.finished_index(), Some(0));
        queue.cycle_repeat();
        assert_eq!(queue.repeat(), RepeatMode::One);
        assert_eq!(queue.next_index(), None);
        assert_eq!(queue.finished_index(), Some(1));
        queue.cycle_repeat();
        assert_eq!(queue.repeat(), RepeatMode::Off);
    }

    #[test]
    fn bounds_the_session_queue() {
        let mut queue = MediaQueue::default();
        assert_eq!(
            queue.enqueue((0..=MAX_QUEUE_ITEMS).map(|i| i.to_string().into())),
            Some(0)
        );
        assert_eq!(queue.items().len(), MAX_QUEUE_ITEMS);
        assert_eq!(queue.enqueue(files(&["extra.mp4"])), None);
    }

    #[test]
    fn remove_and_reorder_preserve_active_selection() {
        let mut queue = MediaQueue::default();
        queue.enqueue(files(&["a.mp4", "b.mp4", "c.mp4"]));
        queue.select(1);
        assert!(queue.move_item(0, 2));
        assert_eq!(queue.current(), Some(0));
        assert_eq!(queue.path(0), Some(PathBuf::from("b.mp4").as_path()));
        assert_eq!(queue.remove(1), Some(PathBuf::from("c.mp4")));
        assert_eq!(queue.current(), Some(0));
        queue.clear();
        assert!(queue.items().is_empty());
        assert_eq!(queue.current(), None);
    }
}
