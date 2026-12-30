//! The runs of a replay's cars noted while the replay is played unseen
//! (`menu::replay_viewer::together`): for each car that is taken, at each second's start the car as
//! the replay keeps it, and at each step its inputs and where the step left it.
//! `rc2k_core::race::replays_together` makes one replay of several such runs.

use crate::drive::replay_state::gather_car;
use crate::errors::BadInput;
use crate::race::owner::Race;
use rc2k_core::drive::replay_frames::{CAR_DWORDS, EXTENDED_TAPE_CARS, SLOT_DWORDS};
use rc2k_core::race::replay_v2::{CarState, HEAD_CARS, STEPS};
use rc2k_core::race::replays_together::{Second, clock_problem};

/// What is noted of one car.
pub struct NotedCar {
    pub number: usize,
    pub race_number: u32,
    pub seconds: Vec<Second>,
    /// The car whole after its last step so far.
    pub last: [u32; CAR_DWORDS],
}

/// What is noted of the replay that plays.
pub struct Noted {
    pub cars: Vec<NotedCar>,
    /// The loose parts at each second's start.
    pub parts: Vec<[u32; SLOT_DWORDS]>,
    /// Why the run cannot be laid beside another, once that is found.
    pub problem: Option<String>,
}

impl Noted {
    /// Nothing noted yet of the cars `taken`.
    pub fn of(taken: &[usize]) -> Self {
        Noted {
            cars: taken
                .iter()
                .map(|&number| NotedCar {
                    number,
                    race_number: 0,
                    seconds: Vec::new(),
                    last: [0; CAR_DWORDS],
                })
                .collect(),
            parts: Vec::new(),
            problem: None,
        }
    }
}

/// The current car's step is done: noted, when its replay is played to be noted. A car whose run is
/// over in a replay made of several has nothing more to note.
pub fn note_step(race: &Race) -> Result<(), BadInput> {
    let mut noted = race.replay.noted_mut();
    let Some(noted) = noted.as_mut() else {
        return Ok(());
    };
    let number = race.shared.work().current_car as usize;
    let first = noted.cars.first().is_some_and(|c| c.number == number);
    let Some(car) = noted.cars.iter_mut().find(|c| c.number == number) else {
        return Ok(());
    };
    let step = race.replay.replay_frames().step_frame as usize;
    if step == 0 {
        let (start, parts) = second_start(race, number);
        if first {
            noted.parts.push(parts);
        }
        let over = race
            .replay
            .v2()
            .lock()
            .ext
            .as_ref()
            .is_some_and(|e| e.run_is_over(number, start[STEP_CLOCK]));
        if over {
            return Ok(());
        }
        if noted.problem.is_none() {
            noted.problem = clock_problem(car.seconds.len(), start[STEP_CLOCK]);
        }
        car.race_number = race.car_blocks().cars[number].start_slot_value;
        car.seconds.push(Second {
            start,
            inputs: [[0; 2]; STEPS],
            states: Vec::with_capacity(STEPS),
        });
    }
    let block = race.replay.replay_frames().step_block as usize;
    let Some(second) = car.seconds.get_mut(block) else {
        return Ok(());
    };
    second.inputs[step] = inputs_at(race, number, step)?;
    let whole = gather_car(&race.car_blocks().cars[number]);
    second.states.push(CarState::of(&whole));
    if second.states.len() == STEPS {
        car.last = whole;
    }
    Ok(())
}

/// The dword of a car in a block's layout that counts the race's steps.
const STEP_CLOCK: usize = 0x8 / 4;

/// The car `number` and the loose parts as the block that plays keeps them at its start.
fn second_start(race: &Race, number: usize) -> ([u32; CAR_DWORDS], [u32; SLOT_DWORDS]) {
    let frame = race.replay.staging().start_frame();
    let car = match number.checked_sub(HEAD_CARS) {
        None => frame.cars[number],
        Some(tail) => race.replay.v2().lock().tail.keyframes[tail],
    };
    (car, frame.race_slots)
}

/// The inputs the tape has of the car `number` at `step`; none for a car that is not on it.
fn inputs_at(race: &Race, number: usize, step: usize) -> Result<[u32; 2], BadInput> {
    if let Some(tail) = number.checked_sub(EXTENDED_TAPE_CARS as usize) {
        return Ok(race.replay.v2().lock().tail.tape[step][tail]);
    }
    let extended = race.viewer_buffers().extra_tape;
    if !rc2k_core::drive::replay_frames::on_tape(number as u32, extended) {
        return Ok([0; 2]);
    }
    let entry = race
        .replay
        .staging()
        .entry(step as u32, number as u32, extended)?;
    Ok([entry.input, entry.packed])
}
