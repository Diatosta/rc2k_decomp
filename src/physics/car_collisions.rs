//! The work car against the other cars, in race modes 0 and 2 (`run_kind`; else nothing). For
//! each car below the race's car count but the current one whose block has `driver_kind` set (the
//! block and number are passed down): the difference of the
//! places becomes the place, the crash matrix times it goes into the turned matrix, and that times
//! the block's `car_inverse_matrix` goes into the corner work's matrix; then each of its eight corners
//! goes through `physics::corner_hits_car`. `corner_inside` starts at 0.
//!
//! Returns the cars' count (at least 1) in modes 0 and 2.
//!
//! In ghost mode (`RaceShared::ghost_cars`) nothing is done: the cars pass through each other,
//! with no push, no damage and no sound between them.
//!
//! Refuses (before anything) more than eight cars or a null block among them, and what
//! `corner_hits_car` refuses (what was written is put back).

use crate::errors::{BadInput, Refused};
use crate::memory::plain_floats::FloatRow;
use crate::physics::car_store::Car;
use crate::physics::corner_hits_car::{CornerWork, corner_hits_car};
use crate::physics::step_families::CollisionInputs;
use crate::race::view_store::RaceView;
use crate::scene::matrix::{PLACED_BASE, placed, product};

/// The cars looked at: the race's car count, at least one (the loop runs once).
fn cars(view: &RaceView) -> u32 {
    view.race_cars.max(1)
}

/// The eight corners of the box around a car, in its own frame (the sign of each axis by corner).
const CORNERS: [[f32; 3]; 8] = [
    [-0.9, -0.8, -1.8],
    [0.9, -0.8, -1.8],
    [-0.9, 0.8, -1.8],
    [0.9, 0.8, -1.8],
    [-0.9, -0.8, 1.8],
    [0.9, -0.8, 1.8],
    [-0.9, 0.8, 1.8],
    [0.9, 0.8, 1.8],
];

pub fn car_collisions(c: &CollisionInputs<'_>, car: &mut Car) -> Result<(), Refused> {
    let (work, car_now) = (c.contact.work, car);
    if !matches!(c.vars.borrow().run_kind, 0 | 2) {
        return Ok(());
    }
    if c.contact
        .shared
        .ghost_cars
        .load(std::sync::atomic::Ordering::Relaxed)
    {
        return Ok(());
    }
    let n = cars(&c.view.borrow());
    if n > 8 {
        return Err(BadInput("more than eight cars (g_carBlocks' room)").into());
    }
    if (0..n).any(|k| k != work.borrow().current_car && !work.borrow().has_car_block(k as usize)) {
        return Err(BadInput("a null car block").into());
    }
    {
        let mut corner_work = CornerWork::new();
        for car in 0..n {
            if car == work.borrow().current_car {
                continue;
            }
            // A car block of the eight, not null (both checked above).
            let mut block = c.contact.shared.race_car_or_end_mut(car as usize);
            if !block.driver_kind.is_car() {
                continue;
            }
            let place = [0usize, 1, 2].map(|k| {
                car_now
                    .position
                    .bits_at(k)
                    .wrapping_sub(block.position.bits_at(k))
            });
            let at_place = placed(PLACED_BASE, place);
            let turned = {
                let mut kept = c.matrices.borrow_mut();
                kept.turned_matrix = product(&car_now.crash_matrix, &at_place, kept.turned_matrix);
                kept.turned_matrix
            };
            let between = product(&turned, &block.car_inverse_matrix, corner_work.matrix);
            corner_work.matrix = between;
            for corner in CORNERS {
                for (cell, value) in corner_work.corner_in.iter().zip(corner) {
                    cell.set(value);
                }
                { corner_hits_car(&c.contact, &corner_work, &mut block, car, car_now) }?;
            }
        }
        Ok(())
    }
}
