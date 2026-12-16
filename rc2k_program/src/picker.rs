//! The game's own car choice screen, opened by a program as a picker (`PickCar`, `car.picked`).
//!
//! The program names the cars the screen shows, in its order, with a short note beside each (a
//! label, "taken", any words) and whether the player may take it; the screen gives back the car
//! the player chose, or none when the player left it, as the event `car.picked`.

use crate::block::{Block, BlockError, BlockWriter, Fields};
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::string::String;
use alloc::vec::Vec;

/// One car of the picker.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CarOffer {
    /// The car's id, as the interface names cars everywhere (`game:4`, `mymod:racer`).
    pub car: String,
    /// What is written beside the car (a label, "taken"): empty for nothing.
    pub note: String,
    /// Whether the player may take the car. A car that may not be taken is shown with `reason`
    /// instead of the note, and the screen does not let it be chosen.
    pub choosable: bool,
    /// Why the car may not be taken ("not allowed"): empty for the game's own words.
    pub reason: String,
}

impl CarOffer {
    /// The car `car` (the car's id), which the player may take, with nothing written beside it.
    /// Set the fields to change it.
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

/// What a program asks the car choice screen to show.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CarPicker {
    /// Echoed back in `car.picked`.
    pub token: u64,
    /// A line over the cars (empty: none).
    pub title: String,
    /// The car the screen starts on (empty: the first).
    pub start: String,
    /// The cars, in the order the screen shows them.
    pub offers: Vec<CarOffer>,
}

impl CarPicker {
    /// A car choice of these cars, in the order the screen shows them, with no line over them,
    /// starting on the first. `token` is echoed back in `car.picked`. Set the fields to change
    /// it.
    pub fn new(token: u64, offers: Vec<CarOffer>) -> CarPicker {
        CarPicker {
            token,
            title: String::new(),
            start: String::new(),
            offers,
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
        })
    }
}

/// What `car.picked` is told: the picker's token and the car chosen (`None`: the player left the
/// screen).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CarPickedIn {
    pub token: u64,
    pub car: Option<String>,
}

impl CarPickedIn {
    /// The input block of a `car.picked` call (the game's side).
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

    /// The input a `car.picked` call got, read back (a program's side).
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
