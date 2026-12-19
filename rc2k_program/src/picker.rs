//! The game's own car choice screen, opened by a program.
//!
//! This is the screen where the player chooses a car with the arrows, a picture of the car
//! turning on a ring, and the car's name on a button. A program can open it with the verb
//! [`Action::PickCar`], giving a [`CarPicker`]: the cars the screen shows, in the program's
//! order, with a short note beside each (a price, "taken", any words) and whether the player
//! may take it. The screen is the game's: the program cannot change how it looks.
//!
//! # How it works
//!
//! 1. The program answers a pick of its menu entry ([`Event::MenuPick`]), the work of a widget
//!    of its page ([`Event::PageEvent`]) or the end of another car choice ([`Event::CarPicked`])
//!    with [`Action::PickCar`]. Other events may not (the game refuses the verb and stops the
//!    program: [When a handler fails](crate::event::Event#when-a-handler-fails)).
//! 2. The game checks the [`CarPicker`] and looks every car up. A picker that breaks a rule of
//!    [`CarPicker`] or [`CarOffer`], or names a car the game does not have, stops the program,
//!    and the screen is not shown.
//! 3. The player moves through the cars. The note of the car shown is under the cars. Enter takes
//!    the car shown and closes the screen. Esc closes it without a car.
//! 4. The game calls the handler of [`Event::CarPicked`] with a [`CarPickedIn`]: the picker's
//!    token and the id of the car chosen, or `None` for Esc. The handler answers with an
//!    [`Action`], as the handler of a pick does.
//!
//! A program that opens a car choice and gave [`Handlers::car_picked`] no function is stopped.
//!
//! # A whole example
//!
//! This program adds the entry "Garage" to the rally modes menu. Picking it opens the car choice
//! with three cars: two the player can take, with a price beside them, and one that is locked.
//! The handler of the answer shows the car chosen.
//!
//! ```
//! # #[cfg(feature = "guest")] {
//! use rc2k_program::action::{Action, MessageKind};
//! use rc2k_program::guest::Failure;
//! use rc2k_program::handlers::Handlers;
//! use rc2k_program::menu::{EntriesIn, EntriesOut, Entry, PickIn, Place};
//! use rc2k_program::picker::{CarOffer, CarPickedIn, CarPicker};
//! use rc2k_program::registration::InitIn;
//!
//! /// This program's number for its car choice, told back in `car.picked`.
//! const GARAGE_CHOICE: u64 = 1;
//!
//! fn init(_game: InitIn) -> Result<Handlers, Failure> {
//!     let mut handlers = Handlers::new();
//!     // "Call `rally_modes_entries` each time the rally modes menu opens."
//!     handlers.menu_entries(Place::RallyModes, rally_modes_entries);
//!     // "Call `entry_picked` when the player picks one of my entries."
//!     handlers.menu_pick(entry_picked);
//!     // "Call `car_picked` when a car choice I opened is left."
//!     handlers.car_picked(car_picked);
//!     Ok(handlers)
//! }
//!
//! /// The handler of `Event::MenuEntries`: the entry "Garage".
//! fn rally_modes_entries(_menu: EntriesIn) -> Result<EntriesOut, Failure> {
//!     let mut answer = EntriesOut::new();
//!     answer.add.push(Entry::new("garage", "Garage"));
//!     Ok(answer)
//! }
//!
//! /// The handler of `Event::MenuPick`: the entry opens the car choice.
//! fn entry_picked(_picked: PickIn) -> Result<Action, Failure> {
//!     // Three cars of the game, by their ids. The notes are at most 18 characters.
//!     let mut cheap = CarOffer::new("game:4");
//!     cheap.note = "2000".into();
//!     let mut fast = CarOffer::new("game:7");
//!     fast.note = "9000".into();
//!     // This one cannot be taken: the player is told the reason when pressing Enter on it.
//!     let mut locked = CarOffer::new("game:9");
//!     locked.choosable = false;
//!     locked.reason = "Win a rally first".into();
//!
//!     let mut picker = CarPicker::new(GARAGE_CHOICE, vec![cheap, fast, locked]);
//!     picker.title = "Choose your car".into();
//!     // The screen starts on the second car.
//!     picker.start = "game:7".into();
//!     Ok(Action::PickCar(Box::new(picker)))
//! }
//!
//! /// The handler of `Event::CarPicked`: what the choice came to.
//! fn car_picked(picked: CarPickedIn) -> Result<Action, Failure> {
//!     match picked.car {
//!         // The id is one of the cars the program offered, and one that could be taken.
//!         Some(car) => Ok(Action::ShowMessage {
//!             text: format!("You chose the car {car}."),
//!             kind: MessageKind::Info,
//!         }),
//!         // The player left the screen with Esc.
//!         None => Ok(Action::Nothing),
//!     }
//! }
//!
//! rc2k_program::interface_program!(init);
//! # }
//! ```
//!
//! [`Action`]: crate::action::Action
//! [`Action::PickCar`]: crate::action::Action::PickCar
//! [`Event::MenuPick`]: crate::event::Event::MenuPick
//! [`Event::PageEvent`]: crate::event::Event::PageEvent
//! [`Event::CarPicked`]: crate::event::Event::CarPicked
//! [`Handlers::car_picked`]: crate::handlers::Handlers::car_picked

use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec::Vec;

/// One car of a [`CarPicker`]: which car, what is written beside it, and whether the player may
/// take it. Build one with [`CarOffer::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CarOffer {
    /// The car's id, as the game names cars ([glossary](crate::docs::glossary#id)): `game:4` is
    /// the game's car number 4, `mymod:racer` a car of the mod `mymod`. At most
    /// [`MAX_ID_BYTES`](crate::limits::MAX_ID_BYTES) bytes, of lowercase letters, digits and
    /// `_ . : / -`. A car the game does not have stops the program when the screen opens.
    /// A picker offers each car once: the same id twice refuses it.
    pub car: String,
    /// The words written under the cars while this car is the one shown, when the player may
    /// take it: 0 to [`MAX_PICKER_NOTE_CHARS`](crate::limits::MAX_PICKER_NOTE_CHARS) characters
    /// (or `text:<key>`, see [`CarPicker::title`]). Empty: nothing is written. Words that are
    /// too wide for the place are cut.
    pub note: String,
    /// Whether the player may take the car. `true`: Enter takes it and closes the screen.
    /// `false`: the car is shown, its `reason` is written in grey instead of the note, and
    /// Enter on it tells the player the reason and stays on the screen. The program is never
    /// told of a car that cannot be taken.
    pub choosable: bool,
    /// Why the car may not be taken: 0 to
    /// [`MAX_PICKER_REASON_CHARS`](crate::limits::MAX_PICKER_REASON_CHARS) characters (or
    /// `text:<key>`, see [`CarPicker::title`]). Empty: the game's own words for it. Only used
    /// when `choosable` is `false`.
    pub reason: String,
}

impl CarOffer {
    /// The car `car` (the car's id), which the player may take, with nothing written beside it.
    /// Set the fields to change the rest.
    pub fn new(car: impl Into<String>) -> CarOffer {
        CarOffer {
            car: car.into(),
            note: String::new(),
            choosable: true,
            reason: String::new(),
        }
    }
}

impl CarOffer {
    fn write(&self, out: &mut Out) {
        out.text(&self.car)
            .text(&self.note)
            .bool(self.choosable)
            .text(&self.reason);
    }

    fn read(f: &mut Fields<'_>) -> Option<CarOffer> {
        Some(CarOffer {
            car: String::from(f.text()?),
            note: String::from(f.text()?),
            choosable: f.bool()?,
            reason: String::from(f.text()?),
        })
    }
}

/// What a program asks the game's car choice screen to show ([`Action::PickCar`](crate::action::Action::PickCar)). Build one with
/// [`CarPicker::new`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CarPicker {
    /// A number of the program's own choice, that the game gives
    /// back unchanged in [`CarPickedIn::token`]: a program that opens car choices for several
    /// reasons tells them apart by it.
    pub token: u64,
    /// A line written on the right, under the screen's own title: 0 to
    /// [`MAX_PICKER_TITLE_CHARS`](crate::limits::MAX_PICKER_TITLE_CHARS) characters. Empty: none.
    /// It may be written `text:<key>` for the words that the mod's language files give for
    /// `<key>` in the player's language (a key they lack stops the program); a key may be up to
    /// [`MAX_PICKER_TEXT_KEY_CHARS`](crate::limits::MAX_PICKER_TEXT_KEY_CHARS) characters long, and the words it becomes are cut to fit the place.
    /// The same goes for the notes and the reasons of the cars.
    pub title: String,
    /// The id of the car the screen starts on. Empty: the first of `offers`. Otherwise it must
    /// be the id of one of `offers`, or the picker is refused.
    pub start: String,
    /// The cars, in the order the screen shows them: 1 to
    /// [`MAX_PICKER_CARS`](crate::limits::MAX_PICKER_CARS) of them. None, or more, refuses the
    /// picker.
    pub offers: Vec<CarOffer>,
    /// The player who chooses, 1 to [`MAX_PLAYERS`](crate::limits::MAX_PLAYERS): the screen's own
    /// title names that player ("player two chooses car"), as the game's car choice does for
    /// each player of a race of several. [`CarPicker::new`] sets 1. Another number refuses the
    /// picker.
    pub player: u8,
}

impl CarPicker {
    /// A car choice of these cars, in the order the screen shows them, with no line over them,
    /// starting on the first. `token` is given back in [`CarPickedIn::token`]. Set the fields to
    /// change the rest.
    pub fn new(token: u64, offers: Vec<CarOffer>) -> CarPicker {
        CarPicker {
            token,
            title: String::new(),
            start: String::new(),
            offers,
            player: 1,
        }
    }
}

impl CarPicker {
    #[doc(hidden)]
    pub fn write(&self, out: &mut Out) {
        out.u64(self.token)
            .text(&self.title)
            .text(&self.start)
            .count(self.offers.len());
        for offer in &self.offers {
            offer.write(out);
        }
        out.u8(self.player);
    }

    #[doc(hidden)]
    pub fn read(f: &mut Fields<'_>) -> Option<CarPicker> {
        let token = f.u64()?;
        let title = String::from(f.text()?);
        let start = String::from(f.text()?);
        let n = usize::from(f.u16()?);
        let mut offers = Vec::new();
        for _ in 0..n {
            offers.push(CarOffer::read(f)?);
        }
        Some(CarPicker {
            token,
            title,
            start,
            offers,
            player: f.u8()?,
        })
    }
}

/// What the handler of [`Event::CarPicked`](crate::event::Event::CarPicked) is told: how a car
/// choice the program opened ended.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CarPickedIn {
    /// The token the program wrote in its [`CarPicker`].
    pub token: u64,
    /// The id of the car the player chose, as the program wrote it in its [`CarOffer`]. `None`:
    /// the player left the screen with Esc and chose none. Never a car that was offered as not
    /// choosable.
    pub car: Option<String>,
}

impl CarPickedIn {
    /// The input of the end of the car choice `token`: the car chosen, or `None` when the player
    /// left. For a program's own tests, which call its handlers with inputs of their making: the
    /// game makes the ones a handler is given.
    pub fn new(token: u64, car: Option<String>) -> CarPickedIn {
        CarPickedIn { token, car }
    }
}

impl CarPickedIn {
    #[doc(hidden)]
    pub fn block(&self) -> Result<Vec<u8>, BlockError> {
        let mut block = BlockWriter::new();
        let mut out = Out::new(1);
        out.u64(self.token);
        match &self.car {
            Some(car) => out.bool(true).text(car),
            None => out.bool(false).text(""),
        };
        block.record(tag::IN_CAR_PICKED, &out.finish()?)?;
        Ok(block.finish())
    }

    #[doc(hidden)]
    pub fn parse(bytes: &[u8]) -> Option<CarPickedIn> {
        let block = Block::parse(bytes).ok()?;
        let mut rec = Rec::open(block.required(tag::IN_CAR_PICKED).ok()?)?;
        let token = rec.fields.u64()?;
        let chosen = rec.fields.bool()?;
        let car = String::from(rec.fields.text()?);
        match (chosen, car.is_empty()) {
            (true, false) => Some(CarPickedIn {
                token,
                car: Some(car),
            }),
            (false, true) => Some(CarPickedIn { token, car: None }),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn sample() -> CarPicker {
        CarPicker {
            token: 0xABCD_0000_0001,
            title: "Cars".into(),
            start: "game:3".into(),
            offers: vec![
                CarOffer {
                    car: "game:3".into(),
                    note: "taken".into(),
                    choosable: true,
                    reason: String::new(),
                },
                CarOffer {
                    car: "pack:racer".into(),
                    note: "9000".into(),
                    choosable: false,
                    reason: "not allowed".into(),
                },
            ],
            player: 2,
        }
    }

    #[test]
    fn a_picker_round_trips_and_a_cut_one_is_refused() {
        let mut out = Out::new(1);
        sample().write(&mut out);
        let bytes = out.finish().unwrap();
        assert_eq!(
            CarPicker::read(&mut Rec::open(&bytes).unwrap().fields),
            Some(sample())
        );
        for cut in 2..bytes.len() {
            assert_eq!(
                CarPicker::read(&mut Rec::open(&bytes[..cut]).unwrap().fields),
                None,
                "cut at {cut}"
            );
        }
    }

    #[test]
    fn the_answer_to_a_pick_round_trips_and_says_none_only_one_way() {
        for car in [Some(String::from("game:5")), None] {
            let given = CarPickedIn { token: 7, car };
            assert_eq!(CarPickedIn::parse(&given.block().unwrap()), Some(given));
        }
        // A chosen car with no id, and an id with no choice, are not answers.
        let mut out = Out::new(1);
        out.u64(1).bool(true).text("");
        let mut block = BlockWriter::new();
        block
            .record(tag::IN_CAR_PICKED, &out.finish().unwrap())
            .unwrap();
        assert_eq!(CarPickedIn::parse(&block.finish()), None);
        assert_eq!(CarPickedIn::parse(&[]), None);
    }
}
