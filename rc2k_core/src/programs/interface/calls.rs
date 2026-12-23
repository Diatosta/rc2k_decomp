//! What one call of an interface program may use, and what the game does about a program that
//! goes over. The numbers are the game's; a program cannot ask for more, and nothing here depends
//! on the clock of the machine except the clock limit itself, which is only ever a stop for a
//! call that has run away.
//!
//! The policy has no silent step: a call of a menu, a page or a race's news that fails in any way
//! stops the program at once (its mod's programs are off until the mods are read again, with a
//! notice that names the mod). A call of a piece the game calls again and again on its own (a HUD
//! piece, a handler of an editor mode) counts against that piece alone, which is switched off when
//! it fails too often (`programs::pieces`).

use rc2k_program::event::Event;
use rc2k_program::limits::{
    HUD_FUEL_PER_CALL, HUD_MILLIS_PER_CALL, INIT_FUEL, INIT_MILLIS, INTERFACE_FUEL_PER_CALL,
    INTERFACE_MEMORY_BYTES, INTERFACE_MILLIS_PER_CALL, MAX_HUD_OUTPUT_BYTES,
    MAX_INTERFACE_OUTPUT_BYTES,
};
use std::time::Duration;

/// The memory an interface program's instance may grow to.
pub const MEMORY_BYTES: u64 = INTERFACE_MEMORY_BYTES;

/// What one call may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallLimits {
    /// Instructions the interpreter counts.
    pub fuel: u64,
    /// The processor time the thread that runs the call may give it.
    pub time: Duration,
    /// The bytes of the output block.
    pub output: usize,
}

/// The set-up (`rc2k_init`): queries and registrations, once per instance.
pub const INIT_LIMITS: CallLimits = CallLimits {
    fuel: INIT_FUEL,
    time: Duration::from_millis(INIT_MILLIS as u64),
    output: MAX_INTERFACE_OUTPUT_BYTES,
};

/// A menu or page call, or a race's news: every interface event but a HUD frame.
const MENU_LIMITS: CallLimits = CallLimits {
    fuel: INTERFACE_FUEL_PER_CALL,
    time: Duration::from_millis(INTERFACE_MILLIS_PER_CALL as u64),
    output: MAX_INTERFACE_OUTPUT_BYTES,
};

/// A HUD frame.
const HUD_LIMITS: CallLimits = CallLimits {
    fuel: HUD_FUEL_PER_CALL,
    time: Duration::from_millis(HUD_MILLIS_PER_CALL as u64),
    output: MAX_HUD_OUTPUT_BYTES,
};

/// The limits of a call for `event`.
pub const fn limits_of(event: Event) -> CallLimits {
    match event {
        Event::HudFrame => HUD_LIMITS,
        _ => MENU_LIMITS,
    }
}

/// What a call came to, as the policy sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Done and checked.
    Fine,
    /// Over its budget, an answer the checks refuse, a handler that gave up: a piece is forgiven
    /// a few of these; any other call stops the program.
    Bad(String),
    /// A trap, memory that ran out, a refused set-up or a host fault: switches a piece off at once,
    /// and stops the program for any other call.
    Fatal(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_are_the_designs_and_a_frame_is_the_smallest() {
        assert_eq!(limits_of(Event::HudFrame).fuel, 400_000);
        assert!(limits_of(Event::HudFrame).output < limits_of(Event::MenuPick).output);
        assert!(limits_of(Event::HudFrame).fuel < limits_of(Event::MenuPick).fuel);
        const { assert!(MENU_LIMITS.fuel < INIT_LIMITS.fuel) };
    }
}
