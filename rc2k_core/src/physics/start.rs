//! The work car's start: the time counted once the start is behind, the car marked as got going,
//! a jump start's penalty, the start's count down and the stuck car put back.

use super::notices::Notice;
use crate::race::cars::DriverKind;

/// The work copy's start fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CarStart {
    /// The start timer.
    pub timer: u32,
    /// Set once the car is in gear.
    pub held: bool,
    /// The jump start's count down.
    pub count: u32,
    /// The car's time.
    pub time: u32,
    /// The start's count down.
    pub countdown: u32,
    /// The car has got going.
    pub started: u32,
    /// Finished.
    pub finished: bool,
    /// The grades' mode (0 or -1 while racing).
    pub state: u32,
    /// Set once the car moves.
    pub moving: bool,
}

/// When the start timer is past the start.
const START: u32 = 0x320;
/// The jump start's count down and its penalty on the time.
const PENALTY_COUNT: u32 = 500;
const PENALTY: u32 = 1000;
/// The notices shown: the jump start, and the car put back.
pub(crate) const JUMP_START_NOTICE: u32 = 0xCC;
pub(crate) const PUT_BACK_NOTICE: u32 = super::notices::GET_READY_NOTICE;

/// What the false-start check did: the timer when it was compared, and whether the car is
/// to be put back at its start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FalseStart {
    pub timer: Option<u32>,
    pub put_back: bool,
}

/// What the start's count down did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartCount {
    /// Finished: nothing.
    Stopped,
    /// The timer less 0x320: before the start, or no count left.
    Waiting(u32),
    /// The count down went one down: its hundreds and the rest, and whether a beep is due
    /// (a whole hundred, 8 or less).
    Counted {
        hundreds: u32,
        rest: u32,
        beep: bool,
    },
}

/// The stuck count at which the car is put back on the line.
pub(crate) const STUCK_LIMIT: u32 = 700;

/// With no driver or the computer driving, the stuck count is 0; else it goes up, and at 700 or
/// more (unsigned) the car is to be put back on the line.
pub fn stuck_tick(driver: DriverKind, stuck: &mut u32) -> bool {
    if matches!(driver, DriverKind::Computer | DriverKind::Empty) {
        *stuck = 0;
        return false;
    }
    *stuck = stuck.wrapping_add(1);
    *stuck >= STUCK_LIMIT
}

/// A network race's computer driver's car is stuck below this speed (metres a second) while its
/// wheels are on the ground: it pushes against a hay bale, a wall or another car and does not
/// move. A car that is slow but moves on is above it.
pub const BOT_STUCK_SPEED: f32 = 2.0;

/// What a network race's computer driver's car did in a step, for `bot_stuck_tick`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BotStep {
    /// The race's run is on (the count down is over: `RESET_FROM` steps).
    pub running: bool,
    /// The car has finished the stage and stands still as it should.
    pub finished: bool,
    /// The driven wheels are off the ground: it lies on its side or roof, or hangs.
    pub wheels_off: bool,
    /// The length of the car's velocity.
    pub speed: f32,
}

/// The network race's rule for a computer driver's car: the arcade and a single machine leave a
/// stuck or rolled one where it lies (`stuck_tick` holds its count at 0), but in a network
/// race the same count as a player's goes up for it, by the steps in a row it is turned over (a
/// player's rule: the count is held at 0 while the driven wheels are on the ground) or it does
/// not move (below `BOT_STUCK_SPEED`), and at `STUCK_LIMIT` the car is to be put back on the
/// line as a player's is (the count then starts again). `stuck` is the count kept between steps.
pub fn bot_stuck_tick(stuck: &mut u32, step: BotStep) -> bool {
    let slow = step.speed.is_nan() || step.speed < BOT_STUCK_SPEED;
    if !step.running || step.finished || !(step.wheels_off || slow) {
        *stuck = 0;
        return false;
    }
    *stuck = stuck.wrapping_add(1);
    if *stuck >= STUCK_LIMIT {
        *stuck = 0;
        return true;
    }
    false
}

impl CarStart {
    /// Unless finished, once the timer is past the start the count down goes one down.
    pub fn count_down_start(&mut self) -> StartCount {
        if self.finished {
            return StartCount::Stopped;
        }
        let past = self.timer.wrapping_sub(START);
        if (past as i32) < 0 || self.countdown == 0 {
            return StartCount::Waiting(past);
        }
        self.countdown -= 1;
        let (hundreds, rest) = (self.countdown / 100, self.countdown % 100);
        StartCount::Counted {
            hundreds,
            rest,
            beep: hundreds <= 8 && rest == 0,
        }
    }

    /// With the state 0 or -1 and no count down, once past the start (signed) and not finished,
    /// the time goes up by one.
    pub fn count_start_second(&mut self) -> Option<u32> {
        if (self.state != u32::MAX && self.state != 0) || self.count != 0 {
            return None;
        }
        let past = self.timer.wrapping_sub(START);
        if (past as i32) >= 0 && !self.finished {
            self.time = self.time.wrapping_add(1);
        }
        Some(past)
    }

    /// The car is marked started once it moves.
    pub fn mark_started(&mut self) {
        if self.started == 0 && self.moving {
            self.started = 1;
        }
    }

    /// `held` is set once in gear; held with no count down and the timer before the start
    /// starts the count down at 500 with the jump start's notice; each call the count goes
    /// down, and on reaching 0 the time takes the penalty, the timer and `held` go, and the
    /// notice says the car is put back.
    pub fn false_start(&mut self, gear: i32, notice: &mut Notice) -> FalseStart {
        let mut done = FalseStart::default();
        if !self.held && gear != 0 {
            self.held = true;
        }
        if self.held && self.count == 0 {
            done.timer = Some(self.timer);
            if (self.timer.wrapping_sub(START) as i32) < 0 {
                self.count = PENALTY_COUNT;
                notice.id = JUMP_START_NOTICE;
                notice.second_time = 0;
                notice.time = u32::MAX;
            }
        }
        if self.count != 0 {
            self.count = self.count.wrapping_sub(1);
            if self.count == 0 {
                self.time = self.time.wrapping_add(PENALTY);
                self.timer = 0;
                self.held = false;
                notice.second_time = 0;
                notice.time = 300;
                notice.last = 0;
                notice.id = PUT_BACK_NOTICE;
                notice.counter = 0;
                notice.shown = false;
                done.put_back = true;
            }
        }
        done
    }
}

#[cfg(test)]
mod tests;
