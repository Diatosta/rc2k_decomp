//! What one call of an interface program may use, and what the game does about a program that
//! goes over. The numbers are the game's; a program cannot ask for more, and nothing here depends
//! on the clock of the machine except the clock limit itself, which is only ever a stop for a
//! call that has run away.
//!
//! The policy has no silent step: a program that traps, runs out of memory, fails its set-up or
//! gives what the interface does not take for an event that is not a frame is stopped at once; a
//! HUD frame that runs over or draws wrongly is skipped (and counted), and a program that does it
//! `BAD_FRAMES_TO_STOP` times in `BAD_FRAME_WINDOW` frames is stopped. Stopped means the mod's
//! programs are off until the mods are read again, with a notice that names the mod.

use rc2k_program::event::Event;
use rc2k_program::limits::{
    HUD_FUEL_PER_CALL, HUD_MILLIS_PER_CALL, INIT_FUEL, INIT_MILLIS, INTERFACE_FUEL_PER_CALL,
    INTERFACE_MEMORY_BYTES, INTERFACE_MILLIS_PER_CALL, MAX_HUD_OUTPUT_BYTES,
    MAX_INTERFACE_OUTPUT_BYTES,
};
use std::collections::VecDeque;
use std::time::Duration;

/// The memory an interface program's instance may grow to.
pub const MEMORY_BYTES: u64 = INTERFACE_MEMORY_BYTES;

/// What one call may use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallLimits {
    /// Instructions the interpreter counts.
    pub fuel: u64,
    /// The clock from the call's start to its end.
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

/// How many bad frames in the window stop a program.
pub const BAD_FRAMES_TO_STOP: usize = 3;
/// The number of HUD calls the bad frames are counted in.
pub const BAD_FRAME_WINDOW: u64 = 120;

/// What a call came to, as the policy sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Done and checked.
    Fine,
    /// A frame to skip: over its budget or drawing something the checks refuse. Only a HUD frame
    /// is forgiven this; any other event stops the program.
    Bad(String),
    /// A trap, memory that ran out, a refused set-up or a host fault: stops the program whatever
    /// the event.
    Fatal(String),
}

/// What the game does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    Keep,
    /// Skip this frame's drawing (the previous list is not reused).
    Skip,
    /// The program is stopped, for this reason.
    Stop(String),
}

/// The record of one program's calls.
#[derive(Debug, Default)]
pub struct Health {
    /// HUD calls so far.
    frames: u64,
    /// The call numbers of the bad frames still inside the window.
    bad: VecDeque<u64>,
}

impl Health {
    pub fn new() -> Self {
        Self::default()
    }

    /// How many bad frames are inside the window now.
    pub fn bad_frames(&self) -> usize {
        self.bad.len()
    }

    /// The call of `event` came to `outcome`.
    pub fn record(&mut self, event: Event, outcome: Outcome) -> Verdict {
        let hud = event == Event::HudFrame;
        if hud {
            self.frames += 1;
        }
        match outcome {
            Outcome::Fine => Verdict::Keep,
            Outcome::Fatal(why) => Verdict::Stop(why),
            Outcome::Bad(why) if !hud => Verdict::Stop(why),
            Outcome::Bad(why) => {
                self.bad.push_back(self.frames);
                while self
                    .bad
                    .front()
                    .is_some_and(|&n| self.frames - n >= BAD_FRAME_WINDOW)
                {
                    self.bad.pop_front();
                }
                if self.bad.len() >= BAD_FRAMES_TO_STOP {
                    Verdict::Stop(format!(
                        "{BAD_FRAMES_TO_STOP} of its last {BAD_FRAME_WINDOW} HUD calls were refused, the last because it {why}"
                    ))
                } else {
                    Verdict::Skip
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bad() -> Outcome {
        Outcome::Bad("ran too long".into())
    }

    #[test]
    fn a_hud_frame_is_forgiven_until_the_third_in_the_window() {
        let mut h = Health::new();
        assert_eq!(h.record(Event::HudFrame, bad()), Verdict::Skip);
        for _ in 0..50 {
            assert_eq!(h.record(Event::HudFrame, Outcome::Fine), Verdict::Keep);
        }
        assert_eq!(h.record(Event::HudFrame, bad()), Verdict::Skip);
        assert_eq!(h.bad_frames(), 2);
        let Verdict::Stop(why) = h.record(Event::HudFrame, bad()) else {
            panic!("the third bad frame stops the program");
        };
        assert!(why.contains("3 of its last 120 HUD calls"), "{why}");
    }

    #[test]
    fn bad_frames_far_apart_are_forgotten() {
        let mut h = Health::new();
        for _ in 0..20 {
            assert_eq!(h.record(Event::HudFrame, bad()), Verdict::Skip, "{h:?}");
            for _ in 0..BAD_FRAME_WINDOW {
                h.record(Event::HudFrame, Outcome::Fine);
            }
            assert_eq!(h.bad_frames(), 1);
        }
    }

    #[test]
    fn anything_but_a_hud_frame_stops_at_the_first_bad_call_and_a_fault_always_does() {
        for event in [Event::MenuEntries, Event::MenuPick, Event::PageBuild] {
            assert!(matches!(
                Health::new().record(event, bad()),
                Verdict::Stop(_)
            ));
        }
        for event in Event::ALL {
            assert_eq!(
                Health::new().record(event, Outcome::Fatal("trapped".into())),
                Verdict::Stop("trapped".into())
            );
            assert_eq!(Health::new().record(event, Outcome::Fine), Verdict::Keep);
        }
    }

    #[test]
    fn the_limits_are_the_designs_and_a_frame_is_the_smallest() {
        assert_eq!(limits_of(Event::HudFrame).fuel, 400_000);
        assert!(limits_of(Event::HudFrame).output < limits_of(Event::MenuPick).output);
        assert!(limits_of(Event::HudFrame).fuel < limits_of(Event::MenuPick).fuel);
        const { assert!(MENU_LIMITS.fuel < INIT_LIMITS.fuel) };
    }
}
