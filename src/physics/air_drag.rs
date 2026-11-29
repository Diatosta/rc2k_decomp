//! The air's drag: for each of the car's three local velocities, its square times `air_drag`
//! over `k10000` becomes the force in `forces[5]`, directed against the motion.

use crate::math::x87;
use crate::math::x87::{abs_of, compare_full, square_times_over};
use crate::memory::plain_floats::FloatRow;
use crate::physics::car_store::Car;
use crate::physics::flow::ZERO_BITS as ZERO;
use crate::physics::tables_store::PhysicsTables;
use crate::race::numbers_store::Numbers;
/// The drag of this step against each of the car's three motions.
pub fn air_drag(car: &Car, tables: &mut PhysicsTables, numbers: &Numbers) {
    let (k, d, zero) = (numbers.air_drag.get(), &numbers.k10000, ZERO);
    for (i, force) in tables.forces[5].force.iter_mut().enumerate() {
        let motion = car.local_velocity.at(i);
        *force = square_times_over(motion, k, d);
        let a = abs_of(*force);
        let below = x87::status_below(compare_full(motion, zero));
        *force = if below { a } else { x87::negated(a) };
    }
}
