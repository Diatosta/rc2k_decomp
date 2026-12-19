//! The course of a race as a HUD piece ([`HudInput::Course`](crate::hud::HudInput::Course)) and
//! the debug section ([`Event::DebugSection`](crate::event::Event::DebugSection)) are told it: the
//! places the course times, in order, with how far along the course each lies, and for each car
//! how far along it is and what it made of each place it crossed.
//!
//! The places are those of a course a program built that names its timed places
//! ([`Parts::timed`](crate::built::Parts::timed)). On any other course (a stage of the game, a
//! built course with no such list) [`CourseIn`] is empty.

use crate::block::{BlockError, BlockWriter, Fields, Record};
use crate::limits::MAX_COURSE_PLACES;
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::vec::Vec;

/// [`CoursePlace::role`] of a stage's start line.
pub const ROLE_START: u8 = 1;
/// [`CoursePlace::role`] of a split.
pub const ROLE_SPLIT: u8 = 2;
/// [`CoursePlace::role`] of a stage's finish line.
pub const ROLE_FINISH: u8 = 3;

/// A place the course times: a stage's start line, a split or a stage's finish line.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CoursePlace {
    /// The stage of the course the place belongs to, as the course's builder numbered it
    /// ([`TimedPlace::stage`](crate::built::TimedPlace::stage)).
    pub stage: u32,
    /// What the place is: [`ROLE_START`], [`ROLE_SPLIT`] or [`ROLE_FINISH`].
    pub role: u8,
    /// The checkpoint the place is at, counted along the road from 0.
    pub checkpoint: u32,
    /// How far along the course the place lies, in metres from the first place.
    pub metres: f32,
}

/// A car's way along the course.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CarCourse {
    /// The car's slot, as [`CarState::slot`](crate::hud::CarState::slot).
    pub slot: u8,
    /// How far along the course the car is, in metres from the first place (0 before it).
    pub along: f32,
    /// What the car made at each place it crossed after the first, in order, at most
    /// [`MAX_COURSE_PLACES`]: its place in the field (in the arcade) or among the rivals or the
    /// kept times (otherwise), as the game colours its split times.
    pub figures: Vec<u32>,
}

/// The course as a call is told it. Empty on a course that does not name its timed places.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CourseIn {
    /// The places the course times, in the order they are driven, at most [`MAX_COURSE_PLACES`].
    pub places: Vec<CoursePlace>,
    /// The cars of the race, as the call's [`HudFrameIn::cars`](crate::hud::HudFrameIn::cars);
    /// none for the debug section.
    pub cars: Vec<CarCourse>,
}

impl CourseIn {
    /// Adds the records. Refused: more places or crossings than the limits.
    #[doc(hidden)]
    pub fn write(&self, block: &mut BlockWriter, most_cars: usize) -> Result<(), BlockError> {
        if self.places.len() > MAX_COURSE_PLACES || self.cars.len() > most_cars {
            return Err(BlockError::TooLong);
        }
        if !self.places.is_empty() {
            let mut out = Out::new(1);
            out.count(self.places.len());
            for place in &self.places {
                out.u32(place.stage)
                    .u8(place.role)
                    .u32(place.checkpoint)
                    .f32(place.metres);
            }
            block.record(tag::IN_COURSE_PLACES, &out.finish()?)?;
        }
        for car in &self.cars {
            if car.figures.len() > MAX_COURSE_PLACES {
                return Err(BlockError::TooLong);
            }
            let mut out = Out::new(1);
            out.u8(car.slot).f32(car.along).count(car.figures.len());
            for &figure in &car.figures {
                out.u32(figure);
            }
            block.record(tag::IN_COURSE_CAR, &out.finish()?)?;
        }
        Ok(())
    }

    /// The course a block has (a program's side). `None`: a record that does not read, or more
    /// places, crossings or cars than the limits.
    #[doc(hidden)]
    pub fn read(block: &crate::block::Block<'_>, most_cars: usize) -> Option<CourseIn> {
        let mut reader = CourseReader::new(block, most_cars);
        for record in block.records() {
            reader.take(record)?;
        }
        Some(reader.finish())
    }
}

/// Reads a course from the records of a block, in the one pass a reader of a whole block makes
/// over them (a program's side).
///
/// The game's interpreter charges a loop the instructions of its whole body each time round, the
/// branches not taken with them, and a call the whole of its function's straight-line code: what
/// is done for one record is a function of its own, small where it is called for every record.
/// A list is given its room once, at its first record, as making room is a large function.
#[doc(hidden)]
pub struct CourseReader {
    course: CourseIn,
    most_cars: usize,
    /// The block's records: no list can have more.
    records: usize,
    /// Whether the places' record was read (a block has one at most).
    places_read: bool,
}

impl CourseReader {
    /// A reader of the course of `block`, which may have up to `most_cars` cars.
    pub fn new(block: &crate::block::Block<'_>, most_cars: usize) -> Self {
        Self {
            course: CourseIn::default(),
            most_cars,
            records: block.len(),
            places_read: false,
        }
    }

    /// Adds `record` if it is one of the course's (its places or a car). `None`: a record that
    /// does not read, the places a second time, or one more car than the limit.
    #[inline(never)]
    pub fn take(&mut self, record: Record<'_>) -> Option<()> {
        match record.tag {
            tag::IN_COURSE_PLACES => self.take_places(record.data),
            tag::IN_COURSE_CAR => self.take_car(record.data),
            _ => Some(()),
        }
    }

    #[inline(never)]
    fn take_places(&mut self, data: &[u8]) -> Option<()> {
        if self.places_read {
            return None;
        }
        self.places_read = true;
        self.course.places = read_places(data)?;
        Some(())
    }

    #[inline(never)]
    fn take_car(&mut self, data: &[u8]) -> Option<()> {
        let cars = &mut self.course.cars;
        if cars.len() == self.most_cars {
            return None;
        }
        if cars.is_empty() {
            cars.reserve_exact(self.records.min(self.most_cars));
        }
        cars.push(read_car(data)?);
        Some(())
    }

    /// The course read.
    pub fn finish(self) -> CourseIn {
        self.course
    }
}

/// The places' record: their count, then each place's fields.
fn read_places(data: &[u8]) -> Option<Vec<CoursePlace>> {
    /// A place's bytes: its stage, role, checkpoint and metres.
    const PLACE_BYTES: usize = 4 + 1 + 4 + 4;
    let mut rec = Rec::open(data)?;
    let n = usize::from(rec.fields.u16()?);
    if n > MAX_COURSE_PLACES {
        return None;
    }
    let u32_at = |b: &[u8; PLACE_BYTES], at: usize| {
        u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
    };
    // One run of bytes, a place at a time in a small loop.
    let places = rec
        .fields
        .bytes(n * PLACE_BYTES)?
        .as_chunks::<PLACE_BYTES>()
        .0
        .iter()
        .map(|b| CoursePlace {
            stage: u32_at(b, 0),
            role: b[4],
            checkpoint: u32_at(b, 5),
            metres: f32::from_bits(u32_at(b, 9)),
        })
        .collect();
    rec.ends(1).then_some(places)
}

#[inline(never)]
fn read_car(data: &[u8]) -> Option<CarCourse> {
    let mut rec = Rec::open(data)?;
    let f: &mut Fields<'_> = &mut rec.fields;
    let (slot, along) = (f.u8()?, f.f32()?);
    let n = usize::from(f.u16()?);
    if n > MAX_COURSE_PLACES {
        return None;
    }
    // One run of bytes, not a value at a time: a small loop body for every figure.
    let figures = f
        .bytes(n.checked_mul(4)?)?
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect();
    rec.ends(1).then_some(CarCourse {
        slot,
        along,
        figures,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::block::Block;

    fn sample() -> CourseIn {
        CourseIn {
            places: alloc::vec![
                CoursePlace {
                    stage: 1,
                    role: ROLE_START,
                    checkpoint: 0,
                    metres: 0.0
                },
                CoursePlace {
                    stage: 1,
                    role: ROLE_FINISH,
                    checkpoint: 9,
                    metres: 5000.5
                },
            ],
            cars: alloc::vec![CarCourse {
                slot: 3,
                along: 1200.0,
                figures: alloc::vec![2, 1]
            }],
        }
    }

    #[test]
    fn a_course_round_trips_and_a_cut_record_is_refused() {
        let mut block = BlockWriter::new();
        sample().write(&mut block, 8).unwrap();
        let bytes = block.finish();
        assert_eq!(
            CourseIn::read(&Block::parse(&bytes).unwrap(), 8),
            Some(sample())
        );
        assert_eq!(CourseIn::read(&Block::parse(&bytes).unwrap(), 0), None);
        let mut cut = BlockWriter::new();
        cut.record(tag::IN_COURSE_CAR, &[1, 0, 3, 0, 0, 0]).unwrap();
        assert_eq!(
            CourseIn::read(&Block::parse(&cut.finish()).unwrap(), 8),
            None
        );
        let mut cut = BlockWriter::new();
        cut.record(tag::IN_COURSE_PLACES, &[1, 0, 2, 0, 1, 0, 0, 0, 1])
            .unwrap();
        assert_eq!(
            CourseIn::read(&Block::parse(&cut.finish()).unwrap(), 8),
            None
        );
    }

    #[test]
    fn the_places_are_one_record_and_a_second_is_refused() {
        let mut block = BlockWriter::new();
        sample().write(&mut block, 8).unwrap();
        sample().write(&mut block, 8).unwrap();
        assert_eq!(
            CourseIn::read(&Block::parse(&block.finish()).unwrap(), 8),
            None
        );
        let mut block = BlockWriter::new();
        CourseIn::default().write(&mut block, 8).unwrap();
        let bytes = block.finish();
        assert_eq!(Block::parse(&bytes).unwrap().len(), 0);
        assert_eq!(
            CourseIn::read(&Block::parse(&bytes).unwrap(), 8),
            Some(CourseIn::default())
        );
    }

    #[test]
    fn more_than_the_limits_is_refused_to_write() {
        let mut course = sample();
        course.places = alloc::vec![course.places[0]; MAX_COURSE_PLACES + 1];
        assert!(course.write(&mut BlockWriter::new(), 8).is_err());
        let mut course = sample();
        course.cars[0].figures = alloc::vec![0; MAX_COURSE_PLACES + 1];
        assert!(course.write(&mut BlockWriter::new(), 8).is_err());
    }
}
