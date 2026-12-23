//! The game's clock speed: N game seconds to each wall second (`rc2k_core::system::game_speed`),
//! 1 unless a test run starts faster (`RC2K_SPEED`) or the debug window changes it, at any moment
//! and without the clock jumping. The platform's millisecond clock and the frame waits read it
//! (`platform_link`), and so do the game's own sleeps (`clock::sleep`).

use rc2k_core::system::game_speed::SpeedClock;
use std::sync::{LazyLock, Mutex, MutexGuard};

static CLOCK: LazyLock<Mutex<SpeedClock>> =
    LazyLock::new(|| Mutex::new(SpeedClock::new(crate::remote::starting_speed())));

fn clock() -> MutexGuard<'static, SpeedClock> {
    CLOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// The speed now.
pub fn speed() -> u32 {
    clock().speed()
}

/// The game's clock from now on at `speed` times the wall clock's.
#[cfg_attr(
    not(debug_ui),
    allow(dead_code, reason = "only the debug window changes the speed")
)]
pub fn set_speed(speed: u32) {
    let mut clock = clock();
    let before = clock.speed();
    clock.set_speed(speed);
    if clock.speed() != before {
        crate::program_log::log(&format!(
            "clock: game speed {before}x -> {}x at game time {} ms",
            clock.speed(),
            clock.last_game_micros() / 1000
        ));
    }
}

/// The game's milliseconds in `elapsed` of the wall clock since its start.
pub fn scaled_millis(elapsed: std::time::Duration) -> u128 {
    clock().game_micros(elapsed.as_micros()) / 1000
}

/// A wait of `milliseconds` of the game's time, in wall microseconds at the speed now.
pub fn wall_micros(milliseconds: u32) -> u64 {
    rc2k_core::system::game_speed::wall_micros(milliseconds, speed())
}
