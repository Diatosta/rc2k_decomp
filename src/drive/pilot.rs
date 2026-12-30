//! The computer driver at the players' wheels (the debug window's "computer drives", and the test
//! driver's `drive on`): the switch, the cars it drove in the race, and the car's controls from it.
//!
//! In a race that records (`drive::replay_step`) the driver's controls become the input words a
//! player's device gives and are recorded as such (`take_wheel`), so the race replays as it was
//! driven, and switching the driver on or off at any step is the same as a player letting go of
//! the keys or taking them again. Like a player's device it leaves the race's computer-driver
//! state alone: it drives on its own copy. In a network race it drives this machine's car alone, and
//! its words are the ones sent, so the other machines' copies of the car are driven by them too. A
//! held race (`RC2K_HELD_RACE`) keeps the driver's own controls (`direct`): the checks' hashes are of
//! those.

use crate::drive::replay_state::{DriverState, driver_state, exchange_driver_state};
use crate::errors::{BadInput, Refused};
use crate::race::owner::Race;
use crate::race::owner_shared::RaceShared;
use rc2k_core::drive::computer_at_wheel::{
    DrivenCars, DriverControls, Recovery, Stalls, input_words,
};
use rc2k_core::drive::controls::RESET_KEY;
use rc2k_core::drive::replay_frames::plays_inputs;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether the computer drives the players' cars.
static ON: AtomicBool = AtomicBool::new(false);
/// The steering word the test driver forces over the computer's own (`NO_STEER`: none), to put a
/// car on a kerb or a wall at an angle.
static STEER: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(NO_STEER);
const NO_STEER: i32 = i32::MIN;

/// Forces the computer driver's steering word (-512 to 511) while it drives, or gives the wheel back.
#[cfg_attr(
    not(feature = "remote"),
    expect(dead_code, reason = "only the test driver forces the steering")
)]
pub fn force_steering(word: Option<i32>) {
    STEER.store(word.unwrap_or(NO_STEER), Ordering::Relaxed);
}

/// The throttle and brake words the test driver forces over the computer's own (`NO_PEDALS`:
/// none), throttle in the high half.
static PEDALS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(NO_PEDALS);
const NO_PEDALS: u32 = u32::MAX;

/// Forces the computer driver's throttle and brake words while it drives (a steady speed along a
/// path, with no reset asked for), or gives the pedals back.
#[cfg_attr(
    not(feature = "remote"),
    expect(dead_code, reason = "only the test driver forces the pedals")
)]
pub fn force_pedals(words: Option<(u32, u32)>) {
    PEDALS.store(
        words.map_or(NO_PEDALS, |(throttle, brake)| {
            (throttle.min(0xFFFF) << 16) | brake.min(0xFFFF)
        }),
        Ordering::Relaxed,
    );
}

/// The computer driver's own state at the players' wheels (`take_wheel`), from its first step
/// in the race.
static OWN_STATE: Mutex<Option<Box<DriverState>>> = Mutex::new(None);

/// The cars whose race does not count, so far.
static DRIVEN: Mutex<DrivenCars> = Mutex::new(DrivenCars::NONE);

/// Whether the computer drives the players' cars.
pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// The computer at the players' wheels, or the players back at them.
#[cfg_attr(
    not(any(debug_ui, feature = "remote")),
    allow(
        dead_code,
        reason = "only the debug window, the test driver and the stage measure switch it"
    )
)]
pub fn set_on(on: bool) {
    if ON.swap(on, Ordering::Relaxed) != on {
        crate::program_log::log(&format!(
            "drive: the computer {} the players' cars",
            if on { "drives" } else { "stops driving" }
        ));
    }
}

/// Whether the computer's own controls (not words a tape keeps) drive a player's car: a held
/// race with the switch on.
pub fn direct() -> bool {
    on() && crate::remote::held_race()
}

/// A new race: no car driven yet.
pub fn new_race() {
    crate::drive::teleport::new_race();
    *DRIVEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = DrivenCars::NONE;
    *STALLS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Stalls::NONE;
    *OWN_STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    *PROGRESS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = (0, 0, 0);
}

/// Whether car `car`'s race counts for the records: the computer never drove it, and no debug tool
/// moved or froze it.
pub fn counts(car: u32) -> bool {
    DRIVEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .counts(car)
}

/// `note_uncounted` for a debug tool that drove, moved or froze the car: the player is told too, once
/// in the run, when the race is over and the menus are back.
pub fn note_tool(car: u32, why: &str) {
    note_uncounted(car, why);
    if !counts(car) {
        crate::notices::notice_own_later(
            "race-not-counted",
            rc2k_core::strings::own::id::RACE_NOT_COUNTED,
            "",
        );
    }
}

/// `note_tool` for every car this machine's players drive, for a tool that stops the whole race.
pub fn note_tool_on_own_cars(race: &Race, net: &crate::net::owner::Net, why: &str) {
    let net_player = net.race_slot.is_on().then(|| net.race_slot.player());
    let players = race.shared.view().players;
    for car in rc2k_core::drive::computer_at_wheel::own_cars(net_player, players) {
        note_tool(car, why);
    }
}

/// Car `car`'s race does not count for the records from now on, for `why` (logged the first time).
pub fn note_uncounted(car: u32, why: &str) {
    if crate::remote::records_count_anyway() {
        return;
    }
    let mut driven = DRIVEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if driven.counts(car) {
        crate::program_log::log(&format!(
            "drive: {why} car {car}: its race does not count for the records"
        ));
    }
    driven.note(car);
}

/// The steps without a new checkpoint after which the computer at a player's wheel asks
/// for the reset (about 10 s), and how long it holds the reset key (the game resets after
/// 100 steps held while slow, `drive::reset_request`).
const STALLED_STEPS: u32 = 1000;
const RESET_HELD_STEPS: u32 = 150;

/// The computer's progress at a player's wheel: the furthest checkpoint, the steps since
/// it, the steps the reset key is still held.
static PROGRESS: Mutex<(u32, u32, u32)> = Mutex::new((0, 0, 0));

/// The places the computer stalled at in the race.
static STALLS: Mutex<Stalls> = Mutex::new(Stalls::NONE);

/// The keys the computer at a player's wheel adds this step, the car at `checkpoint`: the
/// reset key (`RESET_KEY`) while it holds it, after `STALLED_STEPS` without progress (the
/// computer's own reversing does not always free a car, and its fourth switch, which
/// would ask for more, is read by nothing).
pub fn driver_keys(race: &Race, checkpoint: u32) -> u32 {
    let mut p = PROGRESS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let (best, since, held) = &mut *p;
    if checkpoint > *best || checkpoint.saturating_add(50) < *best {
        // On, or a new stage (the checkpoint far behind).
        (*best, *since) = (checkpoint, 0);
    } else {
        *since += 1;
    }
    if *held > 0 {
        *held -= 1;
        if *held == 0 {
            crate::program_log::log(&format!(
                "drive: the reset key let go at checkpoint {checkpoint} (stage time {})",
                race.shared.car().stage_time
            ));
        }
        return RESET_KEY;
    }
    // Held races keep the computer's own recovery: their hashes are of the reset alone.
    let mut stalls = STALLS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    stalls.at(checkpoint);
    if *since >= STALLED_STEPS {
        *since = 0;
        if !crate::remote::held_race()
            && let Recovery::Skip(on) = stalls.stalled(checkpoint)
        {
            crate::program_log::log(&format!(
                "drive: stalled again at checkpoint {checkpoint}: the car put on checkpoint {on}"
            ));
            if crate::measure::active() {
                crate::measure::stalled(checkpoint, on);
            }
            crate::drive::teleport::request(on);
            return 0;
        }
        crate::program_log::log(&format!(
            "drive: stalled at checkpoint {checkpoint}: the reset key held"
        ));
        *held = RESET_HELD_STEPS;
        return RESET_KEY;
    }
    0
}

/// Whether the computer is to drive the work car this step by words (not `direct`).
fn takes_wheel(shared: &RaceShared, race: &Race, net: &crate::net::owner::Net) -> bool {
    let net_player = net.race_slot.get().map(|n| n.player);
    let car = shared.work().current_car;
    on() && !crate::remote::held_race()
        && rc2k_core::drive::computer_at_wheel::own_cars(net_player, shared.view().players)
            .contains(&car)
        && !plays_inputs(race.course.replay_mode())
}

/// The computer driver's controls for a player's car (the work car) as the car's input words, when
/// the switch is on; recorded on the replay's tape as the words a device would have given and
/// read back as the tape keeps them. Nothing changes with the switch off or while a replay plays.
pub fn take_wheel(race: &Race, net: &crate::net::owner::Net) -> Result<(), Refused> {
    let shared = &race.shared;
    if !takes_wheel(shared, race, net) {
        return Ok(());
    }
    if shared.vars().checkpoint_count == 0
        && crate::drive::drive_computer_car::reaches_driving(race)
    {
        return Err(BadInput("no checkpoints for the computer's driving").into());
    }
    let car = shared.work().current_car;
    note_tool(car, "the computer drove");
    // The driver runs on its own copy of the computer driver's state, swapped in for the call:
    // the race's computer cars share that state's first slot (their stuck checks count every
    // driven car's steps), and the viewer, which reads this car's words from the tape, never
    // runs this driver. So the race goes through the states a race driven by hand would, and its
    // replay through the same ones.
    let mut own = OWN_STATE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    // The first step it drives in the race: the race's state as it stands.
    let own = own.get_or_insert_with(|| Box::new(driver_state(&mut shared.work_mut())));
    exchange_driver_state(&mut shared.work_mut(), own);
    shared.work_mut().driver_slot = car;
    // A player's car has no computer's skill (its blend near 0 holds the wanted speed down), so
    // it drives at the full blend (the car's own blend, which a computer car's start sets, is
    // left as a player's car has it).
    shared.work_mut().driver_start_blend = 1.0f32;
    let driven = crate::drive::drive_computer_car::drive_computer_car(race, false);
    let w = shared.work();
    let flags = w.driver_flags;
    let pedals = PEDALS.load(Ordering::Relaxed);
    let (throttle, brake) = match pedals {
        NO_PEDALS => (w.driver_throttle, w.driver_brake),
        words => (words >> 16, words & 0xFFFF),
    };
    let controls = DriverControls {
        throttle,
        brake,
        steering: match STEER.load(Ordering::Relaxed) {
            NO_STEER => w.driver_steer,
            word => word as u32,
        },
        gear_up: flags[1] != 0,
        gear_down: flags[2] != 0,
        reset: false,
    };
    drop(w);
    exchange_driver_state(&mut shared.work_mut(), own);
    driven?;
    let reset = pedals == NO_PEDALS && driver_keys(race, shared.car().checkpoint) & RESET_KEY != 0;
    // The keys the car held the step before (`read_car_controls` reads them as they stand).
    let held_before = shared.car().input_keys;
    let words = input_words(DriverControls { reset, ..controls }, held_before);
    shared.run_mut().input_words = words;
    if net.race_slot.is_on() {
        // The words the car sends the others (`net::send_inputs`).
        let mut car = shared.car_mut();
        [
            car.kept_throttle_word,
            car.kept_keys_word,
            car.kept_steering_word,
            car.kept_brake_word,
        ] = words;
    }
    crate::drive::record_inputs_if::record_inputs_if(race, net)?;
    Ok(())
}
