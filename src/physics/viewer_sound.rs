//! The first car's engine sound placed against the camera the first view looks from, for a race that
//! stands still under a free camera (the stage editor): the physics step that places the engine's
//! sound object every tick does not run there, so without this the sound would stay where the last
//! tick put it, as loud far from the car as it was beside it. The place is worked out as the physics
//! step works it out (`car_sounds::place`), and the sound's own tick turns it into the distance and
//! the volume that follows it.

use crate::physics::car_sounds::place;
use crate::race::owner::Race;

/// Object `0` (the first car's) placed against its view's camera.
pub(crate) fn place_first_car(race: &Race, sound: &crate::sound::owner::Sound) {
    let view_turn = race.frame.view_kept.borrow().view_turn_matrix;
    let heard = race.shared.heard_turn.get();
    let at = {
        let blocks = race.car_blocks();
        let car = &blocks.cars[0];
        place(
            &race.course.numbers,
            &view_turn,
            heard,
            car,
            car.camera_position,
            None,
        )
    };
    sound.race.objects.get()[0].borrow_mut().place = at;
}
