//! The pieces of a program: what the game calls again and again on its own, and can switch off
//! one at a time: a HUD piece, a handler of an editor mode.
//!
//! A piece's own failures (a call past its allowance of instructions or time, an answer the game
//! refuses, a handler that gives up, a trap) count against that piece alone. A piece that fails too
//! often, or traps once, is switched off until the mods are read again; its program and the rest of
//! it (menus, pages, the other pieces, its editor modes) go on.
//!
//! A HUD piece also has a reserve of instructions ([`FuelReserve`]) and a watch on what its calls
//! cost ([`OverWatch`]), which tells the mod's author when they are steadily over a call's
//! allowance, before the reserve runs dry.

use crate::programs::interface::calls::Outcome;
use rc2k_program::limits::{
    EDITOR_FAILURE_WINDOW_CALLS, EDITOR_FAILURES_TO_STOP, HUD_FAILURE_WINDOW_CALLS,
    HUD_FAILURES_TO_STOP, HUD_FUEL_PER_CALL, HUD_FUEL_RESERVE, HUD_FUEL_RESERVE_AFTER_RESTART,
    HUD_RESERVE_RUNS_DRY_TO_STOP,
};
use std::collections::VecDeque;
use std::fmt;

/// The last calls of one piece: whether each failed.
#[derive(Clone, Debug)]
pub struct FailureWindow {
    last: VecDeque<bool>,
    size: usize,
    to_stop: usize,
}

impl FailureWindow {
    /// `to_stop` failures among the last `size` calls switch the piece off.
    pub fn new(size: u32, to_stop: u32) -> Self {
        Self {
            last: VecDeque::with_capacity(size as usize),
            size: size as usize,
            to_stop: to_stop as usize,
        }
    }

    /// The window of a handler of an editor mode.
    pub fn editor() -> Self {
        Self::new(EDITOR_FAILURE_WINDOW_CALLS, EDITOR_FAILURES_TO_STOP)
    }

    /// The window of a HUD piece.
    pub fn hud() -> Self {
        Self::new(HUD_FAILURE_WINDOW_CALLS, HUD_FAILURES_TO_STOP)
    }

    /// Counts a call; true when the piece has now failed too often and is to be switched off.
    pub fn record(&mut self, failed: bool) -> bool {
        if self.last.len() == self.size {
            self.last.pop_front();
        }
        self.last.push_back(failed);
        self.failures() >= self.to_stop
    }

    /// The failed calls inside the window.
    pub fn failures(&self) -> usize {
        self.last.iter().filter(|&&f| f).count()
    }
}

/// A HUD piece's reserve of instructions (`HUD_FUEL_RESERVE`): a call may run its own allowance
/// and what the reserve holds, and gives back what it leaves of its allowance. So the piece's calls
/// average no more than `HUD_FUEL_PER_CALL` instructions, and one of them may do a larger job once
/// in a while.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FuelReserve {
    left: u64,
    /// The times it ran dry since it was last full.
    dry: u32,
}

impl Default for FuelReserve {
    fn default() -> Self {
        Self::full()
    }
}

impl FuelReserve {
    /// The reserve of a program that starts: full.
    pub const fn full() -> Self {
        Self {
            left: HUD_FUEL_RESERVE,
            dry: 0,
        }
    }

    /// What it holds.
    pub const fn left(&self) -> u64 {
        self.left
    }

    /// The instructions the next HUD call may run.
    pub const fn allowance(&self) -> u64 {
        HUD_FUEL_PER_CALL + self.left
    }

    /// A HUD call finished having run `used` instructions. Whether it took from the reserve (it
    /// ran more than a call's own allowance).
    pub fn spent(&mut self, used: u64) -> bool {
        if used > HUD_FUEL_PER_CALL {
            self.left = self.left.saturating_sub(used - HUD_FUEL_PER_CALL);
            true
        } else {
            self.left = (self.left + (HUD_FUEL_PER_CALL - used)).min(HUD_FUEL_RESERVE);
            if self.left == HUD_FUEL_RESERVE {
                self.dry = 0;
            }
            false
        }
    }

    /// A HUD call was stopped for running out of instructions: it ran the call's allowance and the
    /// whole reserve. Whether the reserve has now run dry `HUD_RESERVE_RUNS_DRY_TO_STOP` times
    /// since it was last full.
    pub fn ran_dry(&mut self) -> bool {
        self.left = 0;
        self.dry += 1;
        self.dry >= HUD_RESERVE_RUNS_DRY_TO_STOP
    }

    /// The piece's program was made again (it lost its memory, and does its once-only work again):
    /// the reserve holds at least `HUD_FUEL_RESERVE_AFTER_RESTART`. The times it ran dry are kept.
    pub fn restarted(&mut self) {
        self.left = self.left.max(HUD_FUEL_RESERVE_AFTER_RESTART);
    }
}

/// The calls a HUD piece's costs are watched over.
pub const OVER_WATCH_CALLS: usize = 60;
/// How many of the watched calls run over `HUD_FUEL_PER_CALL` for the piece to be steadily over:
/// three in four. A piece that does a larger job once in a while (the reserve's purpose) is not.
pub const STEADY_OVER_CALLS: usize = 45;
/// The calls of a piece between two warnings (about a minute at 60 calls a second).
pub const OVER_WARNING_EVERY: u64 = 3600;
/// The most warnings of one piece in a run of its program; the last one says no more follow.
pub const MOST_OVER_WARNINGS: u32 = 8;

/// What a HUD piece's last calls cost, to tell the mod's author when they are steadily over a
/// call's allowance: a piece that will run its reserve dry, and be switched off, if nothing
/// changes.
#[derive(Clone, Debug, Default)]
pub struct OverWatch {
    last: VecDeque<u64>,
    calls: u64,
    warned_at: Option<u64>,
    warnings: u32,
}

/// A warning that a HUD piece's calls are steadily over a call's allowance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverWarning {
    /// How many of the watched calls ran over.
    pub over: usize,
    /// How many calls were watched.
    pub watched: usize,
    /// The instructions of the last call.
    pub last: u64,
    /// The instructions of the watched calls, on average.
    pub mean: u64,
    /// What the reserve holds now.
    pub reserve_left: u64,
    /// The calls until the reserve runs dry at the watched calls' average, if it shrinks.
    pub calls_to_dry: Option<u64>,
    /// Whether no more warnings follow for this piece.
    pub last_one: bool,
}

impl fmt::Display for OverWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "is steadily over a call's allowance of {HUD_FUEL_PER_CALL} instructions: {} of its last {} calls ran over it, {} on average ({}%), the last {}; its reserve holds {} of {HUD_FUEL_RESERVE}",
            self.over,
            self.watched,
            self.mean,
            self.mean * 100 / HUD_FUEL_PER_CALL,
            self.last,
            self.reserve_left,
        )?;
        if let Some(calls) = self.calls_to_dry {
            write!(f, " and runs dry in about {calls} calls at this rate")?;
        }
        write!(
            f,
            "; a piece whose reserve runs dry {HUD_RESERVE_RUNS_DRY_TO_STOP} times before it fills again is switched off"
        )?;
        if self.last_one {
            f.write_str(" (no more of these warnings for this piece)")?;
        }
        Ok(())
    }
}

impl OverWatch {
    /// A call ran `used` instructions, leaving `reserve_left` in the reserve. A warning when the
    /// piece is steadily over and the last one was long enough ago.
    pub fn record(&mut self, used: u64, reserve_left: u64) -> Option<OverWarning> {
        if self.last.len() == OVER_WATCH_CALLS {
            self.last.pop_front();
        }
        self.last.push_back(used);
        self.calls += 1;
        let over = self.last.iter().filter(|&&u| u > HUD_FUEL_PER_CALL).count();
        let due = self
            .warned_at
            .is_none_or(|at| self.calls - at >= OVER_WARNING_EVERY);
        if over < STEADY_OVER_CALLS || !due || self.warnings >= MOST_OVER_WARNINGS {
            return None;
        }
        self.warned_at = Some(self.calls);
        self.warnings += 1;
        let watched = self.last.len();
        let total: u128 = self.last.iter().map(|&u| u128::from(u)).sum();
        let mean = u64::try_from(total / watched as u128).unwrap_or(u64::MAX);
        let calls_to_dry = mean
            .checked_sub(HUD_FUEL_PER_CALL)
            .filter(|&drain| drain > 0)
            .map(|drain| reserve_left / drain);
        Some(OverWarning {
            over,
            watched,
            last: used,
            mean,
            reserve_left,
            calls_to_dry,
            last_one: self.warnings == MOST_OVER_WARNINGS,
        })
    }
}

/// What a HUD call ran, as far as the game knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ran {
    /// It finished, having run this many instructions.
    Finished(u64),
    /// It was stopped for running out of instructions: it ran its allowance and the whole reserve.
    OutOfFuel,
    /// It ended otherwise (a trap, the clock): what it ran is not counted against the reserve.
    Unmeasured,
}

/// What the game does with a piece after a call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PieceVerdict {
    /// The call's answer is taken.
    Keep,
    /// Nothing is drawn for this call; the piece goes on.
    Skip,
    /// The piece is switched off, for this reason.
    Off(String),
}

/// What one call of a HUD piece came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recorded {
    pub verdict: PieceVerdict,
    /// Whether the call ran on into the reserve (a larger job done once in a while).
    pub long: bool,
    /// A warning for the mod's author that the piece is steadily over its allowance.
    pub warning: Option<OverWarning>,
}

/// The record of one HUD piece's calls: its failures, its reserve, what its calls cost.
#[derive(Clone, Debug)]
pub struct HudPiece {
    failures: FailureWindow,
    reserve: FuelReserve,
    watch: OverWatch,
}

impl Default for HudPiece {
    fn default() -> Self {
        Self::new()
    }
}

impl HudPiece {
    pub fn new() -> Self {
        Self {
            failures: FailureWindow::hud(),
            reserve: FuelReserve::full(),
            watch: OverWatch::default(),
        }
    }

    /// The instructions the next call may run.
    pub fn allowance(&self) -> u64 {
        self.reserve.allowance()
    }

    /// What the piece's reserve holds.
    pub fn reserve_left(&self) -> u64 {
        self.reserve.left()
    }

    /// The failed calls inside the window.
    pub fn failures(&self) -> usize {
        self.failures.failures()
    }

    /// The piece's program was made again.
    pub fn restarted(&mut self) {
        self.reserve.restarted();
    }

    /// A call ran `ran` and came to `outcome`.
    pub fn record(&mut self, ran: Ran, outcome: Outcome) -> Recorded {
        let allowance = self.reserve.allowance();
        let (long, dry_again, warning) = match ran {
            Ran::Finished(used) => {
                let long = self.reserve.spent(used);
                (long, false, self.watch.record(used, self.reserve.left()))
            }
            Ran::OutOfFuel => {
                let dry_again = self.reserve.ran_dry();
                (true, dry_again, self.watch.record(allowance, 0))
            }
            Ran::Unmeasured => (false, false, None),
        };
        let verdict = match outcome {
            Outcome::Fine => {
                self.failures.record(false);
                PieceVerdict::Keep
            }
            Outcome::Fatal(why) => PieceVerdict::Off(format!("it {why}")),
            Outcome::Bad(why) => {
                let too_often = self.failures.record(true);
                if dry_again {
                    PieceVerdict::Off(format!(
                        "it ran its reserve of instructions dry {HUD_RESERVE_RUNS_DRY_TO_STOP} times before it filled again: its calls cost more than {HUD_FUEL_PER_CALL} instructions on average"
                    ))
                } else if too_often {
                    PieceVerdict::Off(format!(
                        "it failed {HUD_FAILURES_TO_STOP} of its last {HUD_FAILURE_WINDOW_CALLS} calls, the last because it {why}"
                    ))
                } else {
                    PieceVerdict::Skip
                }
            }
        };
        Recorded {
            verdict,
            long,
            warning,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bad() -> Outcome {
        Outcome::Bad("ran more instructions than a call may".into())
    }

    /// Calls a piece the way the host does: a call allowed `allowance` that needs `needs`.
    fn call(piece: &mut HudPiece, needs: u64) -> Recorded {
        if needs > piece.allowance() {
            piece.record(Ran::OutOfFuel, bad())
        } else {
            piece.record(Ran::Finished(needs), Outcome::Fine)
        }
    }

    #[test]
    fn three_failures_in_a_window_switch_a_piece_off_and_spread_out_ones_do_not() {
        let mut w = FailureWindow::editor();
        assert!(!w.record(true));
        assert!(!w.record(true));
        assert!(w.record(true));
        // One failure in every ten calls never adds up to three in a window of twenty.
        let mut w = FailureWindow::editor();
        for n in 0..400 {
            assert!(!w.record(n % 10 == 0), "call {n}");
        }
        // Two failures, then good calls until they leave the window, then two more: fine.
        for (mut w, size) in [
            (FailureWindow::editor(), EDITOR_FAILURE_WINDOW_CALLS),
            (FailureWindow::hud(), HUD_FAILURE_WINDOW_CALLS),
        ] {
            w.record(true);
            w.record(true);
            for _ in 0..size {
                assert!(!w.record(false));
            }
            assert_eq!(w.failures(), 0);
            assert!(!w.record(true));
            assert!(!w.record(true));
            assert!(w.record(true));
        }
    }

    #[test]
    fn a_long_call_takes_from_the_reserve_and_short_ones_fill_it_again() {
        let mut reserve = FuelReserve::full();
        assert_eq!(reserve.allowance(), HUD_FUEL_PER_CALL + HUD_FUEL_RESERVE);
        // A short call leaves a full reserve full.
        assert!(!reserve.spent(1000));
        assert_eq!(reserve, FuelReserve::full());
        // A call of the whole allowance empties it: the next has a call's own alone.
        assert!(reserve.spent(HUD_FUEL_PER_CALL + HUD_FUEL_RESERVE));
        assert_eq!(reserve.allowance(), HUD_FUEL_PER_CALL);
        // What a call leaves comes back, never above the cap.
        assert!(!reserve.spent(HUD_FUEL_PER_CALL - 300));
        assert_eq!(reserve.allowance(), HUD_FUEL_PER_CALL + 300);
        for _ in 0..(HUD_FUEL_RESERVE / HUD_FUEL_PER_CALL + 2) {
            reserve.spent(0);
        }
        assert_eq!(reserve, FuelReserve::full());
        // More than there is leaves nothing, not less.
        assert!(reserve.spent(u64::MAX));
        assert_eq!(reserve.allowance(), HUD_FUEL_PER_CALL);
    }

    #[test]
    fn a_restart_gives_a_dry_reserve_some_room_and_takes_nothing_from_a_fuller_one() {
        let mut reserve = FuelReserve::full();
        assert!(!reserve.ran_dry());
        reserve.restarted();
        assert_eq!(reserve.left(), HUD_FUEL_RESERVE_AFTER_RESTART);
        let mut full = FuelReserve::full();
        full.restarted();
        assert_eq!(full, FuelReserve::full());
        // Running dry again before it is full is the second time; once full, it is forgotten.
        assert!(reserve.ran_dry());
        let mut reserve = FuelReserve::full();
        reserve.ran_dry();
        reserve.restarted();
        while reserve.left() < HUD_FUEL_RESERVE {
            reserve.spent(0);
        }
        assert!(!reserve.ran_dry());
    }

    #[test]
    fn a_piece_steadily_a_little_over_is_warned_then_switched_off_and_its_spend_is_bounded() {
        // The route bar that started this: 5580 instructions over on every call.
        let needs = HUD_FUEL_PER_CALL + 5580;
        let mut piece = HudPiece::new();
        let mut warnings = Vec::new();
        let mut calls = 0u64;
        let mut over_spent = 0u64;
        let mut restarts = 0;
        let off = loop {
            calls += 1;
            over_spent += needs.min(piece.allowance()) - HUD_FUEL_PER_CALL;
            let r = call(&mut piece, needs);
            if let Some(w) = r.warning {
                warnings.push((calls, w));
            }
            match r.verdict {
                PieceVerdict::Keep => {}
                // The host makes the program again after a call stopped for its instructions.
                PieceVerdict::Skip => {
                    restarts += 1;
                    piece.restarted();
                }
                PieceVerdict::Off(why) => break why,
            }
            assert!(calls < 10_000, "never switched off");
        };
        assert!(off.contains("dry 2 times"), "{off}");
        assert_eq!(restarts, 1);
        // The first reserve lasts 8 000 000 / 5580 calls, the one after the restart 2 000 000 / 5580;
        // each ends with the call that was stopped.
        let first = HUD_FUEL_RESERVE / 5580 + 1;
        let second = HUD_FUEL_RESERVE_AFTER_RESTART / 5580 + 1;
        assert_eq!(calls, first + second);
        assert!(over_spent <= HUD_FUEL_RESERVE + HUD_FUEL_RESERVE_AFTER_RESTART);
        // Warned once the watch saw it steadily over, long before it ran dry, then once a minute.
        let (at, first_warning) = &warnings[0];
        assert_eq!(*at, STEADY_OVER_CALLS as u64);
        assert_eq!(first_warning.over, STEADY_OVER_CALLS);
        assert_eq!(first_warning.mean, needs);
        assert_eq!(
            first_warning.calls_to_dry,
            Some(first_warning.reserve_left / 5580)
        );
        let text = first_warning.to_string();
        assert!(
            text.contains("405580 on average (101%)") && text.contains("runs dry in about"),
            "{text}"
        );
        assert!(warnings.len() == 1, "{warnings:?}");
    }

    #[test]
    fn a_piece_that_spikes_once_carries_on_and_its_reserve_fills_again() {
        let mut piece = HudPiece::new();
        for _ in 0..100 {
            assert_eq!(call(&mut piece, 300_000).verdict, PieceVerdict::Keep);
        }
        // A dial painted for a new car: a call of 6 million.
        let r = call(&mut piece, 6_000_000);
        assert_eq!(r.verdict, PieceVerdict::Keep);
        assert!(r.long && r.warning.is_none());
        assert!(piece.reserve_left() < HUD_FUEL_RESERVE);
        for _ in 0..1000 {
            let r = call(&mut piece, 300_000);
            assert_eq!(r.verdict, PieceVerdict::Keep);
            assert!(r.warning.is_none());
        }
        assert_eq!(piece.reserve_left(), HUD_FUEL_RESERVE);
    }

    #[test]
    fn a_call_too_big_for_any_reserve_switches_the_piece_off_at_its_second_try() {
        let mut piece = HudPiece::new();
        assert_eq!(call(&mut piece, 20_000_000).verdict, PieceVerdict::Skip);
        piece.restarted();
        assert_eq!(
            piece.allowance(),
            HUD_FUEL_PER_CALL + HUD_FUEL_RESERVE_AFTER_RESTART
        );
        assert!(matches!(
            call(&mut piece, 20_000_000).verdict,
            PieceVerdict::Off(_)
        ));
    }

    #[test]
    fn a_failed_drawing_three_times_in_the_window_or_a_trap_once_switches_the_piece_off() {
        let mut piece = HudPiece::new();
        let refused = || Outcome::Bad("drew a text too long".into());
        assert_eq!(
            piece.record(Ran::Finished(10), refused()).verdict,
            PieceVerdict::Skip
        );
        for _ in 0..50 {
            piece.record(Ran::Finished(10), Outcome::Fine);
        }
        assert_eq!(
            piece.record(Ran::Finished(10), refused()).verdict,
            PieceVerdict::Skip
        );
        let PieceVerdict::Off(why) = piece.record(Ran::Finished(10), refused()).verdict else {
            panic!("the third in the window switches it off");
        };
        assert!(why.contains("failed 3 of its last 120 calls"), "{why}");
        let mut piece = HudPiece::new();
        assert_eq!(
            piece
                .record(
                    Ran::Unmeasured,
                    Outcome::Fatal("stopped: unreachable".into())
                )
                .verdict,
            PieceVerdict::Off("it stopped: unreachable".into())
        );
    }

    #[test]
    fn warnings_are_spaced_and_counted() {
        let mut watch = OverWatch::default();
        let mut at = Vec::new();
        for n in 1..=(OVER_WARNING_EVERY * 20) {
            if let Some(w) = watch.record(HUD_FUEL_PER_CALL + 1, HUD_FUEL_RESERVE) {
                at.push((n, w.last_one));
            }
        }
        assert_eq!(at.len(), MOST_OVER_WARNINGS as usize);
        assert_eq!(at[0].0, STEADY_OVER_CALLS as u64);
        assert_eq!(at[1].0 - at[0].0, OVER_WARNING_EVERY);
        assert!(at.last().unwrap().1 && !at[0].1);
        // Calls over half the time are not steady.
        let mut watch = OverWatch::default();
        for n in 0..10_000u64 {
            let used = if n % 2 == 0 { 900_000 } else { 10 };
            assert!(watch.record(used, HUD_FUEL_RESERVE).is_none());
        }
    }
}
