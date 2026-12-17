//! What a call is told of the race's course when the piece asked for it (`hud::HudInput::Course`; the
//! debug section always): the course's timed places in order with how far along the course each
//! lies, and for each car how far along it is and what it made of each place it crossed.
//!
//! Nothing here is of any mod: a course a program built, a stage of the game and a course of
//! sections all give the same.

use crate::block::{BlockError, BlockWriter, Fields};
use crate::limits::MAX_COURSE_PLACES;
use crate::tags::interface as tag;
use crate::wire::{Out, Rec};
use alloc::vec::Vec;

/// The roles of a timed place, as `built::TIMED_*`.
pub const ROLE_START: u8 = 1;
pub const ROLE_SPLIT: u8 = 2;
pub const ROLE_FINISH: u8 = 3;

/// A place the engine times.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CoursePlace {
    /// The stage of the course the place belongs to (as the builder numbered it).
    pub stage: u32,
    /// `ROLE_START` to `ROLE_FINISH`.
    pub role: u8,
    /// The checkpoint the place is at.
    pub checkpoint: u32,
    /// Metres along the course from its first place.
    pub metres: f32,
}

/// A car's way along the course.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CarCourse {
    pub slot: u8,
    /// Metres along the course from its first place (0 before it).
    pub along: f32,
    /// The figure the car made at each place it crossed after the first, in order: the place in
    /// the field or among the rivals or the kept times, as the game's split colours are made.
    pub figures: Vec<u32>,
}

/// The course as a call is told of it.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct CourseIn {
    pub places: Vec<CoursePlace>,
    pub cars: Vec<CarCourse>,
}

impl CourseIn {
    /// Adds the records. Refused: more places or crossings than the limits.
    #[doc(hidden)]
    pub fn write(&self, block: &mut BlockWriter, most_cars: usize) -> Result<(), BlockError> {
        if self.places.len() > MAX_COURSE_PLACES || self.cars.len() > most_cars {
            return Err(BlockError::TooLong);
        }
        for place in &self.places {
            let mut out = Out::new(1);
            out.u32(place.stage)
                .u8(place.role)
                .u32(place.checkpoint)
                .f32(place.metres);
            block.record(tag::IN_COURSE_PLACE, &out.finish()?)?;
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
    pub fn read(block: &crate::block::Block<'_>, most_cars: usize) -> Option<CourseIn> {
        let mut course = CourseIn::default();
        for record in block.all(tag::IN_COURSE_PLACE) {
            if course.places.len() == MAX_COURSE_PLACES {
                return None;
            }
            let mut rec = Rec::open(record)?;
            course.places.push(CoursePlace {
                stage: rec.fields.u32()?,
                role: rec.fields.u8()?,
                checkpoint: rec.fields.u32()?,
                metres: rec.fields.f32()?,
            });
            rec.ends(1).then_some(())?;
        }
        for record in block.all(tag::IN_COURSE_CAR) {
            if course.cars.len() == most_cars {
                return None;
            }
            let mut rec = Rec::open(record)?;
            let f: &mut Fields<'_> = &mut rec.fields;
            let (slot, along) = (f.u8()?, f.f32()?);
            let n = usize::from(f.u16()?);
            if n > MAX_COURSE_PLACES || n.checked_mul(4)? > f.left() {
                return None;
            }
            let figures = (0..n).map(|_| f.u32()).collect::<Option<Vec<_>>>()?;
            rec.ends(1).then_some(())?;
            course.cars.push(CarCourse {
                slot,
                along,
                figures,
            });
        }
        Some(course)
    }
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
