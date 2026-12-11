//! The editor's history of what it said: the last messages of the status line, each with the time
//! it was said at and whether it was a refusal.

use super::trouble::Where;
use std::collections::VecDeque;

/// How many messages are kept.
pub const KEPT: usize = 60;

/// One message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The time of day it was said at: hour, minute, second.
    pub clock: [u8; 3],
    pub text: String,
    /// An attempt that did not happen.
    pub refused: bool,
    /// The place on a road line a refusal is about, to show again from the history.
    pub place: Option<Where>,
}

impl Entry {
    /// The time as "hh:mm:ss".
    pub fn time(&self) -> String {
        format!(
            "{:02}:{:02}:{:02}",
            self.clock[0], self.clock[1], self.clock[2]
        )
    }
}

/// The last messages, oldest first.
#[derive(Debug, Default)]
pub struct MessageLog {
    entries: VecDeque<Entry>,
    /// The status line's text as `track` last saw it.
    seen: String,
}

impl MessageLog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Keeps `text` as a message of its own.
    pub fn push(&mut self, clock: [u8; 3], text: &str, refused: bool) {
        self.push_at(clock, text, refused, None);
    }

    /// Keeps `text` as a message of its own, with the place it is about.
    pub fn push_at(&mut self, clock: [u8; 3], text: &str, refused: bool, place: Option<Where>) {
        if text.is_empty() {
            return;
        }
        if self.entries.len() == KEPT {
            self.entries.pop_front();
        }
        self.entries.push_back(Entry {
            clock,
            text: text.to_owned(),
            refused,
            place,
        });
    }

    /// Keeps the status line's text when it is a new one (so that every place that sets the line
    /// is heard without telling the log). A refusal is pushed by its own call and met here as seen.
    pub fn track(&mut self, clock: [u8; 3], line: &str) {
        if line == self.seen {
            return;
        }
        line.clone_into(&mut self.seen);
        if self.entries.back().is_some_and(|last| last.text == line) {
            return;
        }
        self.push(clock, line, false);
    }

    /// Marks a text as the status line's, already kept.
    pub fn saw(&mut self, line: &str) {
        line.clone_into(&mut self.seen);
    }

    /// The messages, newest first.
    pub fn newest_first(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().rev()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// All the messages as text, oldest first, a line each (for a bug report).
    pub fn as_text(&self) -> String {
        self.entries
            .iter()
            .map(|e| {
                format!(
                    "{} {}{}\n",
                    e.time(),
                    if e.refused { "(refused) " } else { "" },
                    e.text
                )
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_changed_line_is_kept_once() {
        let mut log = MessageLog::new();
        log.track([1, 2, 3], "one");
        log.track([1, 2, 4], "one");
        log.track([1, 2, 5], "two");
        assert_eq!(log.len(), 2);
        assert_eq!(log.newest_first().next().unwrap().text, "two");
    }

    #[test]
    fn a_pushed_refusal_is_not_kept_again_by_track() {
        let mut log = MessageLog::new();
        log.push([0, 0, 1], "no", true);
        log.saw("no");
        log.track([0, 0, 2], "no");
        assert_eq!(log.len(), 1);
        assert!(log.newest_first().next().unwrap().refused);
    }

    #[test]
    fn a_refusal_keeps_its_place_in_the_history() {
        let mut log = MessageLog::new();
        let place = Where::along(&[0.0, 50.0], 20.0, [1.0, 2.0]).on(3);
        log.push_at([0, 0, 1], "bent", true, Some(place));
        log.push([0, 0, 2], "plain", true);
        let kept: Vec<_> = log.newest_first().map(|e| e.place).collect();
        assert_eq!(kept, vec![None, Some(place)]);
    }

    #[test]
    fn the_oldest_go_first() {
        let mut log = MessageLog::new();
        for n in 0..KEPT + 5 {
            log.push([0, 0, 0], &n.to_string(), false);
        }
        assert_eq!(log.len(), KEPT);
        assert!(log.as_text().starts_with("00:00:00 5\n"));
    }

    #[test]
    fn empty_text_is_not_kept() {
        let mut log = MessageLog::new();
        log.track([0, 0, 0], "");
        assert!(log.is_empty());
    }
}
