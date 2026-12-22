//! The replay check: a replay is the cars' starting state and each tick's input words, played
//! back through the physics, so a race recorded and the same race played back must go through
//! the same states. Every 1000 ticks of car 0's clock `rc2k.log` gets one line (the mode, the
//! clock, and for each car a hash of the replay-kept state without the fields the viewer sets, its
//! speed and gear); the first line
//! that differs between two runs is where the physics went apart. A replay also keeps the cars'
//! whole state at each frame (100 steps): `compare_frame`, just before it is loaded over the
//! cars, compares it with the state our physics reached, so any replay, one recorded by RAL.EXE
//! too, checks the physics. The car fields the viewer sets itself (`VIEWERS`) are left out, and the
//! car's lights, a look (`LOOKS`), are counted apart. Logged:
//! the first differing dwords (at most `DETAILS` lines a run) and a count every `SUMMARY_EVERY`
//! frames.

use crate::drive::replay_state::{
    FRAME_HEAD_AT, GEAR_CHANGE_PENDING_AT, LAST_PACE_CALL_AT, LIGHT_COLOUR_AT, LIGHTS_ON_AT,
    OFF_LINE_CUE_TIME_AT, OPTION_BITS_AT, TURNED_CUE_TIME_AT,
};
use crate::errors::BadInput;
use crate::memory::plain_floats::FloatRow;
use crate::race::owner::Race;
use rc2k_core::drive::replay_frames::{PLAYING, RECORDING};
use rc2k_core::drive::replay_frames::{StartPiece, start_layout};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

const EVERY: u32 = 1000;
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

/// Whether a car's field at file offset `at` is left out of the frame comparison.
fn not_compared(at: usize) -> bool {
    VIEWERS.contains(&at) || HELD_CUES.contains(&at)
}

static COMPARED: AtomicU32 = AtomicU32::new(0);
static EQUAL: AtomicU32 = AtomicU32::new(0);
static SKIPPED: AtomicU32 = AtomicU32::new(0);
static DETAILED: AtomicU32 = AtomicU32::new(0);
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
        line += &format!(" car {car} {h:08x} speed {speed:.3} gear {gear};");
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
            if matches!(piece, StartPiece::Car(_)) && LOOKS.contains(&(4 * k)) {
                looks += 1;
                continue;
            }
            differing += 1;
            if detailed && DETAILED.fetch_add(1, Relaxed) < DETAILS {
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
    let compared = COMPARED.fetch_add(1, Relaxed) + 1;
    if differing == 0 {
        EQUAL.fetch_add(1, Relaxed);
        if looks != 0 {
            LOOKS_ONLY.fetch_add(1, Relaxed);
        }
    }
    if compared.is_multiple_of(SUMMARY_EVERY) || (differing != 0 && compared < SUMMARY_EVERY) {
        crate::program_log::log(&format!(
            "replay check: clock {clock}: {compared} frames compared, {} the same as recorded ({} of them with the cars lit otherwise, a look), {} skipped (not reached by our steps); this one {differing} dwords apart",
            EQUAL.load(Relaxed),
            LOOKS_ONLY.load(Relaxed),
            SKIPPED.load(Relaxed),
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
}
