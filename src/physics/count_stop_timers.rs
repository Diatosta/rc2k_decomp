//! Counts three counters of the work car (`started_stand_timer` .. `finish_flag`) in turn. One
//! that is not 0: at 300 `stop_state` is set (no result for the first two, the line crossed for the third) and it
//! returns; otherwise while `speed` is below `one` (1.0; unordered counts as below) it goes up,
//! and on reaching 300 (unsigned) the same. A reading: the car has stood still too long after a
//! start or a finish.

use crate::physics::car_store::Car;
use crate::race::numbers_store::Numbers;
use rc2k_core::physics::motion::{restart_stand_timers, stop_timers};

/// The stand timers and the finish flag counted on while the car stands (a compare of
/// floats only: the same at any precision).
// Core: `rc2k_core::physics::motion::stop_timers`.
pub(super) fn count_stop_timers(car: &mut Car, numbers: &Numbers) {
    let one = numbers.one.get();
    let mut counters = [car.started_stand_timer, car.go_stand_timer, car.finish_flag];
    if crate::race::course_rules::stand_still_in_a_row() && car.speed >= one {
        // The original adds up the steps a car is slow, over a whole stage; on a course of
        // several stages a car that stands still for three seconds in a row, not in all, is the
        // one that has stopped: the two stand timers start again.
        restart_stand_timers(&mut counters[..2]);
    }
    let result = stop_timers(&mut counters, car.speed, one);
    [car.started_stand_timer, car.go_stand_timer, car.finish_flag] = counters;
    if let Some(result) = result {
        car.stop_state = result;
    }
}
