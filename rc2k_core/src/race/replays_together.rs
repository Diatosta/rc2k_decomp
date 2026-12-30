//! Several replays of one stage made into one, in which their cars drive together as in ghost mode:
//! all start at once and pass through each other.
//!
//! Each replay is played by itself first (the game does, with nothing drawn), with its own mods,
//! settings and random numbers, and the motion of its player's car is noted at every step
//! ([`Run`]). The replay made here keeps every car by that motion (`flag::STATES`), so nothing a
//! car did depends on the others being there: no race of all the cars is ever driven. It is a
//! file of the own format as any other.
//!
//! The cars stand in the order the replays were named: the first replay's car is the first car.
//! The runs are laid over each other by the race's clock, which starts at nothing in every race and
//! gives the start signal at the same count, so the cars get the signal together whatever they did
//! before it. A run that is over leaves its car where it stood ([`RunRecord`]).

use crate::drive::replay_frames::{
    CAR_DWORDS, EXTRA_TAPE_DWORDS, ReplayFrame, SLOT_DWORDS, TAPE_CARS,
};
use crate::mods::record::{MOST_RECORDS, ModRecord};
use crate::physics::parts::{SLOTS, part_number};
use crate::programs::race_setup::{Boosts, PlayRecord};
use crate::race::replay_v2::{
    CARS_AT, CarEntry, CarState, Extension, FileFormat, HEAD_CARS, HEADER_LEN, MAGIC, MAGIC_AT,
    MAX_CARS, MOST_BLOCKS, MOST_FILE_BYTES, NAME_AT, NAME_LEN, RaceRules, RunRecord, STEPS, Tail,
    Tick, VERSION_AT, file_bytes, flag, states_fit,
};

/// A car's first dwords in a block's layout that this module reads or writes, by number.
mod car_at {
    /// The layout and the cameras the viewer shows the block with (the first car's only).
    pub const VIEW: std::ops::Range<usize> = 0..2;
    /// The steps of the race so far.
    pub const STEP_CLOCK: usize = 0x8 / 4;
    /// The steps the start lights count.
    pub const RUN_TICKS: usize = 0x14 / 4;
    /// The speeds of the driven wheels (three words).
    pub const DRIVE_SPEEDS: std::ops::Range<usize> = 0x1B8 / 4..0x1C4 / 4;
    /// The input words of the step.
    pub const INPUTS: std::ops::Range<usize> = 0x464 / 4..0x478 / 4;
    /// The throttle, the brake and the handbrake.
    pub const PEDALS: std::ops::Range<usize> = 0x638 / 4..0x644 / 4;
}

/// Where the layout the viewer shows a block in is among the block's first bytes.
const LAYOUT_BYTE: usize = 5;
/// The layout of the first car alone.
const FIRST_CAR_ALONE: u8 = 0;

/// The dwords of a loose part in a block, its part number, and the clock it came off at.
const SLOT_LEN: usize = SLOT_DWORDS / SLOTS;
const SLOT_PART: usize = 0;
const SLOT_AGE: usize = 0x64 / 4;

/// Whose cars are taken of a replay: the players' that drove on the machine that recorded it, in
/// their order. A replay that names none so (one made here) gives every player's.
pub fn cars_to_take(cars: &[CarEntry]) -> Vec<usize> {
    let of = |flags: u32| -> Vec<usize> {
        cars.iter()
            .enumerate()
            .filter(|(_, c)| c.flags & flags == flags)
            .map(|(n, _)| n)
            .collect()
    };
    let here = of(flag::PLAYER | flag::LOCAL);
    if here.is_empty() {
        of(flag::PLAYER)
    } else {
        here
    }
}

/// The cars of a replay of the first format, which names no drivers: `kinds` the models of the
/// race's cars its header names, `players` the players on the recording machine. In a network
/// race's (`network`: one player and other machines' cars) that machine's car is the one the
/// replay opens on, the second (`second_shown`) or the first.
pub fn cars_of_old(
    kinds: &[u32],
    players: usize,
    network: bool,
    second_shown: bool,
    driver: &[u8],
) -> Vec<CarEntry> {
    let own = usize::from(network && second_shown);
    kinds
        .iter()
        .enumerate()
        .map(|(n, &kind)| {
            let here = if network { n == own } else { n < players };
            CarEntry {
                kind,
                added: None,
                flags: match (here, network) {
                    (true, _) => flag::PLAYER | flag::LOCAL,
                    (false, true) => flag::PLAYER,
                    (false, false) => flag::COMPUTER | flag::LOCAL,
                },
                name: if n == own && here {
                    driver.to_vec()
                } else {
                    Vec::new()
                },
            }
        })
        .collect()
}

/// Which cars go into the replay: `cars` what each replay has to give (`cars_to_take`), in the
/// order named. Each replay's first, then the other players' of a split screen while there is
/// room. Each as (the replay, the car's number in it). Refused, in words, for more replays than a
/// race has cars.
pub fn places(cars: &[Vec<usize>]) -> Result<Vec<(usize, usize)>, String> {
    if cars.len() > MAX_CARS {
        return Err(format!(
            "{} replays are named, and {MAX_CARS} cars drive together at most",
            cars.len()
        ));
    }
    let first = cars
        .iter()
        .enumerate()
        .filter_map(|(r, c)| Some((r, *c.first()?)));
    let more = cars
        .iter()
        .enumerate()
        .flat_map(|(r, c)| c.iter().skip(1).map(move |&car| (r, car)));
    Ok(first.chain(more).take(MAX_CARS).collect())
}

/// Why a replay whose second `second` starts at the step `clock` of its race cannot be laid beside
/// another: its start was cut away, or a part of it was cut out or pasted in.
pub fn clock_problem(second: usize, clock: u32) -> Option<String> {
    if clock as usize == second * STEPS {
        return None;
    }
    Some(if second == 0 {
        "its start was cut away in the viewer, so its run cannot be started with the others".into()
    } else {
        format!(
            "it was cut in the viewer: after {second} s its race goes on from {}.{:02} s",
            clock as usize / STEPS,
            clock as usize % STEPS
        )
    })
}

/// A second of a car's run: the car whole at the second's start, and at each step its inputs and
/// its motion.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Second {
    pub start: [u32; CAR_DWORDS],
    pub inputs: [[u32; 2]; STEPS],
    pub states: Vec<CarState>,
}

/// A car's run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunCar {
    /// The car's number in its own replay.
    pub number: usize,
    pub entry: CarEntry,
    /// The number on its doors.
    pub race_number: u32,
    pub seconds: Vec<Second>,
    /// The car whole after its last step.
    pub last: [u32; CAR_DWORDS],
}

/// A replay played through: its cars that are taken and what the race around them was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// The replay as the messages name it.
    pub said: String,
    pub header: Vec<u8>,
    /// Its extension; none for the first format's.
    pub ext: Option<Extension>,
    /// The mods it was played with.
    pub mods: Vec<ModRecord>,
    /// Which way its stage was driven.
    pub direction: u32,
    /// The loose parts at each second's start.
    pub parts: Vec<[u32; SLOT_DWORDS]>,
    pub cars: Vec<RunCar>,
}

impl Run {
    /// The race setting of the header at `at` from the cars' part on.
    fn setting(&self, at: usize) -> u32 {
        let at = CARS_AT + at;
        u32::from_le_bytes(self.header[at..at + 4].try_into().expect("four bytes"))
    }

    fn stage(&self) -> String {
        match self.ext.as_ref().and_then(|e| e.stage.as_ref()) {
            Some(stage) => format!("the stage {stage}"),
            None => format!("the game's stage {}", self.course()),
        }
    }

    fn course(&self) -> u32 {
        self.setting(header_at::STAGE) & crate::mods::race_uses::COURSE_BITS
    }
}

/// The race settings of the header, from the cars' part on.
mod header_at {
    pub const STAGE: usize = 0x0;
    pub const MODE: usize = 0x4;
    pub const PLAYERS: usize = 0x8;
    pub const CARS: usize = 0xC;
    pub const KINDS: usize = 0x10;
    pub const ONE_PLAYER: usize = 0x20;
    pub const START_PLACE: usize = 0x2C;
    pub const ARCADE_CARS: usize = 0x30;
    pub const GAME_OVER: [usize; 2] = [0x38, 0x3C];
}

/// The mode of the race the made replay is of: a rally's stage driven side by side, as a network
/// race is.
const SIDE_BY_SIDE_MODE: u32 = 0;

/// Why `run` was not driven on the course `first` was, in words said after its
/// own name; none when it was.
pub fn course_problem(first: &Run, run: &Run) -> Option<String> {
    let built = |r: &Run| {
        r.ext
            .as_ref()
            .and_then(|e| e.program.as_ref())
            .map(|p| (p.mod_id.clone(), p.course))
    };
    let mod_stage = |r: &Run| r.ext.as_ref().and_then(|e| e.stage.clone());
    if first.course() != run.course() || mod_stage(first) != mod_stage(run) {
        return Some(format!(
            "it was driven on another stage: {}, and {} on {}",
            run.stage(),
            first.said,
            first.stage()
        ));
    }
    if built(first) != built(run) {
        return Some(format!(
            "it was driven on another built course than {}",
            first.said
        ));
    }
    (first.direction != run.direction).then(|| {
        format!(
            "it was driven the other way along the stage than {}",
            first.said
        )
    })
}

/// The mods the cars drive together with: every replay's, in the order they come. Refused, in
/// words, when two replays were played with the same mod in two states of its files or settings
/// that play differently: only one can be in force.
pub fn joined_mods(runs: &[(&str, &[ModRecord])]) -> Result<Vec<ModRecord>, String> {
    let mut joined: Vec<(&str, &ModRecord)> = Vec::new();
    for &(said, mods) in runs {
        for record in mods {
            let Some((other, held)) = joined.iter().find(|(_, held)| held.id == record.id) else {
                joined.push((said, record));
                continue;
            };
            let plays = held.changes_play() || record.changes_play();
            if plays && (held.fingerprint != record.fingerprint || held.settings != record.settings)
            {
                return Err(format!(
                    "{other} and {said} were made with the mod `{}` in two states (versions {} and {}, other files or settings), and only one can be in force",
                    record.id, held.version, record.version
                ));
            }
        }
    }
    if joined.len() > MOST_RECORDS {
        return Err(format!(
            "the replays were made with {} mods together, and a replay keeps {MOST_RECORDS} at most",
            joined.len()
        ));
    }
    Ok(joined
        .into_iter()
        .map(|(_, record)| record.clone())
        .collect())
}

/// Why the joined mods are not the race the replay `said` was: a mod that changes how the game
/// plays and that it was made without (`made_with` what it was made with) reaches its stage or its
/// car now (`reached_by`, the joined mods its race would need).
pub fn mods_problem(
    said: &str,
    made_with: &[ModRecord],
    reached_by: &[ModRecord],
) -> Option<String> {
    reached_by
        .iter()
        .filter(|r| r.changes_play())
        .find(|r| !made_with.iter().any(|m| m.id == r.id))
        .map(|r| {
            format!(
                "{said} was driven without the mod `{}`, which another replay needs and which changes its stage or its car: they cannot be in force together",
                r.id
            )
        })
}

/// The mods of `mods` that change only looks and were not in every replay: the others' cars and
/// stage are shown with them too. For the log.
pub fn looks_shared<'a>(mods: &'a [ModRecord], runs: &[Run]) -> Vec<&'a str> {
    mods.iter()
        .filter(|m| !m.changes_play())
        .filter(|m| runs.iter().any(|r| !r.mods.iter().any(|o| o.id == m.id)))
        .map(|m| m.id.as_str())
        .collect()
}

/// The car of a run that is over, as it stands: where and as it was, moving no more, its engine
/// off, at the step `clock` of the race.
fn standing(last: &[u32; CAR_DWORDS], clock: u32) -> [u32; CAR_DWORDS] {
    let mut car = *last;
    CarState::of(last).at_rest().put(&mut car);
    car[car_at::DRIVE_SPEEDS].fill(0);
    car[car_at::INPUTS].fill(0);
    car[car_at::PEDALS].fill(0);
    let on = clock.wrapping_sub(car[car_at::STEP_CLOCK]);
    car[car_at::STEP_CLOCK] = clock;
    car[car_at::RUN_TICKS] = car[car_at::RUN_TICKS].wrapping_add(on);
    car
}

/// The loose parts of every run at one second in the race's eight places: `runs` each car's number
/// in the made race, its number in its own, and its own race's parts. A part's number says whose it
/// is, so it is numbered anew; where there are more than eight, those that came off last are kept,
/// as a race does.
fn joined_parts(runs: &[(usize, usize, &[u32; SLOT_DWORDS])]) -> [u32; SLOT_DWORDS] {
    let mut parts: Vec<[u32; SLOT_LEN]> = Vec::new();
    for &(to, from, slots) in runs {
        let (Some(first), Some(end), Some(put)) = (
            part_number(from as u32, 0),
            part_number(from as u32 + 1, 0),
            part_number(to as u32, 0),
        ) else {
            continue;
        };
        for slot in slots.as_chunks::<SLOT_LEN>().0 {
            if (first..end).contains(&slot[SLOT_PART]) {
                let mut slot = *slot;
                slot[SLOT_PART] = slot[SLOT_PART] - first + put;
                parts.push(slot);
            }
        }
    }
    while parts.len() > SLOTS {
        let oldest = (0..parts.len())
            .min_by_key(|&n| parts[n][SLOT_AGE])
            .expect("there are parts");
        parts.remove(oldest);
    }
    let mut out = [0; SLOT_DWORDS];
    for (to, part) in out.as_chunks_mut::<SLOT_LEN>().0.iter_mut().zip(parts) {
        *to = part;
    }
    out
}

/// A made replay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Together {
    /// The file's bytes.
    pub file: Vec<u8>,
    /// The seconds in which the cars' motion did not fit whole and is kept coarser
    /// (`fitted`); their places are kept whole.
    pub coarser: usize,
}

/// The replay in which the cars `places` (`places`: the run and the car's number in it) of `runs`
/// drive together, with the joined mods `mods` in force. Its stage, weather, light and random
/// numbers are the first's. Refused, in words, when a run was driven on another course, or the
/// file would be longer than one can be.
pub fn together(
    runs: &[Run],
    places: &[(usize, usize)],
    mods: Vec<ModRecord>,
) -> Result<Together, String> {
    let first = runs.first().ok_or("no replay is named")?;
    for run in &runs[1..] {
        if let Some(why) = course_problem(first, run) {
            return Err(format!("{}: {why}", run.said));
        }
    }
    let cars: Vec<(&Run, &RunCar)> = places
        .iter()
        .map(|&(run, number)| {
            let run = &runs[run];
            let car = run.cars.iter().find(|c| c.number == number);
            car.map(|car| (run, car))
                .ok_or_else(|| format!("{}: its car {number} was not played", run.said))
        })
        .collect::<Result<_, _>>()?;
    let blocks = cars.iter().map(|(_, c)| c.seconds.len()).max().unwrap_or(0);
    if blocks == 0 || blocks > MOST_BLOCKS as usize {
        return Err(format!("a replay of {blocks} seconds"));
    }
    let ext = extension(first, &cars, mods);
    let header = header(first, &cars, ext.version());
    let mask = ext.state_mask();
    let mut coarser = 0;
    let mut refused = None;
    let made = (0..blocks).map_while(|second| match block(&cars, second, mask) {
        Ok((bytes, whole)) => {
            coarser += usize::from(!whole);
            Some(bytes)
        }
        Err(why) => {
            refused = Some(why);
            None
        }
    });
    let file = file_bytes(FileFormat::Own, &header, Some(&ext), made);
    if let Some(why) = refused {
        return Err(why);
    }
    if file.len() as u64 > u64::from(MOST_FILE_BYTES) {
        return Err("the replays are too long to be one file".into());
    }
    Ok(Together { file, coarser })
}

/// The made replay's extension.
fn extension(first: &Run, cars: &[(&Run, &RunCar)], mods: Vec<ModRecord>) -> Extension {
    let of_first = first.ext.as_ref();
    let play = |run: &Run| -> Option<PlayRecord> { run.ext.as_ref()?.play.clone() };
    let boosts: Vec<Boosts> = cars
        .iter()
        .map(|(run, car)| {
            play(run)
                .and_then(|p| p.boosts.get(car.number).copied())
                .unwrap_or(Boosts::NEUTRAL)
        })
        .collect();
    let conditions = play(first);
    let play = PlayRecord {
        boosts,
        look: conditions.as_ref().and_then(|p| p.look.clone()),
        fall: conditions.and_then(|p| p.fall),
    };
    Extension {
        cars: cars
            .iter()
            .map(|(_, car)| CarEntry {
                flags: flag::PLAYER | flag::STATES,
                ..car.entry.clone()
            })
            .collect(),
        mods,
        needed_only: true,
        stage: of_first.and_then(|e| e.stage.clone()),
        rally: of_first.and_then(|e| e.rally.clone()),
        program: of_first.and_then(|e| e.program.clone()),
        rivals: of_first.and_then(|e| e.rivals.clone()),
        league: of_first.and_then(|e| e.league.clone()),
        play: play.changes_play().then_some(play),
        direction: Some(first.direction),
        arcade: None,
        teleports: Vec::new(),
        rules: Some(RaceRules {
            ghost: true,
            ..RaceRules::default()
        }),
        runs: cars
            .iter()
            .map(|(_, car)| RunRecord {
                steps: (car.seconds.len() * STEPS) as u32,
                race_number: car.race_number,
            })
            .collect(),
    }
}

/// The made replay's header, of the version `version`: the first's, of a race of these cars side by
/// side.
fn header(first: &Run, cars: &[(&Run, &RunCar)], version: u32) -> Vec<u8> {
    let mut header = first.header.clone();
    header.resize(HEADER_LEN, 0);
    let mut put = |at: usize, word: u32| header[at..at + 4].copy_from_slice(&word.to_le_bytes());
    put(MAGIC_AT, MAGIC);
    put(VERSION_AT, version);
    for (at, word) in [
        (header_at::MODE, SIDE_BY_SIDE_MODE),
        (header_at::PLAYERS, 1),
        (header_at::CARS, cars.len() as u32),
        (header_at::ONE_PLAYER, 1),
        (header_at::START_PLACE, 0),
        (header_at::ARCADE_CARS, 0),
        (header_at::GAME_OVER[0], 0),
        (header_at::GAME_OVER[1], 0),
    ] {
        put(CARS_AT + at, word);
    }
    for n in 0..HEAD_CARS {
        let kind = cars.get(n).map_or(0, |(_, car)| car.entry.kind);
        put(CARS_AT + header_at::KINDS + 4 * n, kind);
    }
    let mut name = format!("{} replays together", cars.len()).into_bytes();
    name.resize(NAME_LEN, 0);
    header[NAME_AT..NAME_AT + NAME_LEN].copy_from_slice(&name);
    header
}

/// The block of second `second`, and whether every car's motion is in it whole.
fn block(cars: &[(&Run, &RunCar)], second: usize, mask: u8) -> Result<(Vec<u8>, bool), String> {
    let clock = (second * STEPS) as u32;
    let mut frame = ReplayFrame::new();
    let mut extra_tape = [0u32; EXTRA_TAPE_DWORDS];
    let mut tail = Tail::new();
    let mut ticks: Vec<Tick> = vec![[None; MAX_CARS]; STEPS];
    for (n, (_, car)) in cars.iter().enumerate() {
        let driven = car.seconds.get(second);
        let start = driven.map_or_else(|| standing(&car.last, clock), |s| s.start);
        if n < HEAD_CARS {
            frame.cars[n] = start;
        } else {
            tail.keyframes[n - HEAD_CARS] = start;
        }
        let Some(driven) = driven else { continue };
        for (step, inputs) in driven.inputs.iter().enumerate() {
            let tape_cars = TAPE_CARS as usize;
            match n {
                0 | 1 => {
                    let at = 2 * (step * tape_cars + n);
                    frame.tape[at..at + 2].copy_from_slice(inputs);
                }
                2 | 3 => {
                    let at = 2 * (step * tape_cars + n - tape_cars);
                    extra_tape[at..at + 2].copy_from_slice(inputs);
                }
                _ => tail.tape[step][n - HEAD_CARS] = *inputs,
            }
        }
        for (tick, &state) in ticks.iter_mut().zip(&driven.states) {
            tick[n] = Some(state);
        }
    }
    let view = cars
        .first()
        .and_then(|(_, car)| Some(car.seconds.get(second).or(car.seconds.last())?.start))
        .unwrap_or([0; CAR_DWORDS]);
    frame.cars[0][car_at::VIEW].copy_from_slice(&view[car_at::VIEW]);
    let word = &mut frame.cars[0][LAYOUT_BYTE / 4];
    let mut bytes = word.to_le_bytes();
    bytes[LAYOUT_BYTE % 4] = FIRST_CAR_ALONE;
    *word = u32::from_le_bytes(bytes);
    let parts: Vec<(usize, usize, &[u32; SLOT_DWORDS])> = cars
        .iter()
        .enumerate()
        .filter_map(|(n, (run, car))| Some((n, car.number, run.parts.get(second)?)))
        .collect();
    frame.race_slots = joined_parts(&parts);
    let bases = tail.bases(&frame.cars);
    let (ticks, whole) = fitted(&bases, ticks, mask)
        .ok_or_else(|| format!("the cars' motion in second {second} does not fit in a replay"))?;
    tail.states = ticks;
    let mut out = frame.to_bytes();
    out.extend(extra_tape.iter().flat_map(|w| w.to_le_bytes()));
    out.extend(tail.to_bytes(&frame.cars, mask));
    Ok((out, whole))
}

/// How seldom the words of a car's motion may change, in steps, where a second's motion does not
/// fit: (what only the sounds and the second's own steps read, what is seen: the car's
/// orientation). Tried in this order.
const COARSER: [(usize, usize); 6] = [(2, 1), (4, 1), (10, 1), (10, 2), (20, 4), (50, 10)];

/// The steps' motion as a block has room for it, and whether it is whole. Where many fast cars
/// need more than a block holds, the words that change least to the eye are kept for a few
/// steps at a time (`COARSER`); each car's place, its wheels' turn and its steering stay those of
/// every step. None when not even the coarsest fits.
fn fitted(bases: &[CarState; MAX_CARS], ticks: Vec<Tick>, mask: u8) -> Option<(Vec<Tick>, bool)> {
    if states_fit(bases, &ticks, mask) {
        return Some((ticks, true));
    }
    COARSER.iter().find_map(|&(motion, pose)| {
        let mut held = *bases;
        let coarse: Vec<Tick> = ticks
            .iter()
            .enumerate()
            .map(|(step, tick)| {
                std::array::from_fn(|car| {
                    let state = tick[car]?;
                    let keep = |every: usize| (step + 1).is_multiple_of(every);
                    held[car] = state.holding(&held[car], !keep(motion), !keep(pose));
                    Some(held[car])
                })
            })
            .collect();
        states_fit(bases, &coarse, mask).then_some((coarse, false))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::fingerprint::{Area, Fingerprint};
    use crate::mods::id::ModId;
    use crate::mods::manifest::Version;
    use crate::race::replay_v2::{BLOCK_BYTES, ReplayFile, STATE_AT};

    /// A number that looks random, the same for the same `n`.
    fn noise(n: u32) -> u32 {
        n.wrapping_mul(2_654_435_761).rotate_left(13) ^ n
    }

    /// The recorded words, by their place in a car, that are whole numbers: the driven wheels' turn
    /// and the steering angles.
    const WHOLE_NUMBERS: [usize; 4] = [0x1F8, 0x1FC, 0x64C, 0x650];

    /// The motion of car `seed` at the step `step`: a place that moves on, a turn and speeds.
    fn moving(seed: u32, step: u32, rough: u32) -> CarState {
        CarState {
            words: std::array::from_fn(|n| {
                let n = n as u32;
                if n < 3 {
                    1_000_000 * (seed + 1)
                        + step * (300 + 7 * seed + n)
                        + noise(seed + step + n) % 5
                } else if WHOLE_NUMBERS.contains(&(STATE_AT[n as usize] * 4)) {
                    step * (n + seed)
                } else {
                    let wobble = noise(seed ^ step << 8 ^ n << 20) % rough;
                    (1.0 + f32::from(wobble as u16) / 65536.0).to_bits()
                }
            }),
        }
    }

    fn entry(kind: u32, flags: u32, name: &str) -> CarEntry {
        CarEntry {
            kind,
            added: None,
            flags,
            name: name.as_bytes().to_vec(),
        }
    }

    /// A run of `seconds` seconds of the car `number` of its replay.
    fn run(seed: u32, number: usize, seconds: usize, rough: u32) -> Run {
        let at = |step: u32| {
            let mut car = [0u32; CAR_DWORDS];
            car[0] = 0x0102_0304;
            car[1] = 0x0506_0201;
            car[car_at::STEP_CLOCK] = step;
            car[car_at::RUN_TICKS] = step;
            car[car_at::PEDALS].fill(9);
            car[0x88 / 4] = 5_000 + seed;
            moving(seed, step, rough).put(&mut car);
            car
        };
        let second = |s: usize| {
            let from = (s * STEPS) as u32;
            Second {
                start: at(from),
                inputs: std::array::from_fn(|k| [seed * 1000 + k as u32, s as u32]),
                states: (1..=STEPS as u32)
                    .map(|k| moving(seed, from + k, rough))
                    .collect(),
            }
        };
        let mut header = vec![0u8; HEADER_LEN];
        header[CARS_AT] = 22;
        Run {
            said: format!("replay {seed}"),
            header,
            ext: None,
            mods: Vec::new(),
            direction: 0,
            parts: vec![[0; SLOT_DWORDS]; seconds],
            cars: vec![RunCar {
                number,
                entry: entry(seed, flag::PLAYER | flag::LOCAL, &format!("Driver {seed}")),
                race_number: 40 + seed,
                seconds: (0..seconds).map(second).collect(),
                last: at((seconds * STEPS) as u32),
            }],
        }
    }

    fn all_places(runs: &[Run]) -> Vec<(usize, usize)> {
        runs.iter()
            .enumerate()
            .map(|(n, r)| (n, r.cars[0].number))
            .collect()
    }

    /// The made file read back: the car `car`'s place at each step of the second `second`.
    fn read_places(file: &ReplayFile, car: usize, second: usize) -> Vec<[u32; 3]> {
        let (frame, tail) = read_block(file, second);
        let mask = file.extension.as_ref().unwrap().state_mask();
        assert_eq!(mask >> car & 1, 1);
        let tail = Tail::from_bytes(&tail, &frame.cars, mask).unwrap();
        assert_eq!(tail.states.len(), STEPS);
        tail.states
            .iter()
            .map(|t| t[car].unwrap().words[..3].try_into().unwrap())
            .collect()
    }

    fn read_block(file: &ReplayFile, second: usize) -> (ReplayFrame, Vec<u8>) {
        use crate::drive::replay_frames::{EXTENDED_FRAME_BYTES, FRAME_BYTES};
        let block = &file.blocks[second];
        assert_eq!(block.len(), BLOCK_BYTES);
        (
            ReplayFrame::from_bytes(&block[..FRAME_BYTES]).unwrap(),
            block[EXTENDED_FRAME_BYTES..].to_vec(),
        )
    }

    fn places_of(run: &Run, second: usize) -> Vec<[u32; 3]> {
        match run.cars[0].seconds.get(second) {
            Some(s) => s
                .states
                .iter()
                .map(|s| s.words[..3].try_into().unwrap())
                .collect(),
            None => vec![
                CarState::of(&run.cars[0].last).words[..3]
                    .try_into()
                    .unwrap();
                STEPS
            ],
        }
    }

    #[test]
    fn every_car_is_where_its_own_replay_had_it_in_any_order() {
        let runs = [
            run(1, 0, 3, 500),
            run(2, 1, 1, 500),
            run(3, 0, 2, 500),
            run(4, 0, 2, 500),
            run(5, 0, 3, 500),
        ];
        for order in [[0, 1, 2, 3, 4], [4, 2, 0, 3, 1]] {
            let given: Vec<Run> = order.iter().map(|&n: &usize| runs[n].clone()).collect();
            let made = together(&given, &all_places(&given), Vec::new()).unwrap();
            assert_eq!(made.coarser, 0);
            let file = ReplayFile::parse(&made.file).unwrap();
            assert_eq!(file.blocks.len(), 3);
            for (n, run) in given.iter().enumerate() {
                for second in 0..3 {
                    assert_eq!(read_places(&file, n, second), places_of(run, second));
                }
                let ext = file.extension.as_ref().unwrap();
                assert_eq!(ext.cars[n].name, run.cars[0].entry.name);
                assert_eq!(ext.cars[n].kind, run.cars[0].entry.kind);
                assert_eq!(ext.runs[n].race_number, run.cars[0].race_number);
                assert!(ext.rules.unwrap().ghost);
                // The inputs of the first second, on the tape of the car's place.
                let (frame, tail) = read_block(&file, 0);
                let tail = Tail::from_bytes(&tail, &frame.cars, ext.state_mask()).unwrap();
                let seed = run.cars[0].entry.kind;
                match n {
                    0 | 1 => assert_eq!(frame.tape[2 * (2 * 7 + n)], seed * 1000 + 7),
                    2 | 3 => {}
                    _ => assert_eq!(tail.tape[7][n - 4], [seed * 1000 + 7, 0]),
                }
            }
        }
    }

    #[test]
    fn a_run_that_is_over_leaves_its_car_standing() {
        let runs = [run(1, 0, 2, 500), run(2, 0, 1, 500)];
        let made = together(&runs, &all_places(&runs), Vec::new()).unwrap();
        let file = ReplayFile::parse(&made.file).unwrap();
        let ext = file.extension.as_ref().unwrap();
        assert!(!ext.run_is_over(1, 99) && ext.run_is_over(1, 100));
        assert!(!ext.run_is_over(0, 199) && !ext.run_is_over(7, 9999));
        let car = read_block(&file, 1).0.cars[1];
        assert_eq!(car[car_at::STEP_CLOCK], 100);
        assert_eq!(car[car_at::RUN_TICKS], 100);
        assert_eq!(car[car_at::PEDALS], [0; 3]);
        // The stage time it had stays; its speed does not.
        assert_eq!(car[0x88 / 4], 5_002);
        assert_eq!(car[0x1C4 / 4], 0);
        assert_eq!(car[STATE_AT[3]], runs[1].cars[0].last[STATE_AT[3]]);
    }

    #[test]
    fn eight_rough_cars_keep_their_places_and_say_they_are_coarser() {
        let runs: Vec<Run> = (0..8).map(|n| run(n, 0, 1, 60_000)).collect();
        let made = together(&runs, &all_places(&runs), Vec::new()).unwrap();
        assert_eq!(made.coarser, 1);
        let file = ReplayFile::parse(&made.file).unwrap();
        for (n, run) in runs.iter().enumerate() {
            assert_eq!(read_places(&file, n, 0), places_of(run, 0));
        }
    }

    #[test]
    fn the_file_is_one_of_the_rules_and_opens_on_the_first_car() {
        let runs = [run(1, 0, 1, 500), run(2, 0, 1, 500)];
        let made = together(&runs, &all_places(&runs), Vec::new()).unwrap();
        let file = ReplayFile::parse(&made.file).unwrap();
        let word = |at: usize| u32::from_le_bytes(file.header[at..at + 4].try_into().unwrap());
        assert_eq!(word(VERSION_AT), crate::race::replay_v2::VERSION_RULES);
        assert_eq!(word(CARS_AT + header_at::STAGE), 22);
        assert_eq!(word(CARS_AT + header_at::CARS), 2);
        assert_eq!(word(CARS_AT + header_at::KINDS + 4), 2);
        assert_eq!(&file.header[NAME_AT..NAME_AT + 19], b"2 replays together\0");
        // The first replay's cameras, the layout of its car alone.
        assert_eq!(
            read_block(&file, 0).0.cars[0][..2],
            [0x0102_0304, 0x0506_0001]
        );
        // Never saved in the first format too: that one would lose how long each run is.
        assert!(!file.extension.as_ref().unwrap().fits_old_format());
        // Read and written again, the same file.
        assert_eq!(file.to_bytes(), made.file);
    }

    #[test]
    fn loose_parts_go_to_their_cars_new_number() {
        let slots = |parts: &[(u32, u32)]| {
            let mut out = [0u32; SLOT_DWORDS];
            for (slot, &(part, age)) in out.as_chunks_mut::<SLOT_LEN>().0.iter_mut().zip(parts) {
                slot[SLOT_PART] = part;
                slot[SLOT_AGE] = age;
            }
            out
        };
        let part = |car, bit| part_number(car, bit).unwrap();
        let read = |joined: [u32; SLOT_DWORDS]| -> Vec<(u32, u32)> {
            joined
                .as_chunks::<SLOT_LEN>()
                .0
                .iter()
                .filter(|s| s[SLOT_PART] != 0)
                .map(|s| (s[SLOT_PART], s[SLOT_AGE]))
                .collect()
        };
        // A part of another car of the run is left out.
        let a = slots(&[(part(0, 3), 50), (part(1, 2), 60)]);
        let b = slots(&[(part(1, 4), 70), (0, 0)]);
        assert_eq!(
            read(joined_parts(&[(1, 0, &a), (0, 1, &b)])),
            [(part(1, 3), 50), (part(0, 4), 70)]
        );
        // The oldest go when there are more than eight.
        let many = slots(&[1, 2, 3, 4, 5, 6].map(|n| (part(0, n), n)));
        let kept = read(joined_parts(&[(0, 0, &many), (1, 0, &many)]));
        assert_eq!(kept.len(), SLOTS);
        assert!(kept.iter().all(|&(_, age)| age > 2));
    }

    #[test]
    fn the_players_of_the_recording_machine_are_taken() {
        let (player, here) = (flag::PLAYER, flag::LOCAL);
        let of = |flags: &[u32]| -> Vec<usize> {
            let cars: Vec<_> = flags.iter().map(|&f| entry(0, f, "")).collect();
            cars_to_take(&cars)
        };
        assert_eq!(of(&[player | here | flag::OWN, flag::COMPUTER | here]), [0]);
        assert_eq!(of(&[player | flag::STATES, player | here | flag::OWN]), [1]);
        assert_eq!(of(&[player | here, player | here]), [0, 1]);
        // One made here: every car.
        assert_eq!(of(&[player | flag::STATES, player | flag::STATES]), [0, 1]);
        // The first format's: one player and computer cars, a split screen, a network race.
        let old = |players, network, second| {
            cars_to_take(&cars_of_old(&[1, 2, 3], players, network, second, b"Ann"))
        };
        assert_eq!(old(1, false, true), [0]);
        assert_eq!(old(2, false, false), [0, 1]);
        assert_eq!(old(1, true, true), [1]);
        assert_eq!(old(1, true, false), [0]);
        assert_eq!(cars_of_old(&[1, 2], 1, true, true, b"Ann")[1].name, b"Ann");
    }

    #[test]
    fn each_replay_gives_a_car_before_any_gives_a_second() {
        let cars = [vec![0, 1], vec![1], vec![0, 1, 2]];
        assert_eq!(
            places(&cars).unwrap(),
            [(0, 0), (1, 1), (2, 0), (0, 1), (2, 1), (2, 2)]
        );
        let many = vec![vec![0, 1]; 7];
        let taken = places(&many).unwrap();
        assert_eq!(taken.len(), MAX_CARS);
        assert_eq!(taken[7], (0, 1));
        assert!(places(&vec![vec![0]; 9]).unwrap_err().contains('9'));
    }

    #[test]
    fn a_cut_replay_is_refused_by_its_clock() {
        assert_eq!(clock_problem(0, 0), None);
        assert_eq!(clock_problem(12, 1200), None);
        assert!(clock_problem(0, 300).unwrap().contains("start was cut"));
        assert!(clock_problem(5, 1234).unwrap().contains("from 12.34 s"));
    }

    #[test]
    fn another_stage_or_way_is_refused_by_name() {
        let first = run(1, 0, 1, 500);
        let mut other = run(2, 0, 1, 500);
        assert_eq!(course_problem(&first, &other), None);
        other.direction = 1;
        assert!(
            course_problem(&first, &other)
                .unwrap()
                .contains("the other way along the stage than replay 1")
        );
        other.header[CARS_AT] = 23;
        let why = course_problem(&first, &other).unwrap();
        assert!(why.contains("replay 1") && why.contains("23") && why.contains("22"));
        let runs = [first, other];
        let refused = Err(format!("replay 2: {why}"));
        assert_eq!(together(&runs, &all_places(&runs), Vec::new()), refused);
    }

    fn record(id: &str, print: u64, area: Option<Area>) -> ModRecord {
        ModRecord {
            id: ModId::new(id).unwrap(),
            version: Version {
                major: 1,
                minor: 0,
                patch: 0,
            },
            fingerprint: Fingerprint(print),
            areas: ModRecord::area_bits(area),
            settings: Vec::new(),
        }
    }

    #[test]
    fn mods_are_joined_unless_one_is_in_two_states() {
        let plays = Area::ALL.into_iter().find(|a| a.changes_play());
        let looks = Area::ALL.into_iter().find(|a| !a.changes_play());
        let (car, paint) = (record("car", 1, plays), record("paint", 2, looks));
        let joined = joined_mods(&[
            ("a", std::slice::from_ref(&car)),
            ("b", &[paint.clone(), car.clone()]),
        ]);
        assert_eq!(joined.unwrap(), [car.clone(), paint.clone()]);
        let newer = record("car", 7, plays);
        let why = joined_mods(&[("a", std::slice::from_ref(&car)), ("b", &[newer])]).unwrap_err();
        assert!(why.contains("a and b") && why.contains("`car`"));
        let mut set = car.clone();
        set.settings.push(("power".into(), "9".into()));
        assert!(joined_mods(&[("a", std::slice::from_ref(&car)), ("b", &[set])]).is_err());
        // Two paints: the looks of either are no other race.
        let repaint = record("paint", 3, looks);
        assert!(joined_mods(&[("a", std::slice::from_ref(&paint)), ("b", &[repaint])]).is_ok());
        // A mod that changes play and reaches a run driven without it.
        let both = [car.clone(), paint.clone()];
        assert!(mods_problem("b", &[], &both).unwrap().contains("`car`"));
        assert_eq!(mods_problem("a", &[car], &both), None);
    }
}
