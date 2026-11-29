//! Tries the course faces about the work car against it (`physics::face_contacts_around`).
//!
//! Refuses what `face_contacts_around` refuses (everything written is put back).

use crate::errors::Refused;
use crate::physics::car_store::Car;
use crate::physics::face_contacts_around::face_contacts_around;
use crate::physics::step_families::ContactInputs;

pub fn face_contacts(
    c: &ContactInputs<'_>,
    reads: &crate::scene::physics_reads::PhysicsReads<'_>,
    car: &mut Car,
) -> Result<(), Refused> {
    face_contacts_around(c, reads, car)
}
