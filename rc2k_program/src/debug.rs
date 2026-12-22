//! A mod's section of the game's debug window: buttons that put the car at places of the
//! course, and marks on the window's plan of the course.
//!
//! The debug window is a tool of the game's debug builds, for the mod's author. While its
//! Teleport tab is shown in a race on a course that the mod builds, the game asks the mod's
//! program for its section ([`Event::DebugSection`](crate::event::Event::DebugSection)): the
//! handler is given the course ([`CourseIn`](crate::course::CourseIn)) and answers a
//! [`DebugSection`]. The game keeps the answer for the race.
//!
//! A button or a mark names a **checkpoint** of the course by its number, from 0. One at a
//! checkpoint the race does not have is left out, and the game's log says so. A race in which
//! the car was put somewhere by a button does not count: its time enters no records.
//!
//! ```
//! use rc2k_program::debug::{DebugButton, DebugMark, DebugSection};
//!
//! let mut section = DebugSection::new("Joins");
//! // A button "Join 1" that puts the first player's car on checkpoint 12.
//! section.buttons.push(DebugButton::new("Join 1", 12));
//! // A red mark there on the plan.
//! section.marks.push(DebugMark::new("Join 1", 12, [255, 0, 0, 255]));
//! ```

use crate::block::{Block, BlockError, BlockWriter};
use crate::limits::{
    MAX_DEBUG_BUTTONS, MAX_DEBUG_LABEL_CHARS, MAX_DEBUG_MARKS, MAX_DEBUG_TITLE_CHARS,
};
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec::Vec;

/// A button of a mod's section of the debug window ([`DebugSection::buttons`]): when it is
/// pressed, the game puts the first player's car on a checkpoint of the course.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct DebugButton {
    /// The words on the button: 1 to
    /// [`MAX_DEBUG_LABEL_CHARS`] characters, no control characters.
    pub label: String,
    /// The checkpoint the car is put on, by its number from 0.
    pub checkpoint: u32,
}

impl DebugButton {
    /// A button with the words `label` that puts the car on `checkpoint`.
    pub fn new(label: impl Into<String>, checkpoint: u32) -> DebugButton {
        DebugButton {
            label: label.into(),
            checkpoint,
        }
    }
}

/// A mark of a mod's section of the debug window ([`DebugSection::marks`]): a coloured mark
/// with a label on the Teleport tab's plan of the course, at a checkpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct DebugMark {
    /// The words beside the mark: 1 to
    /// [`MAX_DEBUG_LABEL_CHARS`] characters, no control characters.
    pub label: String,
    /// The checkpoint the mark is at, by its number from 0.
    pub checkpoint: u32,
    /// The mark's colour: red, green, blue and alpha, each 0 to 255 (alpha 255 is opaque).
    pub color: [u8; 4],
}

impl DebugMark {
    /// A mark with the words `label` at `checkpoint`, in `color` (red, green, blue, alpha).
    pub fn new(label: impl Into<String>, checkpoint: u32, color: [u8; 4]) -> DebugMark {
        DebugMark {
            label: label.into(),
            checkpoint,
            color,
        }
    }
}

/// A mod's section of the debug window: the answer to
/// [`Event::DebugSection`](crate::event::Event::DebugSection).
///
/// The game refuses an answer past one of the limits below, and stops the program
/// ([When a handler fails](crate::event::Event#when-a-handler-fails)).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct DebugSection {
    /// The section's title: 1 to [`MAX_DEBUG_TITLE_CHARS`] characters, no control characters. An
    /// empty title is refused: make the section with [`DebugSection::new`].
    pub title: String,
    /// The section's buttons, in the order they are shown: at most [`MAX_DEBUG_BUTTONS`].
    pub buttons: Vec<DebugButton>,
    /// The marks on the plan: at most [`MAX_DEBUG_MARKS`].
    pub marks: Vec<DebugMark>,
}

impl DebugSection {
    /// A section with the title `title` and no button or mark yet: push them to `buttons` and
    /// `marks`.
    pub fn new(title: impl Into<String>) -> DebugSection {
        DebugSection {
            title: title.into(),
            buttons: Vec::new(),
            marks: Vec::new(),
        }
    }
}

impl DebugSection {
    /// The section as the bytes the game reads. A handler given to
    /// [`Handlers`](crate::handlers::Handlers) returns the `DebugSection` itself and has no
    /// need of this. `Err`: more buttons or marks than the limits, or a text longer than a
    /// block's text may be (65 535 bytes).
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        if self.buttons.len() > MAX_DEBUG_BUTTONS || self.marks.len() > MAX_DEBUG_MARKS {
            return Err(BlockError::TooLong);
        }
        let mut block = BlockWriter::new();
        let mut title = Out::new(1);
        title.text(&self.title);
        block.record(tag::OUT_DEBUG_TITLE, &title.finish()?)?;
        for button in &self.buttons {
            let mut out = Out::new(1);
            out.text(&button.label).u32(button.checkpoint);
            block.record(tag::OUT_DEBUG_BUTTON, &out.finish()?)?;
        }
        for mark in &self.marks {
            let mut out = Out::new(1);
            out.text(&mark.label).u32(mark.checkpoint);
            for c in mark.color {
                out.u8(c);
            }
            block.record(tag::OUT_DEBUG_MARK, &out.finish()?)?;
        }
        Ok(block.finish())
    }

    /// The section a reply block holds, with the limits and the text checked (the game's side).
    /// Refused: a record that does not read, a count or a length past its limit, a text that is
    /// empty, long or has a control character, two titles.
    #[doc(hidden)]
    pub fn read(block: &Block<'_>) -> Result<DebugSection, &'static str> {
        let text = |f: &mut crate::block::Fields<'_>, most: usize| -> Option<String> {
            let t = f.text()?;
            (!t.is_empty() && t.chars().count() <= most && !t.chars().any(char::is_control))
                .then(|| String::from(t))
        };
        let mut section = DebugSection::default();
        let title = block
            .optional(tag::OUT_DEBUG_TITLE)
            .map_err(|_| "has two titles")?;
        if let Some(data) = title {
            let mut rec = Rec::open(data).ok_or("has a title that does not read")?;
            section.title = text(&mut rec.fields, MAX_DEBUG_TITLE_CHARS)
                .filter(|_| rec.ends(1))
                .ok_or("has a title that is empty, too long or not plain text")?;
        }
        for data in block.all(tag::OUT_DEBUG_BUTTON) {
            if section.buttons.len() == MAX_DEBUG_BUTTONS {
                return Err("has more buttons than the debug window takes");
            }
            let mut rec = Rec::open(data).ok_or("has a button that does not read")?;
            let button = text(&mut rec.fields, MAX_DEBUG_LABEL_CHARS)
                .zip(rec.fields.u32())
                .filter(|_| rec.ends(1))
                .ok_or("has a button with a label that is empty, too long or not plain text")?;
            section.buttons.push(DebugButton {
                label: button.0,
                checkpoint: button.1,
            });
        }
        for data in block.all(tag::OUT_DEBUG_MARK) {
            if section.marks.len() == MAX_DEBUG_MARKS {
                return Err("has more marks than the debug window takes");
            }
            let mut rec = Rec::open(data).ok_or("has a mark that does not read")?;
            let f = &mut rec.fields;
            let mark = text(f, MAX_DEBUG_LABEL_CHARS).and_then(|label| {
                Some(DebugMark {
                    label,
                    checkpoint: f.u32()?,
                    color: [f.u8()?, f.u8()?, f.u8()?, f.u8()?],
                })
            });
            let mark = mark
                .filter(|_| rec.ends(1))
                .ok_or("has a mark with a label that is empty, too long or not plain text")?;
            section.marks.push(mark);
        }
        Ok(section)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> DebugSection {
        DebugSection {
            title: "Joins".into(),
            buttons: alloc::vec![DebugButton {
                label: "Join 1-2".into(),
                checkpoint: 40
            }],
            marks: alloc::vec![DebugMark {
                label: "1-2".into(),
                checkpoint: 40,
                color: [255, 200, 0, 255]
            }],
        }
    }

    #[test]
    fn a_section_round_trips() {
        let bytes = sample().block().unwrap();
        assert_eq!(
            DebugSection::read(&Block::parse(&bytes).unwrap()),
            Ok(sample())
        );
    }

    /// A label's room is counted in characters: one with accents has as much as one without.
    #[test]
    fn a_label_of_the_most_characters_is_taken_whatever_its_bytes() {
        let accented = DebugSection {
            title: "\u{e9}".repeat(MAX_DEBUG_TITLE_CHARS),
            buttons: alloc::vec![DebugButton {
                label: "\u{e7}".repeat(MAX_DEBUG_LABEL_CHARS),
                checkpoint: 1
            }],
            ..sample()
        };
        let bytes = accented.block().unwrap();
        assert_eq!(
            DebugSection::read(&Block::parse(&bytes).unwrap()),
            Ok(accented)
        );
    }

    #[test]
    fn labels_counts_and_cut_records_are_refused() {
        let long = "x".repeat(MAX_DEBUG_LABEL_CHARS + 1);
        for bad in [
            DebugSection {
                buttons: alloc::vec![DebugButton {
                    label: String::new(),
                    checkpoint: 1
                }],
                ..sample()
            },
            DebugSection {
                marks: alloc::vec![DebugMark {
                    label: long,
                    checkpoint: 1,
                    color: [0; 4]
                }],
                ..sample()
            },
            DebugSection {
                title: "a\nb".into(),
                ..sample()
            },
        ] {
            let bytes = bad.block().unwrap();
            assert!(DebugSection::read(&Block::parse(&bytes).unwrap()).is_err());
        }
        let many = DebugSection {
            buttons: alloc::vec![sample().buttons[0].clone(); MAX_DEBUG_BUTTONS + 1],
            ..sample()
        };
        assert!(many.block().is_err());
        let mut cut = BlockWriter::new();
        cut.record(tag::OUT_DEBUG_BUTTON, &[1, 0, 2, 0, b'a'])
            .unwrap();
        assert!(DebugSection::read(&Block::parse(&cut.finish()).unwrap()).is_err());
    }
}
