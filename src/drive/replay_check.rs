//! The replay check: a replay is the cars' starting state and each tick's input words, played
//! back through the physics, so a race recorded and the same race played back must go through
//! the same states. Every 1000 ticks of car 0's clock `rc2k.log` gets one line (the mode, the
//! clock, and for each car a hash of the replay-kept state without the fields the viewer sets, its
//! speed, gear and the bits of the parts still on it); the first line
//! that differs between two runs is where the physics went apart. A replay also keeps the cars'
//! whole state at each frame (100 steps): `compare_frame`, just before it is loaded over the
//! cars, compares it with the state our physics reached, so any replay, one recorded by RAL.EXE
//! too, checks the physics. The car fields the viewer sets itself (`VIEWERS`) are left out, and the
//! car's lights, a look (`LOOKS`), are counted apart. Each differing dword falls in a `Group`
//! (the players' cars, the computers' cars, the computer driver's state, the parts on a car, the
//! cars' messages, the loose parts, the look), so a run says which of them went apart. Logged:
//! the first differing dwords (at most `DETAILS` lines a run for each car, and as many for the
//! rest), a line for each frame that differs (its groups, and the dwords apart on each car, a car
//! recorded by its states marked) and a count every `SUMMARY_EVERY` frames.

use crate::drive::replay_state::{
    FRAME_HEAD_AT, GEAR_CHANGE_PENDING_AT, LAST_PACE_CALL_AT, LIGHT_COLOUR_AT, LIGHTS_ON_AT,
    NOTICE_COUNT_AT, OFF_LINE_CUE_TIME_AT, OPTION_BITS_AT, PARTS_PRESENT_AT, PARTS_STATE_AT,
    TOP_SPEED_AT, TURNED_CUE_TIME_AT,
};
use crate::errors::BadInput;
use crate::memory::plain_floats::FloatRow;
use crate::race::owner::Race;
use rc2k_core::drive::replay_frames::{PLAYING, RECORDING};
use rc2k_core::drive::replay_frames::{StartPiece, start_layout};
use rc2k_core::race::cars::DriverKind;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const EVERY: u32 = 1000;
/// The detail lines a run gives each car compared, and the pieces that are no car's.
const DETAILS: u32 = 40;
const SUMMARY_EVERY: u32 = 20;
/// A car's fields the viewer or the sound sets, not the physics, left out (file offsets): +0x0
/// and +0x4 (every car's; the first car's are the frame's head: the camera bytes
/// `drive::replay_cameras` reads; a camera edited in the viewer rewrites them), +0x9C the last
/// pace checkpoint called (`menu::replay_viewer` holds the revs, which keeps
/// `physics::pace_notes_step` off; the recording's are the live race's), +0x220 the option
/// bits (`drive::replay_cameras` writes the viewer's) and +0x23C the gear-change flag the
/// sound listener clears (`drive::set_listener`, run by the frame, not the step: seen
/// recorded 1, played 0).
const VIEWERS: [usize; 5] = [
    FRAME_HEAD_AT,
    FRAME_HEAD_AT + 4,
    LAST_PACE_CALL_AT,
    OPTION_BITS_AT,
    GEAR_CHANGE_PENDING_AT,
];

/// Further car fields the frame comparison leaves out: +0x278 and +0x27C, the times of the next
/// off-the-line and wrong-way sound cues, which the held revs keep `physics::off_line_warnings`
/// from moving on while a replay plays (seen: a rival turned round at the end of a race, recorded
/// 0xCE4, played 0x12C). The hash keeps them: its lines are compared between runs that both
/// record or both play, where they agree.
const HELD_CUES: [usize; 2] = [OFF_LINE_CUE_TIME_AT, TURNED_CUE_TIME_AT];

/// Car fields of the look, not of play, counted apart (file offsets): +0x84 the lights switched on
/// (a look's default switches them for every car) and +0x240 the car's light, the entry of the
/// look's light table under it. A build that changes the look at a place (as when the look
/// between a course's stages changed) gives a replay made before it other values there while the
/// race plays the same; only the drawing and the particles' tint read them.
const LOOKS: [usize; 2] = [LIGHTS_ON_AT, LIGHT_COLOUR_AT];

/// Car fields of the parts still on the car (file offsets): +0x284 which set of parts is short and
/// +0x298 the parts' bits. Counted as a group of their own: a part's coming off is decided by the
/// physics step, but only the wheels' bits (and the sets they make) change how the car drives.
const PARTS_ON: [usize; 2] = [PARTS_STATE_AT, PARTS_PRESENT_AT];

/// Car fields of the car's queue of messages (file offsets, the end not in it): the count, then
/// the ids, values and ranks of up to 0x20 entries. The step queues damage warnings there, but the
/// drawing takes them off (a banner shows the next when the last is done), so how full the queue
/// is at a kept second goes by the frames drawn; nothing of the physics reads it.
const MESSAGES: std::ops::Range<usize> = NOTICE_COUNT_AT..TOP_SPEED_AT;

/// What a differing dword of a frame belongs to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Group {
    /// A field of a player's car (place, speeds, wheels, damage, wear, gearbox, inputs).
    PlayerCar,
    /// A field of a computer's car.
    ComputerCar,
    /// The computer driver's state the replay keeps.
    DriverState,
    /// The parts still on a car (`PARTS_ON`).
    PartsOn,
    /// A car's queue of messages (`MESSAGES`).
    Messages,
    /// The loose parts (the race slots).
    LooseParts,
    /// A car's lights (`LOOKS`).
    Look,
}

/// The groups in the order the logs name them (their declaration order: `Group::index`).
const GROUPS: [Group; 7] = [
    Group::PlayerCar,
    Group::ComputerCar,
    Group::DriverState,
    Group::PartsOn,
    Group::Messages,
    Group::LooseParts,
    Group::Look,
];

impl Group {
    /// The group of the dword at file offset `at` of `piece`, where `driver` drives car pieces.
    fn of(piece: StartPiece, at: usize, driver: DriverKind) -> Group {
        match piece {
            StartPiece::RaceSlots => Group::LooseParts,
            StartPiece::Extra => Group::DriverState,
            StartPiece::Car(_) if LOOKS.contains(&at) => Group::Look,
            StartPiece::Car(_) if PARTS_ON.contains(&at) => Group::PartsOn,
            StartPiece::Car(_) if MESSAGES.contains(&at) => Group::Messages,
            StartPiece::Car(_) if driver == DriverKind::Computer => Group::ComputerCar,
            StartPiece::Car(_) => Group::PlayerCar,
        }
    }

    /// The group's name in the logs.
    fn name(self) -> &'static str {
        match self {
            Group::PlayerCar => "players' cars",
            Group::ComputerCar => "computers' cars",
            Group::DriverState => "computer driver",
            Group::PartsOn => "parts on cars",
            Group::Messages => "messages",
            Group::LooseParts => "loose parts",
            Group::Look => "look",
        }
    }

    /// The group's place in `GROUPS` (their declaration order).
    fn index(self) -> usize {
        self as usize
    }
}

/// The frames in which each group (`GROUPS`' order) differed.
static GROUP_FRAMES: [AtomicU32; GROUPS.len()] = [const { AtomicU32::new(0) }; GROUPS.len()];

/// The frames each group differed in, as the logs give them.
fn group_counts() -> String {
    GROUPS
        .iter()
        .map(|g| format!("{} {}", g.name(), GROUP_FRAMES[g.index()].load(Relaxed)))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Whether a car's field at file offset `at` is left out of the frame comparison.
fn not_compared(at: usize) -> bool {
    VIEWERS.contains(&at) || HELD_CUES.contains(&at)
}

static COMPARED: AtomicU32 = AtomicU32::new(0);
static EQUAL: AtomicU32 = AtomicU32::new(0);
static SKIPPED: AtomicU32 = AtomicU32::new(0);
/// The detail lines given: for cars 0 .. 3, then for the pieces that are no car's.
static DETAILED: [AtomicU32; 5] = [const { AtomicU32::new(0) }; 5];
static LOOKS_ONLY: AtomicU32 = AtomicU32::new(0);

/// FNV-1a over the dwords' bytes.
fn hash(words: impl Iterator<Item = u32>) -> u32 {
    let mut h = 0x811C_9DC5u32;
    for w in words {
        for b in w.to_le_bytes() {
            h = (h ^ b as u32).wrapping_mul(0x0100_0193);
        }
    }
    h
}

/// The hash of a car's replay-kept state without the fields the viewer or the sound set
/// (`VIEWERS`), so a recorded race and the same race played back hash alike.
fn physics_hash(kept_car: &[u32]) -> u32 {
    hash(
        kept_car
            .iter()
            .enumerate()
            .filter(|(k, _)| !VIEWERS.contains(&(4 * k)))
            .map(|(_, &w)| w),
    )
}

/// After the cars' step of a tick.
pub fn note(race: &Race) -> Result<(), BadInput> {
    let mode = match race.course.replay_mode() {
        RECORDING => "recording",
        PLAYING => "playing",
        _ => return Ok(()),
    };
    let clock = race.car_blocks().cars[0].step_clock;
    if mode == "playing" {
        crate::remote::replay_tick(clock);
    }
    if !clock.is_multiple_of(EVERY) && clock != 1 {
        return Ok(());
    }
    let mut line = format!("replay check: {mode}, clock {clock}:");
    // The cars' state as the replay file keeps it, field by field at the file's offsets, so
    // the hash does not depend on how the live record lies in memory.
    let kept = crate::drive::replay_state::gather(&race.car_blocks().cars, &race.shared.work());
    let cars = race.shared.view().race_cars.min(4) as usize;
    for (car, (block, kept_car)) in race
        .car_blocks()
        .cars
        .iter()
        .zip(&kept.cars)
        .take(cars)
        .enumerate()
    {
        let h = physics_hash(kept_car);
        let speed = block.local_velocity.at(2); // the car's speed
        let gear = block.gear;
        let parts = block.parts_present;
        line += &format!(" car {car} {h:08x} speed {speed:.3} gear {gear} parts {parts:08x};");
    }
    crate::program_log::log(&line);
    Ok(())
}

fn piece_name(piece: StartPiece) -> String {
    match piece {
        StartPiece::Car(k) => format!("car {k}"),
        StartPiece::RaceSlots => "race slots".into(),
        StartPiece::Extra => "0x71BF84".into(),
    }
}

/// At a whole frame of a replay played, before its recorded state is loaded.
pub(super) fn compare_frame(race: &Race) -> Result<(), BadInput> {
    let staging = race.replay.staging();
    let clock = race.car_blocks().cars[0].step_clock;
    if staging.start_word(2)? != clock {
        SKIPPED.fetch_add(1, Relaxed);
        return Ok(());
    }
    let live = crate::drive::replay_state::gather(&race.car_blocks().cars, &race.shared.work());
    let mut differing = 0;
    let mut looks = 0;
    let mut groups = [0u32; GROUPS.len()];
    // The dwords apart on each of the cars compared (not the look's).
    let mut by_car = [0u32; 4];
    // The frame at clock 0 is the start state before any step of ours: it is counted but not
    // detailed, so the budget is for frames that went through our physics.
    let detailed = clock > 0;
    for (piece, offset, n) in start_layout() {
        let ours: &[u32] = match piece {
            StartPiece::Car(k) => &live.cars[k as usize],
            StartPiece::RaceSlots => &live.race_slots,
            StartPiece::Extra => &live.extra,
        };
        for (k, &now) in ours.iter().enumerate().take(n) {
            let kept = staging.start_word(offset + k)?;
            if now == kept || matches!(piece, StartPiece::Car(_)) && not_compared(4 * k) {
                continue;
            }
            let driver = match piece {
                StartPiece::Car(c) => race.car_blocks().cars[c as usize].driver_kind,
                _ => DriverKind::Empty,
            };
            let group = Group::of(piece, 4 * k, driver);
            groups[group.index()] += 1;
            if group == Group::Look {
                looks += 1;
                continue;
            }
            differing += 1;
            if let StartPiece::Car(c) = piece {
                by_car[c as usize] += 1;
            }
            let budget = match piece {
                StartPiece::Car(c) => c as usize,
                _ => 4,
            };
            if detailed && DETAILED[budget].fetch_add(1, Relaxed) < DETAILS {
                crate::program_log::log(&format!(
                    "replay check: clock {clock}: {} +{:#x}: ours {now:08x} ({}), recorded {kept:08x} ({})",
                    piece_name(piece),
                    4 * k,
                    f32::from_bits(now),
                    f32::from_bits(kept),
                ));
            }
        }
    }
    // The start frame (clock 0) is left out of the groups' counts, as of the details.
    for (count, frames) in groups.iter().zip(&GROUP_FRAMES) {
        if detailed && *count != 0 {
            frames.fetch_add(1, Relaxed);
        }
    }
    if detailed && differing != 0 {
        let apart: Vec<String> = GROUPS
            .iter()
            .filter(|g| groups[g.index()] != 0)
            .map(|g| format!("{} {}", g.name(), groups[g.index()]))
            .collect();
        // A car recorded by its states (a network race's car driven on another machine) is put
        // from them as the replay keeps them, not stepped.
        let states = race.replay.v2().lock().state_mask();
        let cars: Vec<String> = by_car
            .iter()
            .enumerate()
            .filter(|(_, n)| **n != 0)
            .map(|(c, n)| {
                let how = if states >> c & 1 == 1 {
                    " (states)"
                } else {
                    ""
                };
                format!("car {c}{how} {n}")
            })
            .collect();
        crate::program_log::log(&format!(
            "replay check: clock {clock}: apart (dwords): {}; by car: {}",
            apart.join(", "),
            cars.join(", ")
        ));
    }
    let compared = COMPARED.fetch_add(1, Relaxed) + 1;
    if differing == 0 {
        EQUAL.fetch_add(1, Relaxed);
        if looks != 0 {
            LOOKS_ONLY.fetch_add(1, Relaxed);
        }
    }
    if compared.is_multiple_of(SUMMARY_EVERY) || (differing != 0 && compared < SUMMARY_EVERY) {
        crate::program_log::log(&format!(
            "replay check: clock {clock}: {compared} frames compared, {} the same as recorded ({} of them with the cars lit otherwise, a look), {} skipped (not reached by our steps); this one {differing} dwords apart; frames apart by group: {}",
            EQUAL.load(Relaxed),
            LOOKS_ONLY.load(Relaxed),
            SKIPPED.load(Relaxed),
            group_counts(),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn hash_is_fnv1a() {
        // FNV-1a of the four bytes 00 00 00 00.
        assert_eq!(super::hash([0u32].into_iter()), 0x4B95_F515);
    }

    #[test]
    fn the_held_cue_times_are_not_compared_but_hashed() {
        for at in super::HELD_CUES {
            assert!(super::not_compared(at));
            assert!(!super::VIEWERS.contains(&at));
        }
        assert!(super::VIEWERS.iter().all(|&at| super::not_compared(at)));
        assert!(!super::not_compared(super::OFF_LINE_CUE_TIME_AT - 4));
    }

    #[test]
    fn viewer_fields_do_not_change_the_physics_hash() {
        let car = vec![7u32; super::OPTION_BITS_AT / 4 + 20];
        let mut viewed = car.clone();
        for at in super::VIEWERS {
            viewed[at / 4] = 0xDEAD_BEEF;
        }
        assert_eq!(super::physics_hash(&car), super::physics_hash(&viewed));
        // Any other field does.
        viewed[3] = 1;
        assert_ne!(super::physics_hash(&car), super::physics_hash(&viewed));
    }

    #[test]
    fn differing_dwords_fall_in_their_groups() {
        use super::{GROUPS, Group, StartPiece};
        use rc2k_core::race::cars::DriverKind;
        for (k, g) in GROUPS.iter().enumerate() {
            assert_eq!(g.index(), k);
        }
        let car = StartPiece::Car(1);
        let speed = 0x1c4;
        assert_eq!(Group::of(car, speed, DriverKind::Player), Group::PlayerCar);
        assert_eq!(
            Group::of(car, speed, DriverKind::Computer),
            Group::ComputerCar
        );
        for at in super::PARTS_ON {
            assert_eq!(Group::of(car, at, DriverKind::Computer), Group::PartsOn);
        }
        for at in super::LOOKS {
            assert_eq!(Group::of(car, at, DriverKind::Player), Group::Look);
        }
        for at in [0x478, 0x47c, 0x4fc, 0x57c, 0x5f8] {
            assert_eq!(Group::of(car, at, DriverKind::Player), Group::Messages);
        }
        // The top speed after the queue is the car's own.
        assert_eq!(Group::of(car, 0x5fc, DriverKind::Player), Group::PlayerCar);
        assert_eq!(
            Group::of(StartPiece::RaceSlots, 4, DriverKind::Empty),
            Group::LooseParts
        );
        assert_eq!(
            Group::of(StartPiece::Extra, 4, DriverKind::Empty),
            Group::DriverState
        );
    }
}
