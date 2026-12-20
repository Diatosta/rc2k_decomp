//! The screens that draw one string: the leave question, string 0x1FD, the arcade stage's
//! title and the no-controller note.

use crate::screens::screen::{Drawn, Screen};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    Question,
    Value,
}

/// These screens keep nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {}

/// A string and where it goes.
#[derive(Clone, Copy, Debug)]
pub struct Note {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub font: Font,
}

/// The "leave?" question.
pub const LEAVE_QUESTION: Note = Note {
    id: 0x537,
    x: 0x197,
    y: 0x122,
    font: Font::Question,
};
/// The note of the car specifications screen that nothing reaches (`draw_note_1fd`).
pub const UNUSED_SPECS_NOTE: Note = Note {
    id: 0x1FD,
    x: 0x19A,
    y: 0x118,
    font: Font::Question,
};
/// The arcade's after-stage screen's title.
pub const ARCADE_STAGE_TITLE: Note = Note {
    id: 0x1FC,
    x: 0x19A,
    y: 0x118,
    font: Font::Question,
};
/// The controller page's "none".
pub const NO_CONTROLLER: Note = Note {
    id: 0x56D,
    x: 0x1BC,
    y: 0xD5,
    font: Font::Value,
};

/// The words of a program's banner as the arcade's title draws them: its line, and under it the
/// second when there is one (the font starts a new line at the line break, as in the game's own
/// two-line string).
pub fn banner_lines(first: &[u8], second: Option<&[u8]>) -> Vec<u8> {
    let mut words = first.to_vec();
    if let Some(second) = second {
        words.push(crate::strings::text::NEW_LINE);
        words.extend_from_slice(second);
    }
    words
}

/// Draws the note: the game's string, or a program's own words (the game's bytes, no NUL) in
/// its place, as the arcade's banner shows them.
pub fn note<S: Screen<Font = Font, Work = Work>>(
    s: &mut S,
    n: &Note,
    own: Option<&[u8]>,
) -> Result<Drawn, S::Error> {
    match own {
        None => s.string(n.font, n.id, n.x, n.y),
        Some(words) => s.line(n.font, words, n.x, n.y),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_banner_of_two_lines_breaks_where_the_game_breaks_its_own() {
        assert_eq!(banner_lines(b"Lost", None), b"Lost");
        assert_eq!(
            banner_lines(b"Lost", Some(b"Next time")),
            b"Lost\nNext time"
        );
    }
}
