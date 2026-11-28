//! A car's sound object brought up to date for the turn (the whole-number part of
//! `sound::car_engine_state`; the float inputs are the game crate's), and the engine sounds'
//! choices (`sound::revs_sound`, `throttle_sound`, `speed_sound` and `car_slot_sounds`).

use crate::Invalid;
use crate::audio::voices::{BASE_SAMPLES, PLAYER_COPIES};

/// The engine's sound state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum EngineState {
    /// No revs.
    #[default]
    Off,
    /// Revs up to 1000.
    Low,
    /// Revs above 1000.
    Running,
    /// Cut for a gear change.
    Cut,
}

impl EngineState {
    /// The state as the word the 1999 layout keeps it as.
    pub fn word(self) -> u32 {
        match self {
            EngineState::Off => 0,
            EngineState::Low => 1,
            EngineState::Running => 2,
            EngineState::Cut => 3,
        }
    }

    /// The state a layout word says (None: no state).
    pub fn from_word(word: u32) -> Option<Self> {
        match word {
            0 => Some(EngineState::Off),
            1 => Some(EngineState::Low),
            2 => Some(EngineState::Running),
            3 => Some(EngineState::Cut),
            _ => None,
        }
    }
}

/// Which way the throttle is going.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThrottleDirection {
    /// Not moving.
    #[default]
    Level,
    Up,
    Down,
}

impl ThrottleDirection {
    /// The direction as the word the 1999 layout keeps it as.
    pub fn word(self) -> u32 {
        match self {
            ThrottleDirection::Level => 0,
            ThrottleDirection::Up => 1,
            ThrottleDirection::Down => 2,
        }
    }

    /// The direction a layout word says (None: no direction).
    pub fn from_word(word: u32) -> Option<Self> {
        match word {
            0 => Some(ThrottleDirection::Level),
            1 => Some(ThrottleDirection::Up),
            2 => Some(ThrottleDirection::Down),
            _ => None,
        }
    }

    /// Whether going from `self` to `next` turns the throttle round (up then down, or down
    /// then up).
    fn turns_to(self, next: ThrottleDirection) -> bool {
        matches!(
            (self, next),
            (ThrottleDirection::Up, ThrottleDirection::Down)
                | (ThrottleDirection::Down, ThrottleDirection::Up)
        )
    }
}

/// A sound object's dwords the engine works on (what goes in and what comes out), with their
/// offsets in the object; the game crate takes them from the object and puts them back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Engine {
    /// A new revs reading came.
    pub new_revs: bool,
    /// The revs.
    pub revs: u32,
    /// The throttle.
    pub throttle: u32,
    /// The physics' gear-changed flag.
    pub gear_event: bool,
    /// In neutral.
    pub neutral: bool,
    /// The times of the last two readings.
    pub reading_times: [u32; 2],
    /// Their revs.
    pub reading_revs: [u32; 2],
    /// The gear.
    pub gear: u32,
    /// The gear when it last changed.
    pub last_gear: u32,
    /// Set with a gear change.
    pub gear_notice: u32,
    /// A hold-off, counted down to 0.
    pub countdown: u32,
    /// Whether the throttle's drop has been taken (the throttle-drop sound is armed once a lift).
    pub drop_latched: bool,
    /// The last direction.
    pub last_direction: ThrottleDirection,
    /// The engine's state.
    pub state: EngineState,
    /// The last state.
    pub last_state: EngineState,
    /// Follows the throttle.
    pub smooth_throttle: u32,
    /// The gap between the throttle and `smooth_throttle`.
    pub throttle_lead: u32,
    /// The turns going up.
    pub turns_up: u32,
    /// The throttle's direction.
    pub direction: ThrottleDirection,
    /// The turns going down.
    pub turns_down: u32,
    /// The sound of the timed slot the throttle's drop arms.
    pub drop_sound: u32,
    /// Whether that slot is asked to start.
    pub drop_start: bool,
    /// Whether the back-fire slot is asked to start.
    pub backfire_start: bool,
    /// Whether that slot is playing.
    pub backfire_playing: bool,
    /// That slot's volume.
    pub backfire_volume: u32,
    /// The back-fires' wait, counted down.
    pub backfire_wait: u32,
    /// Whether the gear change slot is asked to start.
    pub gear_slot_start: bool,
}

/// The request's place for the timed sounds: the object's first place less its second place,
/// each stored as an `f32` (one rounding of an exact `f64` difference).
pub fn place_behind(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|n| (f64::from(a[n]) - f64::from(b[n])) as f32)
}

/// The gear change's pitch factor: the request's factor times the object's pitch, as an
/// `f32`.
pub fn gear_pitch(factor: f32, pitch: f32) -> f32 {
    (f64::from(factor) * f64::from(pitch)) as f32
}

/// Kind bits: the gear change's cue, the back-fires.
pub(crate) const GEAR_CUE: u32 = 0x2000;
pub(crate) const BACK_FIRES: u32 = 0x1000;

/// The revs extrapolated, worked out before anything is written: the readings' rise over their gap
/// (held to 1000) times the time since the last, or None without one (a new reading, the revs held,
/// or a gap of 0). `hold` is asked only without a new reading. Refuses a quotient that does not
/// fit.
pub fn extrapolation(
    o: &Engine,
    clock: u32,
    hold: impl FnOnce() -> bool,
) -> Result<Option<u32>, Invalid> {
    if o.new_revs || hold() {
        return Ok(None);
    }
    let gap = o.reading_times[1].wrapping_sub(o.reading_times[0]);
    if gap == 0 {
        return Ok(None);
    }
    let gap = if gap as i32 > 1000 { 1000 } else { gap };
    let since = clock.wrapping_sub(o.reading_times[1]) as i32 as i64;
    let rise = o.reading_revs[1].wrapping_sub(o.reading_revs[0]) as i32 as i64;
    let quotient = since * rise / gap as i32 as i64;
    if quotient != quotient as i32 as i64 {
        return Err(Invalid(
            "a revs quotient that does not fit: the original's idiv traps",
        ));
    }
    Ok(Some(quotient as i32 as u32))
}

/// The readings: a new one kept (its time `clock`), else the revs extrapolated (at least 1000).
/// `change` is `extrapolation`'s.
pub fn readings(o: &mut Engine, clock: u32, change: Option<u32>) {
    if o.new_revs {
        o.reading_times[0] = o.reading_times[1];
        o.reading_times[1] = clock;
        o.reading_revs[0] = o.reading_revs[1];
        o.reading_revs[1] = o.revs;
        o.new_revs = false;
    } else if let Some(change) = change {
        let revs = change.wrapping_add(o.reading_revs[1]);
        o.revs = if (revs as i32) < 1000 { 1000 } else { revs };
    }
}

/// The state, the throttle followed, the gear and the back-fires (after the pitch inputs). `kind`
/// reads the sound kind's flags. Returns the gear change's cue: Some(clock & 0xF) when its
/// pitch is to be set.
pub fn state(o: &mut Engine, kind: impl Fn() -> u32, clock: u32) -> Option<u32> {
    o.last_state = o.state;
    o.state = match o.revs {
        0 => EngineState::Off,
        1..=1000 => EngineState::Low,
        _ => EngineState::Running,
    };
    if o.gear_event {
        o.gear_event = false;
        o.state = EngineState::Cut;
    }
    follow_throttle(o);
    let last = o.last_direction;
    o.last_direction = o.direction;
    if last.turns_to(o.direction) {
        o.countdown = o.countdown.wrapping_add(5);
    }
    let mut cue = None;
    // "No gear" is tested after a cue may have replaced the gear by the clock's low bits: with
    // a cue, no gear is when those are 0.
    let mut gear_or_cue = o.gear;
    if o.gear != o.last_gear {
        o.last_gear = o.gear;
        o.countdown = o.countdown.wrapping_add(7);
        if kind() & GEAR_CUE != 0
            && o.gear as i32 > 1
            && o.throttle_lead as i32 >= GEAR_CUE_MIN_LEAD
        {
            o.gear_slot_start = true;
            o.gear_notice = 1;
            gear_or_cue = clock & 0xF;
            cue = Some(gear_or_cue);
        }
    }
    o.neutral = gear_or_cue == 0;
    if kind() & BACK_FIRES != 0 {
        back_fires(o, &kind, clock);
    }
    if o.countdown != 0 {
        o.countdown = o.countdown.wrapping_sub(1);
    }
    cue
}

/// The smoothed throttle one step toward the throttle (up by a sixty-fourth of what is
/// left and one more, down by a hundred and twenty-eighth and one more, never past it),
/// the gap, the direction and the turns going each way.
fn follow_throttle(o: &mut Engine) {
    let throttle = o.throttle;
    let followed = o.smooth_throttle;
    let gap = throttle.wrapping_sub(followed);
    o.throttle_lead = gap;
    if gap == 0 {
        o.direction = ThrottleDirection::Level;
        if o.turns_up == 1 {
            o.turns_up = 2;
        }
        if o.turns_down == 1 {
            o.turns_down = 2;
        }
    } else if (throttle as i32) < (followed as i32) {
        o.turns_down = o.turns_down.wrapping_add(1);
        o.turns_up = 0;
        o.direction = ThrottleDirection::Down;
        o.smooth_throttle = followed.wrapping_sub(followed >> 7).wrapping_sub(1);
        if (o.smooth_throttle as i32) < (throttle as i32) {
            o.smooth_throttle = throttle;
        }
    } else {
        o.turns_up = o.turns_up.wrapping_add(1);
        o.turns_down = 0;
        o.direction = ThrottleDirection::Up;
        let step = 0x100u32.wrapping_sub(followed) >> 6;
        o.smooth_throttle = followed.wrapping_add(step).wrapping_add(1);
        if (o.smooth_throttle as i32) > (throttle as i32) {
            o.smooth_throttle = throttle;
        }
    }
}

/// The back-fires of a kind that has them: going up clears the back-fire slot; off the
/// throttle a wait counts down and, when it runs out, a back-fire starts (louder each
/// time, to 0x20) and the wait is set again; the throttle's drop arms a timed sound once.
fn back_fires(o: &mut Engine, kind: &impl Fn() -> u32, clock: u32) {
    if o.direction == ThrottleDirection::Up {
        o.backfire_start = false;
        o.backfire_playing = false;
        o.backfire_wait = 0;
        o.backfire_volume = 0;
    } else if o.smooth_throttle <= BACKFIRE_THROTTLE_LIMIT {
        let wait = o.backfire_wait.wrapping_sub(1);
        o.backfire_wait = wait;
        if (wait as i32) < 0 {
            let over = o.revs.wrapping_sub(0x7D0);
            let revs_steps = (if (over as i32) < 0 { 0 } else { over }) >> 9;
            o.backfire_wait = (clock & 3).wrapping_add(revs_steps).wrapping_add(1);
            o.backfire_start = true;
            let volume = o.backfire_volume.wrapping_add(8);
            o.backfire_volume = if volume as i32 > BACKFIRE_MAX_VOLUME {
                BACKFIRE_MAX_VOLUME as u32
            } else {
                volume
            };
        }
    }
    if o.direction == ThrottleDirection::Up {
        o.drop_latched = false;
    } else if !o.drop_latched
        && o.direction == ThrottleDirection::Down
        && (o.throttle_lead as i32) < DROP_LEAD
    {
        if o.revs >= DROP_MIN_REVS {
            o.drop_sound = kind() & 0xFFF;
            o.drop_start = true;
        }
        o.drop_latched = true;
    }
}

/// A gear cue needs the throttle's lead over its follower at least this far.
const GEAR_CUE_MIN_LEAD: i32 = 0x32;
/// A back-fire waits only while the smoothed throttle is at or below this.
const BACKFIRE_THROTTLE_LIMIT: u32 = 0xF0;
/// The loudest a back-fire gets.
const BACKFIRE_MAX_VOLUME: i32 = 0x20;
/// The throttle's lead under which a drop is heard (it fell this far below its follower).
const DROP_LEAD: i32 = -0x14;
/// The revs a drop sound needs.
const DROP_MIN_REVS: u32 = 0xFA0;

/// The throttle as a float over 256: `from_int`'s bits with the exponent less 8
/// (none for 0).
pub fn over_256(float_bits: u32) -> u32 {
    if float_bits & 0x7FFF_FFFF != 0 {
        float_bits.wrapping_sub(0x400_0000)
    } else {
        float_bits
    }
}

/// The engine sound of a player's car whose object's offset is `offset` (the player's number),
/// from the base sound of the set: the first two players' are the base and the next sample
/// record, each further pair's the copies of those two in a block of its own
/// (`PLAYER_COPIES`), so that each car's engine has a voice of its own.
pub fn player_sound(offset: u32, base: u32) -> u32 {
    match offset {
        0 | 1 => base.wrapping_add(offset),
        _ => BASE_SAMPLES
            .wrapping_add((offset / 2 - 1).wrapping_mul(PLAYER_COPIES))
            .wrapping_add(base)
            .wrapping_add(offset & 1),
    }
}

/// `sound::revs_sound`: the sound of a car whose object's +0 is `object`, from the base
/// sound of its set: a computer's car (+0 negative) has two (bit 0 of +0), a player's
/// `player_sound`.
pub fn revs_sound_number(object: u32, base: u32) -> u32 {
    if (object as i32) < 0 {
        (object & 1).wrapping_add(base)
    } else {
        player_sound(object, base)
    }
}

/// A computer's car (its object's +0 negative): no throttle or speed sound.
pub fn computers(object: u32) -> bool {
    (object as i32) < 0
}

/// `sound::revs_sound` and `sound::throttle_sound`: the sound is stopped in engine state
/// 0 (no revs) or 3 (cut).
pub fn revs_stopped(state: EngineState) -> bool {
    matches!(state, EngineState::Off | EngineState::Cut)
}

/// `sound::speed_sound`: the sound is stopped in engine state 0 or 1, in neutral
/// (1), while held off or off the ground; each asked in that order, only
/// while the ones before did not stop it.
pub fn speed_stopped(
    state: EngineState,
    neutral: impl FnOnce() -> bool,
    held_off: impl FnOnce() -> u32,
    airborne: impl FnOnce() -> bool,
) -> bool {
    matches!(state, EngineState::Off | EngineState::Low)
        || neutral()
        || held_off() != 0
        || airborne()
}

/// One of a race sound object's timed slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimedSlot {
    /// The object's seven listed slots, by their place in the list.
    Listed(usize),
    /// The gear change's sound.
    Gear,
    /// The slot played at the car's second place.
    SecondPlace,
    /// The slot played at the car's place after the listed ones.
    Last,
}

/// `sound::car_slot_sounds`: the object's timed slots played at the car's place, in
/// order (the first four only for a car whose own-view flag is 0); then the last slot at the
/// car's second place.
pub fn placed_slots(own_view: bool) -> Vec<TimedSlot> {
    let mut slots = Vec::new();
    if own_view {
        slots.extend([
            TimedSlot::Listed(1),
            TimedSlot::Listed(0),
            TimedSlot::Listed(2),
            TimedSlot::Listed(3),
        ]);
    }
    slots.extend([TimedSlot::Last, TimedSlot::Listed(4)]);
    slots
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn players_sounds() {
        assert_eq!(player_sound(0, 0x10), 0x10);
        assert_eq!(player_sound(1, 0x10), 0x11);
        assert_eq!(player_sound(2, 0x10), BASE_SAMPLES + 0x10);
        assert_eq!(player_sound(3, 0x10), BASE_SAMPLES + 0x11);
        assert_eq!(player_sound(4, 0x10), BASE_SAMPLES + PLAYER_COPIES + 0x10);
        assert_eq!(
            player_sound(7, 0x10),
            BASE_SAMPLES + 2 * PLAYER_COPIES + 0x11
        );
        assert_eq!(revs_sound_number(0xFFFF_FFFF, 0x20), 0x21);
        assert_eq!(revs_sound_number(3, 0x20), BASE_SAMPLES + 0x21);
    }

    #[test]
    fn revs() {
        let mut o = Engine {
            reading_times: [100, 120],
            reading_revs: [2000, 2500],
            ..Engine::default()
        };
        let r = extrapolation(&o, 140, || false).unwrap();
        assert_eq!(r, Some(500));
        readings(&mut o, 140, r);
        assert_eq!(o.revs, 3000);
        assert_eq!(extrapolation(&o, 140, || true).unwrap(), None);
        o.reading_revs[0] = 0;
        o.reading_revs[1] = 0x7FFF_FFFF;
        assert!(extrapolation(&o, 0x8000_0005, || false).is_err());
        o.new_revs = true;
        o.revs = 4321;
        readings(&mut o, 7, None);
        assert_eq!(
            (o.reading_times[1], o.reading_revs[1], o.new_revs),
            (7, 4321, false)
        );
    }

    #[test]
    fn states() {
        let mut o = Engine {
            revs: 4500,
            throttle: 0x10,
            smooth_throttle: 0x80,
            last_direction: ThrottleDirection::Up,
            gear: 3,
            backfire_wait: 0,
            ..Engine::default()
        };
        let cue = state(&mut o, || BACK_FIRES | GEAR_CUE | 0x123, 0x37);
        // Going down: 0x80 - (0x80 >> 7) - 1, still above the throttle.
        assert_eq!(o.smooth_throttle, 0x7E);
        assert_eq!(
            (o.direction, o.state),
            (ThrottleDirection::Down, EngineState::Running)
        );
        // Up then down: +5, then the gear's +7, less one.
        assert_eq!(o.countdown, 11);
        // The gap -0x70 is not at least 0x32: no cue.
        assert_eq!(cue, None);
        // A back-fire: (0x37 & 3) + ((4500 - 2000) >> 9) + 1 = 3 + 4 + 1.
        assert_eq!(
            (o.backfire_wait, o.backfire_start, o.backfire_volume),
            (8, true, 8)
        );
        assert_eq!(
            (o.drop_sound, o.drop_start, o.drop_latched),
            (0x123, true, true)
        );
        let mut o = Engine {
            throttle: 0x80,
            gear: 2,
            ..Engine::default()
        };
        assert_eq!(state(&mut o, || GEAR_CUE, 0x2B), Some(0xB));
        assert_eq!(
            (o.gear_slot_start, o.gear_notice, o.neutral),
            (true, 1, false)
        );
        assert_eq!(over_256(0x4380_0000), 0x3F80_0000);
        assert_eq!(over_256(0x8000_0000), 0x8000_0000);
    }

    #[test]
    fn engine_sounds() {
        assert_eq!(revs_sound_number(0x8000_0003, 10), 11);
        assert_eq!(revs_sound_number(1, 10), 11);
        assert!(computers(0xFFFF_FFFF) && !computers(0));
        assert!(revs_stopped(EngineState::Cut) && !revs_stopped(EngineState::Low));
        assert!(speed_stopped(
            EngineState::Low,
            || unreachable!(),
            || 0,
            || false
        ));
        assert!(!speed_stopped(
            EngineState::Running,
            || false,
            || 0,
            || false
        ));
        assert!(speed_stopped(EngineState::Running, || false, || 0, || true));
        assert_eq!(placed_slots(false), [TimedSlot::Last, TimedSlot::Listed(4)]);
        assert_eq!(placed_slots(true).len(), 6);
    }

    #[test]
    fn states_and_directions_keep_their_layout_words() {
        for word in 0..4 {
            assert_eq!(
                EngineState::from_word(word).map(EngineState::word),
                Some(word)
            );
        }
        assert_eq!(EngineState::from_word(4), None);
        for word in 0..3 {
            assert_eq!(
                ThrottleDirection::from_word(word).map(ThrottleDirection::word),
                Some(word)
            );
        }
        assert_eq!(ThrottleDirection::from_word(3), None);
        use ThrottleDirection::{Down, Level, Up};
        assert!(Up.turns_to(Down) && Down.turns_to(Up));
        assert!(!Up.turns_to(Up) && !Level.turns_to(Down) && !Down.turns_to(Level));
    }

    #[test]
    fn gear_floats() {
        assert_eq!(
            place_behind([3.0, 1.5, -2.0], [1.0, 2.0, 0.25]),
            [2.0, -0.5, -2.25]
        );
        assert_eq!(gear_pitch(0.75, 0.875), 0.65625);
        assert_eq!(
            place_behind([1.0e30, 1.0, 0.0], [-1.0e-30, 0.0, 0.0])[0],
            1.0e30
        );
    }
}
