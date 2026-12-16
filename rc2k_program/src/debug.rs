//! The debug window's section of a mod (debug builds): what the program is told (the course, as
//! `course::CourseIn`) and what it answers: a title, buttons that ask the host to put the first
//! player's car on a checkpoint, and marks on the Teleport tab's plan. The host checks every
//! number, and a car put on the line makes the race a teleported one, which does not count.

use crate::block::{Block, BlockError, BlockWriter};
use crate::limits::{
    MAX_DEBUG_BUTTONS, MAX_DEBUG_LABEL_BYTES, MAX_DEBUG_MARKS, MAX_DEBUG_TITLE_BYTES,
};
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec::Vec;

/// A button that asks for the car to be put on a checkpoint.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct DebugButton {
    pub label: String,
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

/// A mark on the plan at a checkpoint, in a colour (red, green, blue, alpha).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct DebugMark {
    pub label: String,
    pub checkpoint: u32,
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

/// The section.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct DebugSection {
    pub title: String,
    pub buttons: Vec<DebugButton>,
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
    /// The reply block. Refused: past a limit.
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
            (!t.is_empty() && t.len() <= most && !t.chars().any(char::is_control))
                .then(|| String::from(t))
        };
        let mut section = DebugSection::default();
        let title = block
            .optional(tag::OUT_DEBUG_TITLE)
            .map_err(|_| "has two titles")?;
        if let Some(data) = title {
            let mut rec = Rec::open(data).ok_or("has a title that does not read")?;
            section.title = text(&mut rec.fields, MAX_DEBUG_TITLE_BYTES)
                .filter(|_| rec.ends(1))
                .ok_or("has a title that is empty, too long or not plain text")?;
        }
        for data in block.all(tag::OUT_DEBUG_BUTTON) {
            if section.buttons.len() == MAX_DEBUG_BUTTONS {
                return Err("has more buttons than the debug window takes");
            }
            let mut rec = Rec::open(data).ok_or("has a button that does not read")?;
            let button = text(&mut rec.fields, MAX_DEBUG_LABEL_BYTES)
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
            let mark = text(f, MAX_DEBUG_LABEL_BYTES).and_then(|label| {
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

    #[test]
    fn labels_counts_and_cut_records_are_refused() {
        let long = "x".repeat(MAX_DEBUG_LABEL_BYTES + 1);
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
