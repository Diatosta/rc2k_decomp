//! Pushes the work car back off a wall against its motion: minus its speed (`velocity`) goes into
//! `work_vector` (0 when its length, `physics::vector_length`, is 0), made one long
//! (`race::norms::normalised`) as the normal; the speed and the turn speed taken, the point 0,
//! no slide limit; `physics::contact_force` into contact record 4, `physics::place_sound_e1`.
//!
//! Refuses what `place_sound_e1` refuses (what was written is put back).

use crate::errors::Refused;
use crate::math::x87::{compare_80, length_80, status_equal};
use crate::physics::car_store::Car;
use crate::physics::contact_force::contact_force;
use crate::physics::flow::{ZERO_BITS as ZERO, negated_velocity};
use crate::physics::step_families::ContactInputs;
use crate::physics::tables_store::RecordAt;
use crate::physics::vector_bits::bits_of;
use crate::race::norms::normalised;

/// Which way a push back's normal may point.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PushBack {
    /// Straight against the motion (a wall).
    AgainstMotion,
    /// Against the motion, level (y 0: a face the car is inside).
    Level,
}

/// The normal of a push back against the car's motion: minus its speed (0 when that has no
/// length; its y 0 for `PushBack::Level`), made one long. The frame's work vector is left
/// holding it: the next stage load's normals start from what the last step left there.
pub fn push_back_normal(c: &ContactInputs<'_>, car: &Car, way: PushBack) -> [u32; 3] {
    let mut against_motion = negated_velocity(car);
    if status_equal(compare_80(length_80(against_motion), ZERO)) {
        against_motion = [0.0f32.to_bits(); 3];
    }
    if way == PushBack::Level {
        against_motion[1] = 0;
    }
    let (normal, _) = normalised(c.numbers, against_motion);
    c.frame.scratch_mut().work_vector = normal;
    normal
}

/// The steps, not guarded.
pub fn steps(c: &ContactInputs<'_>, car: &mut Car) -> Result<(), Refused> {
    c.contact.borrow_mut().contact_normal = push_back_normal(c, car, PushBack::AgainstMotion);
    {
        let mut work = c.contact.borrow_mut();
        work.contact_car_speed = bits_of(&car.velocity);
        work.contact_turn_speed = bits_of(&car.spin);
        work.contact_point = [0; 3];
        work.contact_slide_limit = 0;
    }
    contact_force(
        c.contact,
        c.numbers,
        &mut c.tables.borrow_mut(),
        car,
        RecordAt::Contact(4),
    );
    { crate::physics::place_sound_e1::place_sound_e1(&c.sound, car) }?;
    Ok(())
}
