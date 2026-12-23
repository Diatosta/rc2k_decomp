//! The game's clock at a chosen speed: N game seconds to each wall second, changed at any moment
//! without the clock jumping (the debug window's "game speed", and `RC2K_SPEED` as its start).

/// The speeds the debug window offers, in whole steps.
pub const MIN_SPEED: u32 = 1;
pub const MAX_SPEED: u32 = 16;

/// A speed brought to the debug window's range.
pub fn clamp_speed(speed: u32) -> u32 {
    speed.clamp(MIN_SPEED, MAX_SPEED)
}

/// The next speed up for a key that cycles them: doubled, back to the slowest after the fastest.
pub fn cycled_speed(speed: u32) -> u32 {
    if speed >= MAX_SPEED {
        MIN_SPEED
    } else {
        clamp_speed(speed.saturating_mul(2))
    }
}

/// A clock running `speed` times the wall clock. A change of speed starts from the game time the
/// clock last gave: later readings continue from it, never back and never with a jump.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeedClock {
    speed: u32,
    /// The wall time (microseconds from the clock's start) the speed has run from, and the game
    /// time then.
    wall_anchor: u128,
    game_anchor: u128,
    /// The latest wall time read.
    last_wall: u128,
}

impl SpeedClock {
    /// A clock at `speed` from its start (a speed of 0 is taken as 1).
    pub const fn new(speed: u32) -> Self {
        Self {
            speed: if speed == 0 { 1 } else { speed },
            wall_anchor: 0,
            game_anchor: 0,
            last_wall: 0,
        }
    }

    /// The speed now.
    pub const fn speed(&self) -> u32 {
        self.speed
    }

    /// The game time, in microseconds, at the wall time `wall` (microseconds from the start). A
    /// wall time before one already read counts as that one.
    pub fn game_micros(&mut self, wall: u128) -> u128 {
        self.last_wall = self.last_wall.max(wall);
        self.last_game_micros()
    }

    /// The game time, in microseconds, at the latest wall time read.
    pub const fn last_game_micros(&self) -> u128 {
        self.game_anchor + (self.last_wall - self.wall_anchor) * self.speed as u128
    }

    /// The speed changed from the wall time last read (a speed of 0 is taken as 1).
    pub fn set_speed(&mut self, speed: u32) {
        self.game_anchor = self.last_game_micros();
        self.wall_anchor = self.last_wall;
        self.speed = speed.max(1);
    }
}

/// A wait of `milliseconds` of the game's time, in wall microseconds at `speed`.
pub fn wall_micros(milliseconds: u32, speed: u32) -> u64 {
    u64::from(milliseconds) * 1000 / u64::from(speed.max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_at_one_is_the_wall_clock() {
        let mut clock = SpeedClock::new(1);
        assert_eq!(clock.game_micros(0), 0);
        assert_eq!(clock.game_micros(12_345), 12_345);
    }

    #[test]
    fn a_start_speed_runs_from_the_start() {
        let mut clock = SpeedClock::new(8);
        assert_eq!(clock.game_micros(1_000), 8_000);
    }

    #[test]
    fn a_change_of_speed_does_not_jump() {
        let mut clock = SpeedClock::new(1);
        assert_eq!(clock.game_micros(1_000_000), 1_000_000);
        clock.set_speed(8);
        // The next reading continues from where the clock was.
        assert_eq!(clock.game_micros(1_000_000), 1_000_000);
        assert_eq!(clock.game_micros(1_500_000), 1_000_000 + 8 * 500_000);
        clock.set_speed(1);
        assert_eq!(clock.game_micros(1_500_000), 5_000_000);
        assert_eq!(clock.game_micros(2_000_000), 5_500_000);
    }

    #[test]
    fn several_changes_in_a_row_keep_the_time() {
        let mut clock = SpeedClock::new(2);
        assert_eq!(clock.game_micros(100), 200);
        for speed in [4, 16, 1, 3] {
            clock.set_speed(speed);
        }
        assert_eq!(clock.game_micros(100), 200);
        assert_eq!(clock.game_micros(110), 230);
    }

    #[test]
    fn the_clock_never_goes_back() {
        let mut clock = SpeedClock::new(4);
        assert_eq!(clock.game_micros(500), 2_000);
        assert_eq!(clock.game_micros(100), 2_000);
        clock.set_speed(2);
        assert_eq!(clock.game_micros(100), 2_000);
        assert_eq!(clock.game_micros(600), 2_200);
    }

    #[test]
    fn speeds_are_whole_steps_from_one_to_sixteen() {
        assert_eq!(clamp_speed(0), 1);
        assert_eq!(clamp_speed(5), 5);
        assert_eq!(clamp_speed(99), 16);
        let mut speed = 1;
        let mut seen = vec![speed];
        for _ in 0..5 {
            speed = cycled_speed(speed);
            seen.push(speed);
        }
        assert_eq!(seen, [1, 2, 4, 8, 16, 1]);
        assert_eq!(cycled_speed(3), 6);
        assert_eq!(cycled_speed(12), 16);
    }

    #[test]
    fn waits_shorten_with_the_speed() {
        assert_eq!(wall_micros(10, 1), 10_000);
        assert_eq!(wall_micros(10, 8), 1_250);
        assert_eq!(wall_micros(10, 0), 10_000);
    }
}
