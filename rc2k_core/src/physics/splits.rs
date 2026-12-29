//! The race's split times: where a split time is kept, the car's place and nearest gaps among
//! the ten times kept for a split (mode 3) or the 90 rivals' times scaled to the split
//! (mode 1), the checkpoints followed through the splits and the race timers' steps by mode.

use crate::Invalid;

/// The highest split compared (each kept table is 28 dwords).
pub const LAST_COMPARED_SPLIT: u32 = 27;

/// The split's figures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitFigures {
    /// The place: 11 less one for each kept time beaten; -1 when none was.
    pub place: u32,
    /// The gap to the nearest kept time ahead (x10, made positive).
    pub gap_ahead: u32,
    /// The gap to the nearest kept time behind (x10, below 0).
    pub gap_behind: u32,
    /// The name of the one ahead (-1: none).
    pub name_ahead: u32,
    /// The name of the one behind (-1: none).
    pub name_behind: u32,
}

/// The figures, and the last value the loop left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Compared {
    pub figures: SplitFigures,
    pub last: u32,
}

/// The car's `time` against the ten `kept` for the split (signed differences, x10 wrapping);
/// `name(c)` is asked for a kept time's name only when it is the nearest so far.
pub fn compare_split(time: u32, kept: &[u32; 10], name: impl Fn(usize) -> u32) -> Compared {
    compare_known(time, &kept.map(Some), name)
}

/// `compare_split` against the kept times there are (`None`: the drive has no time at this
/// split): the place is one past the number of those ahead, so it counts only the drives that
/// are there; with all ten known it is the game's (11 less one for each time beaten).
pub fn compare_known(time: u32, kept: &[Option<u32>; 10], name: impl Fn(usize) -> u32) -> Compared {
    let known = kept.iter().flatten().count() as u32;
    let mut f = SplitFigures {
        place: known + 1,
        gap_ahead: 999_999,
        gap_behind: (-999_999i32) as u32,
        name_ahead: u32::MAX,
        name_behind: u32::MAX,
    };
    let mut last = time;
    for (c, k) in kept.iter().enumerate() {
        let Some(&k) = k.as_ref() else {
            continue;
        };
        let beaten = (time.wrapping_sub(k) as i32) < 0;
        last = time.wrapping_sub(k).wrapping_mul(10);
        if beaten {
            f.place = f.place.wrapping_sub(1);
            if (last.wrapping_sub(f.gap_behind) as i32) >= 0 {
                f.gap_behind = last;
                last = name(c);
                f.name_behind = last;
            }
        } else if (last.wrapping_sub(f.gap_ahead) as i32) < 0 {
            f.gap_ahead = last;
            last = name(c);
            f.name_ahead = last;
        }
    }
    if f.place >= 11 {
        f.place = u32::MAX;
    }
    f.gap_ahead = f.gap_ahead.wrapping_neg();
    Compared { figures: f, last }
}

/// Leaves of the `kept` drives only those of car class or category `own` (`class(k)`: drive k's car's,
/// none for a car the game has no description of now, whose class cannot be told): a time trial
/// compares a car with the drives of its own class.
pub fn keep_class<C: PartialEq>(
    kept: &mut [Option<u32>; 10],
    own: &C,
    class: impl Fn(usize) -> Option<C>,
) {
    for (k, drive) in kept.iter_mut().enumerate() {
        if class(k).as_ref() != Some(own) {
            *drive = None;
        }
    }
}

/// The rivals of race mode 1.
pub const RIVALS: usize = 90;

/// A rival's default figures: (time 12000 + 1000 c, car c % 23, name's string id 0x5A5 + c).
pub fn default_rival(c: u32) -> (u32, u32, u32) {
    (c.wrapping_mul(1000).wrapping_add(12000), c % 23, c + 0x5A5)
}

/// A 64-bit value divided by `d`: (quotient, remainder); refused for a zero divisor or a
/// quotient past 32 bits.
pub fn div(value: u64, d: u32) -> Result<(u32, u32), Invalid> {
    if d == 0 || value / d as u64 > u32::MAX as u64 {
        return Err(Invalid("a division the original's div would fault on"));
    }
    Ok(((value / d as u64) as u32, (value % d as u64) as u32))
}

/// The scale of a split: its base x 1000 / the divisor, as `div` leaves it.
pub fn split_scale(base: u32, divisor: u32) -> Result<(u32, u32), Invalid> {
    div(base as u64 * 1000, divisor)
}

/// A rival's time scaled to the split: time x scale / 1000, as `div` leaves it.
pub fn scaled_time(time: u32, scale: u32) -> Result<(u32, u32), Invalid> {
    div(time as u64 * scale as u64, 1000)
}

/// The car's place among the scaled times: one past the first not below its time (signed),
/// `RIVALS` at most; and the last time read.
pub fn rank(time: u32, scaled: impl Fn(usize) -> u32) -> (u32, u32) {
    let mut last = 0;
    for c in 0..RIVALS - 1 {
        last = scaled(c);
        if (last.wrapping_sub(time) as i32) >= 0 {
            return (c as u32 + 1, last);
        }
    }
    (RIVALS as u32, last)
}

/// The gap (x10, wrapping) from an earlier time to a later one.
pub fn gap(earlier: u32, later: u32) -> u32 {
    later.wrapping_sub(earlier).wrapping_mul(10)
}

/// What the split's figure is made from, by the race mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitFigure {
    /// Mode 2: the car's place.
    Place,
    /// Mode 1: ranked among the rivals.
    Rank,
    /// Mode 3: compared against the ten kept.
    Compare,
    /// Any other mode: nothing.
    Nothing,
}

pub fn split_figure(mode: u32) -> SplitFigure {
    match mode {
        2 => SplitFigure::Place,
        1 => SplitFigure::Rank,
        3 => SplitFigure::Compare,
        _ => SplitFigure::Nothing,
    }
}

/// The split's figure when a program gave the race a field of rivals (`has_field`): their times
/// are what the car's time is ranked against at each split, whatever the single rally's or the
/// time trial's own figure is (none, or the league's ten). The arcade's place stays, which a
/// program cannot give a field.
pub fn split_figure_with_field(mode: u32, has_field: bool) -> SplitFigure {
    if has_field && mode != 2 {
        SplitFigure::Rank
    } else {
        split_figure(mode)
    }
}

/// The highest checkpoint.
pub const LAST_CHECKPOINT: u32 = crate::race::checkpoints::MOST_CHECKS;
/// The highest split.
pub(crate) const LAST_SPLIT: u32 = 0x40;

/// The checkpoint found and the car's split, checked before anything is written.
pub fn check_tracked(checkpoint: u32, split: u32) -> Result<(), Invalid> {
    check_tracked_within(checkpoint, split, LAST_SPLIT)
}

/// `check_tracked` for a race whose splits' tables hold more: the highest split is `last`.
pub fn check_tracked_within(checkpoint: u32, split: u32, last: u32) -> Result<(), Invalid> {
    if checkpoint > LAST_CHECKPOINT {
        return Err(Invalid("a checkpoint past the tables"));
    }
    if split > last {
        return Err(Invalid("a split past the splits' tables"));
    }
    Ok(())
}

/// At the split's last checkpoint: the checkpoint's count less 1 is the split.
pub fn at_split_end(count: u32, split: u32) -> bool {
    count.wrapping_sub(1) == split
}

/// A split point still ahead: the split below the splits' count (unsigned).
pub fn split_ahead(split: u32, splits: u32) -> bool {
    split < splits
}

/// The race timers' steps by the race mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerRun {
    /// Past mode 3: nothing.
    None,
    /// Mode 2: the start's count down, the counted split and the go notice.
    Start,
    /// Modes 0, 1, 3: the split.
    Race,
}

/// The steps for race mode `mode`.
pub fn timer_run(mode: u32) -> TimerRun {
    match mode {
        2 => TimerRun::Start,
        0 | 1 | 3 => TimerRun::Race,
        _ => TimerRun::None,
    }
}

/// The timers' rate: 1, or 1 times `factor` once the car has finished.
pub fn timer_rate(finished: bool, factor: f32) -> f32 {
    if finished {
        (1.0 * factor as f64) as f32
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests;
