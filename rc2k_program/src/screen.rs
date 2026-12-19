//! The game's own screens, shown by a program with its words and pictures.
//!
//! The game has screens of its own: the question that asks "are you sure?" with a yes and a no,
//! the full-screen picture that welcomes the player to a rally, the results tables, the stage
//! pages, and more. A program can show some of them with what it gives instead of the game's
//! data, by answering with the verb [`Action::ShowScreen`]. The screen looks and works as the
//! game's own does; a line in its top right corner says which mod it is from
//! ("mod: <the mod's name>"), so that a mod's screen never passes for the game's.
//!
//! The screens a program can show so far are the variants of [`GameScreen`]. The list grows
//! with the game.
//!
//! # How it works
//!
//! 1. The program answers a pick of its menu entry ([`Event::MenuPick`]), the work of a widget
//!    of its page ([`Event::PageEvent`]), the end of a car choice ([`Event::CarPicked`]), a
//!    refused race ([`Event::RaceRefused`]) or the end of another screen
//!    ([`Event::ScreenClosed`]) with [`Action::ShowScreen`] and a [`ScreenSpec`]. The race
//!    events may not answer with it.
//! 2. The game checks the [`ScreenSpec`] and reads what it names (a picture). One it cannot
//!    show stops the program, and no screen is shown
//!    ([When a handler fails](crate::event::Event#when-a-handler-fails)).
//! 3. The player sees the screen, answers it or leaves it with Esc.
//! 4. The game calls the handler of [`Event::ScreenClosed`] with a [`ScreenClosedIn`]: the
//!    spec's token and the player's [`ScreenAnswer`]. The handler answers with an [`Action`],
//!    as the handler of a pick does: nothing, a message, a page, another screen.
//! 5. Then the player is back where the verb came from: the menu or the page.
//!
//! A program that shows a screen and gave [`Handlers::screen_closed`] no function is stopped
//! when the screen is closed.
//!
//! When the game cannot show a screen now (a network game is set up, a race is being driven),
//! nothing is shown: the player reads why, the program is not called back, and it goes on.
//!
//! Nothing a screen shows or answers is part of a race: no replay holds it, and the game's
//! records are never written from it.
//!
//! # A whole example
//!
//! This program adds the entry "Reset" to the rally modes menu. Picking it asks the player
//! with the game's question screen; a yes forgets what the program kept.
//!
//! ```
//! # #[cfg(feature = "guest")] {
//! use rc2k_program::action::{Action, MessageKind};
//! use rc2k_program::guest::Failure;
//! use rc2k_program::handlers::Handlers;
//! use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place};
//! use rc2k_program::registration::InitIn;
//! use rc2k_program::screen::{GameScreen, Question, ScreenAnswer, ScreenClosedIn, ScreenSpec};
//!
//! /// This program's number for its question, told back in `screen.closed`.
//! const RESET_QUESTION: u64 = 1;
//!
//! fn init(_game: InitIn) -> Result<Handlers, Failure> {
//!     let mut handlers = Handlers::new();
//!     // "Call `rally_modes_entries` each time the rally modes menu opens."
//!     handlers.menu_entries(Place::RallyModes, rally_modes_entries);
//!     // "Call `entry_picked` when the player picks one of my entries."
//!     handlers.menu_pick(entry_picked);
//!     // "Call `screen_closed` when a game screen I showed is closed."
//!     handlers.screen_closed(screen_closed);
//!     Ok(handlers)
//! }
//!
//! /// The handler of `Event::MenuEntries`: the entry "Reset".
//! fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
//!     let mut answer = EntriesOut::new();
//!     answer.add.push(Entry::new("reset", "Reset"));
//!     Ok(answer)
//! }
//!
//! /// The handler of `Event::MenuPick`: the entry asks the question.
//! fn entry_picked(_picked: PickIn) -> Result<Action, Failure> {
//!     let mut question = Question::new("Start your season again?");
//!     question.title = "Reset".into();
//!     let spec = ScreenSpec::new(RESET_QUESTION, GameScreen::Question(question));
//!     Ok(Action::ShowScreen(Box::new(spec)))
//! }
//!
//! /// The handler of `Event::ScreenClosed`: what the player answered.
//! fn screen_closed(closed: ScreenClosedIn) -> Result<Action, Failure> {
//!     match (closed.token, closed.answer) {
//!         (RESET_QUESTION, ScreenAnswer::Yes) => {
//!             // ... forget the season here ...
//!             Ok(Action::ShowMessage {
//!                 text: "Your season starts again.".into(),
//!                 kind: MessageKind::Info,
//!             })
//!         }
//!         // No, or Esc: nothing changes.
//!         _ => Ok(Action::Nothing),
//!     }
//! }
//!
//! rc2k_program::interface_program!(init);
//! # }
//! ```
//!
//! [`Action`]: crate::action::Action
//! [`Action::ShowScreen`]: crate::action::Action::ShowScreen
//! [`Event::MenuPick`]: crate::event::Event::MenuPick
//! [`Event::PageEvent`]: crate::event::Event::PageEvent
//! [`Event::CarPicked`]: crate::event::Event::CarPicked
//! [`Event::RaceRefused`]: crate::event::Event::RaceRefused
//! [`Event::ScreenClosed`]: crate::event::Event::ScreenClosed
//! [`Handlers::screen_closed`]: crate::handlers::Handlers::screen_closed

use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::page::PictureSource;
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec::Vec;

/// What a program asks the game to show ([`Action::ShowScreen`](crate::action::Action::ShowScreen)):
/// one of the game's screens and the program's number for it. Build one with [`ScreenSpec::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ScreenSpec {
    /// A number of the program's own choice, that the game gives back unchanged in
    /// [`ScreenClosedIn::token`]: a program that shows screens for several reasons tells them
    /// apart by it.
    pub token: u64,
    /// The screen, with what it shows.
    pub screen: GameScreen,
}

impl ScreenSpec {
    /// The screen `screen`; `token` is given back in [`ScreenClosedIn::token`] when it closes.
    pub fn new(token: u64, screen: GameScreen) -> ScreenSpec {
        ScreenSpec { token, screen }
    }
}

impl ScreenSpec {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u64(self.token);
        self.screen.write(out);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<ScreenSpec> {
        Some(ScreenSpec {
            token: f.u64()?,
            screen: GameScreen::read(f)?,
        })
    }
}

/// One of the game's screens, with what the program gives it to show.
///
/// Every text may be written `text:<key>` for the words that the mod's language files give for
/// `<key>` in the player's language (a key they lack stops the program). A key may be up to
/// [`MAX_SCREEN_TEXT_KEY_CHARS`](crate::limits::MAX_SCREEN_TEXT_KEY_CHARS) characters long;
/// the words it becomes, and any words too wide for their place, are cut to fit.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum GameScreen {
    /// The game's yes or no question: the screen the game asks "are you sure?" on before the
    /// player leaves a championship. Its background is the game's, its words the program's.
    ///
    /// The answer chosen at first is no, as on the game's own question. Left and right turn it
    /// over, Enter gives it. Answers: [`ScreenAnswer::Yes`], [`ScreenAnswer::No`], or
    /// [`ScreenAnswer::Back`] when the player leaves with Esc.
    Question(Question),
    /// The game's welcome picture screen: the screen that welcomes the player to a rally with
    /// the rally's picture over the whole screen, under the game's title bar. The picture is
    /// the program's.
    ///
    /// Enter (or a click) closes it with [`ScreenAnswer::Continue`], Esc with
    /// [`ScreenAnswer::Back`]. Unlike the game's own welcome, it plays no speech and does not
    /// ask whether to leave.
    Picture(PictureScreen),
}

impl GameScreen {
    fn write(&self, out: &mut Out) {
        match self {
            GameScreen::Question(question) => {
                out.u8(0).text(&question.title).text(&question.text);
            }
            GameScreen::Picture(picture) => {
                out.u8(1).text(&picture.title);
                picture.picture.write(out);
            }
        }
    }

    fn read(f: &mut Fields<'_>) -> Option<GameScreen> {
        Some(match f.u8()? {
            0 => GameScreen::Question(Question {
                title: String::from(f.text()?),
                text: String::from(f.text()?),
            }),
            1 => GameScreen::Picture(PictureScreen {
                title: String::from(f.text()?),
                picture: PictureSource::read(f)?,
            }),
            _ => return None,
        })
    }
}

/// What the game's question screen asks ([`GameScreen::Question`]). Build one with
/// [`Question::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct Question {
    /// The screen's title, in the title bar at the top right, in capitals as the game's own
    /// titles are: 0 to [`MAX_SCREEN_TITLE_CHARS`](crate::limits::MAX_SCREEN_TITLE_CHARS)
    /// characters. Empty: no title.
    pub title: String,
    /// The question, one line in the middle of the screen: 1 to
    /// [`MAX_QUESTION_CHARS`](crate::limits::MAX_QUESTION_CHARS) characters. Words wider than
    /// the screen are cut.
    pub text: String,
}

impl Question {
    /// The question `text`, with no title. Set the fields to change the rest.
    pub fn new(text: impl Into<String>) -> Question {
        Question {
            title: String::new(),
            text: text.into(),
        }
    }
}

/// What the game's welcome picture screen shows ([`GameScreen::Picture`]). Build one with
/// [`PictureScreen::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct PictureScreen {
    /// The picture, stretched over the whole screen (800 by 600 of the game's menu pixels) and
    /// laid over the game's own background by its transparency. A picture of 800 by 600 pixels
    /// fills it as it is; the game's title bar is drawn over its top 85 rows.
    ///
    /// [`PictureSource::Own`], [`PictureSource::Slide`] and [`PictureSource::Stage`] may be
    /// shown; [`PictureSource::Car`] (a car's model, which only a page's carousel shows) is
    /// refused. A picture the game cannot read stops the program, as on a page (see
    /// [`PictureSource`]).
    pub picture: PictureSource,
    /// The screen's title, in the title bar at the top right, in capitals: 0 to
    /// [`MAX_SCREEN_TITLE_CHARS`](crate::limits::MAX_SCREEN_TITLE_CHARS) characters. Empty: no
    /// title.
    pub title: String,
}

impl PictureScreen {
    /// The picture `picture`, with no title. Set the fields to change the rest.
    pub fn new(picture: PictureSource) -> PictureScreen {
        PictureScreen {
            picture,
            title: String::new(),
        }
    }
}

/// How the player closed a screen a program showed ([`ScreenClosedIn::answer`]). Which answers
/// a screen gives is said at its variant of [`GameScreen`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub enum ScreenAnswer {
    /// The player went on (Enter, or a click) from a screen that only shows something.
    Continue = 0,
    /// The player left the screen with Esc, without answering it.
    Back = 1,
    /// The player answered yes to a question.
    Yes = 2,
    /// The player answered no to a question.
    No = 3,
}

impl ScreenAnswer {
    fn from_code(code: u8) -> Option<ScreenAnswer> {
        match code {
            0 => Some(ScreenAnswer::Continue),
            1 => Some(ScreenAnswer::Back),
            2 => Some(ScreenAnswer::Yes),
            3 => Some(ScreenAnswer::No),
            _ => None,
        }
    }
}

/// What the handler of [`Event::ScreenClosed`](crate::event::Event::ScreenClosed) is told: how a
/// screen the program showed was closed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ScreenClosedIn {
    /// The token the program wrote in its [`ScreenSpec`].
    pub token: u64,
    /// What the player did: one of the answers the screen gives.
    pub answer: ScreenAnswer,
}

impl ScreenClosedIn {
    /// The input of the end of the screen `token`, closed with `answer`. For a program's own
    /// tests, which call its handlers with inputs of their making: the game makes the ones a
    /// handler is given.
    pub fn new(token: u64, answer: ScreenAnswer) -> ScreenClosedIn {
        ScreenClosedIn { token, answer }
    }
}

impl ScreenClosedIn {
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut out = Out::new(1);
        out.u64(self.token).u8(self.answer as u8);
        let mut block = BlockWriter::new();
        block.record(tag::IN_SCREEN_CLOSED, &out.finish()?)?;
        Ok(block.finish())
    }

    #[doc(hidden)]
    pub fn parse(bytes: &[u8]) -> Option<ScreenClosedIn> {
        let block = Block::parse(bytes).ok()?;
        let mut rec = Rec::open(block.required(tag::IN_SCREEN_CLOSED).ok()?)?;
        Some(ScreenClosedIn {
            token: rec.fields.u64()?,
            answer: ScreenAnswer::from_code(rec.fields.u8()?)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples() -> [ScreenSpec; 3] {
        let mut question = Question::new("Sure?");
        question.title = "Leave".into();
        let mut picture = PictureScreen::new(PictureSource::Own("programs/a.png".into()));
        picture.title = "text:welcome".into();
        [
            ScreenSpec::new(7, GameScreen::Question(question)),
            ScreenSpec::new(u64::MAX, GameScreen::Picture(picture)),
            ScreenSpec::new(
                0,
                GameScreen::Picture(PictureScreen::new(PictureSource::Stage {
                    place: 41,
                    country: true,
                })),
            ),
        ]
    }

    #[test]
    fn a_spec_round_trips_and_a_cut_one_is_refused() {
        for spec in samples() {
            let mut out = Out::new(1);
            spec.write(&mut out);
            let bytes = out.finish().unwrap();
            assert_eq!(
                ScreenSpec::read(&mut Rec::open(&bytes).unwrap().fields),
                Some(spec.clone())
            );
            for cut in 2..bytes.len() {
                assert_eq!(
                    ScreenSpec::read(&mut Rec::open(&bytes[..cut]).unwrap().fields),
                    None,
                    "cut at {cut}"
                );
            }
        }
        // A screen of a code no screen has is no spec.
        let mut out = Out::new(1);
        out.u64(1).u8(200);
        let bytes = out.finish().unwrap();
        assert_eq!(
            ScreenSpec::read(&mut Rec::open(&bytes).unwrap().fields),
            None
        );
    }

    #[test]
    fn every_answer_round_trips_and_an_unknown_one_is_refused() {
        for answer in [
            ScreenAnswer::Continue,
            ScreenAnswer::Back,
            ScreenAnswer::Yes,
            ScreenAnswer::No,
        ] {
            let given = ScreenClosedIn::new(9, answer);
            assert_eq!(ScreenClosedIn::parse(&given.block().unwrap()), Some(given));
        }
        let mut out = Out::new(1);
        out.u64(1).u8(4);
        let mut block = BlockWriter::new();
        block
            .record(tag::IN_SCREEN_CLOSED, &out.finish().unwrap())
            .unwrap();
        assert_eq!(ScreenClosedIn::parse(&block.finish()), None);
        assert_eq!(ScreenClosedIn::parse(&[]), None);
    }
}
