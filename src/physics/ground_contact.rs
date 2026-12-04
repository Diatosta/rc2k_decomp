//! The deepest probe point against the ground. `ground_contact_started` = 0 and
//! `physics::lowest_body_point` runs; nothing more unless the depth (`lowest_depth`) is below
//! 0x1000 and, with the wheels on the ground, below 0. Then `ground_contact_started` = 1; the
//! point `lowest_point` gives (from `probe_point_x`, `probe_point_y`, `probe_point_z`) goes
//! into `contact_point`; the contact is taken (`physics::crash_contact`'s `take_contact`); the
//! slide limit `contact_slide_limit` = 0; `physics::contact_force` fills contact record 2, then
//! `physics::place_sound_e1`; `contact_depth` is raised to |`contact_speed_length`|; the force
//! goes into `ground_force`; with the depth below 0, `physics::restore_saved_car` and
//! `physics::feel_ground`.
//!
//! Refuses a point past 0x3F on the long path (the tables' room), and what its calls refuse; what
//! was written is put back. A depth below 0 is not reached by the tests (`restore_saved_car` and
//! `feel_ground` need the stage; their own tests cover them).

use crate::errors::Refused;
use crate::memory::plain_floats::FloatRowMut;
use crate::physics::car_store::Car;
use crate::physics::contact_force::contact_force;
use crate::physics::crash_contact::{point_number, sign, take_contact};
use crate::physics::feel_ground::feel_ground;
use crate::physics::lowest_body_point::lowest_body_point;
use crate::physics::place_sound_e1::place_sound_e1;
use crate::physics::restore_saved_car::restore_saved_car;
use crate::physics::step_families::ContactInputs;
use crate::physics::tables_store::RecordAt;

// Core: `rc2k_core::physics::contacts::touches` and `walls::raised_hit` (the x87 steps stay).
fn steps(c: &ContactInputs<'_>, car: &mut Car) -> Result<(), Refused> {
    c.contact.borrow_mut().ground_contact_started = false;
    { lowest_body_point(car, c.numbers, c.contact, &c.ground.probes.borrow()) }?;
    let depth = c.contact.borrow().lowest_depth;
    let limit = rc2k_core::physics::contacts::GROUND_LIMIT;
    if !rc2k_core::physics::contacts::touches(depth, limit, car.all_wheels_off) {
        return Ok(());
    }
    let n = point_number(c.contact)?;
    c.contact.borrow_mut().ground_contact_started = true;
    car.contact_point.set_at(0, car.probe_point_x[n]);
    car.contact_point.set_at(1, car.probe_point_y[n]);
    car.contact_point.set_at(2, car.probe_point_z[n]);
    take_contact(c.contact, &c.ground.probes.borrow(), c.course, car, n)?;
    c.contact.borrow_mut().contact_slide_limit = 0;
    contact_force(
        c.contact,
        c.numbers,
        &mut c.tables.borrow_mut(),
        car,
        RecordAt::Contact(2),
    );
    { place_sound_e1(&c.sound, car) }?;
    if let Some(hit) = rc2k_core::physics::walls::raised_hit(
        f32::from_bits(c.contact.borrow().contact_speed_length),
        car.contact_depth,
    ) {
        car.contact_depth = hit;
    }
    let lowest_depth = c.contact.borrow().lowest_depth;
    if sign(lowest_depth) {
        { restore_saved_car(car, &mut c.tables.borrow_mut(), &c.ground.probes.borrow()) }?;
        { feel_ground(&c.ground, car) }?;
    }
    Ok(())
}

pub(super) fn ground_contact(c: &ContactInputs<'_>, car: &mut Car) -> Result<(), Refused> {
    steps(c, car)
}
