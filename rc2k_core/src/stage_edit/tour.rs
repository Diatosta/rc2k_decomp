//! The editors' first-run tour: three small notes, shown one at a time the first time an editor opens
//! (fly the camera, pick a face, save), each pointing at the real control. The player goes on, closes
//! the note for now (it comes back the next time an editor opens) or asks not to see the tour again
//! (kept in the editor's interface settings). Help brings the tour back on request.
//!
//! This module holds the state and the words; the editor draws the notes beside the controls
//! (`editor::tour`).

/// A step of the tour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Fly,
    Pick,
    Save,
}

impl Step {
    /// The steps in the order they are shown.
    pub const ALL: [Step; 3] = [Step::Fly, Step::Pick, Step::Save];

    /// The step's place in the tour, from 0.
    pub fn index(self) -> usize {
        match self {
            Step::Fly => 0,
            Step::Pick => 1,
            Step::Save => 2,
        }
    }

    /// The note's title, with its place: "Fly (1 of 3)".
    pub fn title(self) -> String {
        let name = match self {
            Step::Fly => "Fly",
            Step::Pick => "Pick",
            Step::Save => "Save",
        };
        format!("{name} ({} of {})", self.index() + 1, Self::ALL.len())
    }

    /// What the note says.
    pub fn text(self) -> &'static str {
        match self {
            Step::Fly => {
                "Hold the right mouse button and move the mouse to look round. W A S D fly, E and Q go up and down. The wheel moves along the view; keypad 7 looks from above (5 switches to orthographic)."
            }
            Step::Pick => {
                "Click a face to see it and change it in the Item panel. Shift+click adds to the selection, a drag draws a box. Tab switches between faces and corners. G moves what is picked; a right click opens a menu of what can be done to it (the arrows and Enter work it too)."
            }
            Step::Save => {
                "Save puts your edits into the mod named at the foot of the shelf (Ctrl+S does the same). Nothing is written to the game's own files."
            }
        }
    }

    /// The step after this one, `None` at the last.
    pub fn next(self) -> Option<Step> {
        Self::ALL.get(self.index() + 1).copied()
    }
}

/// What the player did with a note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Go on to the next note (the last one's button is "Done").
    Next,
    /// Close the note and the rest of the tour for now.
    Close,
    /// Do not show the tour again.
    NeverAgain,
}

/// The tour as it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tour {
    /// The note shown, if any.
    shown: Option<Step>,
}

/// What the editor does after an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing is kept.
    Nothing,
    /// The tour is seen: the settings keep that it need not show again.
    Seen,
}

impl Tour {
    /// The tour of an editor just opened: it starts unless the settings say it was seen.
    pub fn opened(seen: bool) -> Self {
        Self {
            shown: (!seen).then_some(Step::Fly),
        }
    }

    /// The note shown.
    pub fn step(&self) -> Option<Step> {
        self.shown
    }

    /// The tour asked for again (Help's button): from the first note.
    pub fn restart(&mut self) {
        self.shown = Some(Step::Fly);
    }

    /// An answer to the note shown, and what is to be kept.
    pub fn answer(&mut self, answer: Answer) -> Outcome {
        let Some(step) = self.shown else {
            return Outcome::Nothing;
        };
        match answer {
            Answer::Next => match step.next() {
                Some(next) => {
                    self.shown = Some(next);
                    Outcome::Nothing
                }
                None => {
                    self.shown = None;
                    Outcome::Seen
                }
            },
            Answer::Close => {
                self.shown = None;
                Outcome::Nothing
            }
            Answer::NeverAgain => {
                self.shown = None;
                Outcome::Seen
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tour_starts_unless_it_was_seen() {
        assert_eq!(Tour::opened(false).step(), Some(Step::Fly));
        assert_eq!(Tour::opened(true).step(), None);
    }

    #[test]
    fn next_goes_through_the_three_notes_and_the_last_marks_it_seen() {
        let mut tour = Tour::opened(false);
        assert_eq!(tour.answer(Answer::Next), Outcome::Nothing);
        assert_eq!(tour.step(), Some(Step::Pick));
        assert_eq!(tour.answer(Answer::Next), Outcome::Nothing);
        assert_eq!(tour.step(), Some(Step::Save));
        assert_eq!(tour.answer(Answer::Next), Outcome::Seen);
        assert_eq!(tour.step(), None);
        // Nothing shown, nothing to answer.
        assert_eq!(tour.answer(Answer::Next), Outcome::Nothing);
        assert_eq!(tour.answer(Answer::NeverAgain), Outcome::Nothing);
    }

    #[test]
    fn closing_is_for_now_and_never_again_is_kept() {
        let mut tour = Tour::opened(false);
        assert_eq!(tour.answer(Answer::Close), Outcome::Nothing);
        assert_eq!(tour.step(), None);
        // The next opening shows it again (the setting was not changed).
        assert_eq!(Tour::opened(false).step(), Some(Step::Fly));
        let mut tour = Tour::opened(false);
        tour.answer(Answer::Next);
        assert_eq!(tour.answer(Answer::NeverAgain), Outcome::Seen);
        assert_eq!(tour.step(), None);
    }

    #[test]
    fn help_brings_the_tour_back_from_the_first_note() {
        let mut tour = Tour::opened(true);
        tour.restart();
        assert_eq!(tour.step(), Some(Step::Fly));
        tour.answer(Answer::Next);
        tour.restart();
        assert_eq!(tour.step(), Some(Step::Fly));
    }

    #[test]
    fn every_note_has_words_and_a_place_in_the_count() {
        for (n, step) in Step::ALL.into_iter().enumerate() {
            assert_eq!(step.index(), n);
            assert!(step.title().ends_with("of 3)"), "{}", step.title());
            assert!(step.text().len() > 40);
        }
        assert_eq!(Step::Save.next(), None);
    }
}
