//! Log-only diagnostics of a network race, for finding two faults seen in a race with a friend:
//! the computer drivers' cars standing still once the host's race is over, and the stage
//! flashing between its normal light and a dark one. Nothing here changes the race.
//!
//! - `bot`: from the moment the host's record says its race is done, once a second the current
//!   bot car's driver kind, the computer driver's outputs, the car's pedals, speed, gear and
//!   stuck count.
//! - `light`: once a second, and whenever it changes between two steps, what feeds the frame's
//!   light: the stage's light and fog values, the lights switches, the cars' lights and lighting,
//!   and the car the view is drawn from.

use crate::net::owner::Net;
use crate::race::owner::Race;
use rc2k_core::net::players::State;
use std::sync::Mutex;

/// The steps between two lines of the once-a-second logs.
const EVERY: u32 = 100;

/// Whether the host's record says its race is done.
fn host_done(net: &Net) -> bool {
    (0..net.race_slot.players())
        .map(|n| net.vars.player_block_or_end(n).record.state())
        .any(|state| state.is_host() && state.has(State::RACED))
}

/// The current bot car's line, once a second after the host's race is done.
pub(super) fn bot(race: &Race, net: &Net) {
    let car = race.shared.car();
    if !car.step_clock.is_multiple_of(EVERY) || !host_done(net) {
        return;
    }
    let work = race.shared.work();
    crate::program_log::log(&format!(
        "net: after the host: bot car {} driver {:?}, driver output throttle {} brake {} steer {} (pedals {} {} {}), speed {:.2}, gear {}, stuck {}, run {}",
        work.current_car,
        car.driver_kind,
        work.driver_throttle,
        work.driver_brake,
        work.driver_steer as i32,
        car.throttle,
        car.brake,
        car.steering as i32,
        car.speed,
        car.gear,
        car.stuck_count,
        car.run_ticks,
    ));
}

/// What the last step's light inputs were.
static LAST: Mutex<String> = Mutex::new(String::new());

/// The own car's step: the light inputs, once a second and at a change.
pub(super) fn light(race: &Race, net: &Net) {
    let (clock, view_car) = {
        let car = race.shared.car();
        (car.step_clock, race.shared.view().view_cars[0])
    };
    let line = {
        let prefs = race.course.stage_prefs.borrow();
        let blocks = race.car_blocks();
        let cars: Vec<String> = blocks
            .cars
            .iter()
            .take(net.race_slot.cars().min(8) as usize)
            .enumerate()
            .map(|(n, c)| {
                format!(
                    "{n}:{}{}/lvl{}/col{:06x}/ease{}/hold{}",
                    u8::from(c.lights_on),
                    if c.driver_kind.is_car() { "" } else { "x" },
                    c.light_level,
                    c.light_colour & 0xFF_FFFF,
                    c.eased_value,
                    c.light_hold_steps,
                )
            })
            .collect();
        format!(
            "view car {view_car}, local {}, level {} strength {} sun {}/{} shine {} flags {}/{}, dark {:?} lit {:?} fog {:?} fog {}/{}/{}, headlights option {}, scene switch {}, cars [{}]",
            race.shared.view().local_car,
            prefs.light_level,
            prefs.light_strength,
            prefs.sun_turn as i32,
            prefs.sun_height as i32,
            prefs.shine_from,
            prefs.refresh_flags_a,
            prefs.refresh_flags_b,
            prefs.dark_colour,
            prefs.lit_colour,
            prefs.fog_colour,
            prefs.fog_low,
            prefs.fog_end,
            prefs.fog_near,
            race.shared.vars().graphics.headlights,
            u8::from(race.shared.vars().scene_switch),
            cars.join(" "),
        )
    };
    let changed = {
        let mut last = LAST
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let changed = *last != line;
        if changed {
            last.clone_from(&line);
        }
        changed
    };
    if changed {
        crate::program_log::log(&format!(
            "net: light inputs changed at step {clock}: {line}"
        ));
    } else if clock.is_multiple_of(EVERY) {
        crate::program_log::log(&format!("net: light inputs at step {clock}: {line}"));
    }
}

/// What the last drawn view's light was, and how many changes were logged.
static LAST_DRAWN: Mutex<(u32, [u32; 5], u32)> = Mutex::new((0, [0; 5], 0));

/// The most changes of a drawn view's light that are logged: a flicker would fill the log.
const MOST_DRAWN_CHANGES: u32 = 400;

/// A view's light as it was drawn (`view`, the car's own light colour, the sum with the
/// headlights', the headlights in the plan, the lamps): logged when it differs from the last
/// view drawn in a network race (frames drawn with no step between them show the same values).
pub(crate) fn drawn_light(
    view: u32,
    car_light: u32,
    view_light: u32,
    headlights: usize,
    lamps: u32,
) {
    let now = [view, car_light, view_light, headlights as u32, lamps];
    let mut last = LAST_DRAWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if last.1 == now || last.2 >= MOST_DRAWN_CHANGES {
        return;
    }
    last.1 = now;
    last.2 += 1;
    crate::program_log::log(&format!(
        "net: drawn light changed: view {view}, car light {car_light:08x}, with headlights {view_light:08x}, {headlights} headlights, {lamps} lamps"
    ));
}
