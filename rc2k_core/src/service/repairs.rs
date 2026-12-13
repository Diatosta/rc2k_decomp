//! The service area's repair choices.
//!
//! Menu items 0 .. 19 each have a flag (chosen or not) and a mark, kept in two tables. Items 0,
//! 1, 0x10 and 0x11 have no repair time. The time budget less the chosen items' time decides what
//! fits: at least 900 is free.

use crate::Invalid;

/// The items with a flag.
pub const ITEMS: usize = 20;
/// The service time that is free.
pub(crate) const FREE_TIME: i32 = 900;
/// The seconds of repair a service allows when its time budget is `minutes` (the service area's
/// own: what is left of the budget after the free time).
pub fn seconds_available(minutes: u32) -> u32 {
    minutes.saturating_sub(FREE_TIME as u32)
}

/// A table of one bool an item: the flags (chosen) or the marks.
pub type Table = [bool; ITEMS];

/// What toggling an item answers (the number is what the screens' service state keeps).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// The time overruns the budget.
    Overruns,
    /// No time is left.
    NoTime,
    /// It fits.
    Fits,
}

impl Status {
    /// The number the service screens keep (they keep 0 for none).
    pub fn number(self) -> u32 {
        match self {
            Status::Overruns => 1,
            Status::NoTime => 2,
            Status::Fits => 3,
        }
    }
}

/// The summed `time` of every chosen item. Refused: a chosen item without a time.
pub fn chosen_time(flags: &Table, time: impl Fn(usize) -> Option<i32>) -> Result<i32, Invalid> {
    let mut sum = 0i32;
    for item in (0..ITEMS).filter(|&item| flags[item]) {
        let t = time(item).ok_or(Invalid(
            "a chosen item has no repair time: the original reads through null",
        ))?;
        sum = sum.wrapping_add(t);
    }
    Ok(sum)
}

/// Whether flipping `item`'s flag fits: the total with the flip, and the status; the flag
/// ends as it was, but at no time left it is cleared. Refused (nothing changed): what
/// `chosen_time` refuses.
pub(crate) fn try_toggle(
    flags: &mut Table,
    item: usize,
    budget: i32,
    time: impl Fn(usize) -> Option<i32>,
) -> Result<(i32, Status), Invalid> {
    let before = flags[item];
    let mut with = *flags;
    with[item] = !before;
    let total = chosen_time(&with, time)?;
    let left = budget.wrapping_sub(total);
    let (flag, status) = if left >= FREE_TIME {
        (before, Status::Fits)
    } else if left <= 0 {
        (false, Status::NoTime)
    } else {
        (before, Status::Overruns)
    };
    flags[item] = flag;
    Ok((total, status))
}

/// The chosen items' total; with free time left the marks cleared. Refused (nothing
/// changed): what `chosen_time` refuses.
pub fn update_total(
    flags: &Table,
    marks: &mut Table,
    budget: i32,
    time: impl Fn(usize) -> Option<i32>,
) -> Result<i32, Invalid> {
    let total = chosen_time(flags, time)?;
    if budget.wrapping_sub(total) >= FREE_TIME {
        *marks = [false; ITEMS];
    }
    Ok(total)
}

/// A repair item's action: its flag flipped and by what is left (budget less the total,
/// signed): free time, every mark off; 0 .. 899, its mark on; below 0, the flip undone and
/// the status `Overruns` (else none). The total, and the status. Refused (nothing
/// changed): what `chosen_time` refuses.
pub fn toggle_choice(
    flags: &mut Table,
    marks: &mut Table,
    item: usize,
    budget: i32,
    time: impl Fn(usize) -> Option<i32> + Copy,
) -> Result<(i32, Option<Status>), Invalid> {
    let (mut f, mut m) = (*flags, *marks);
    let mut status = None;
    f[item] = !f[item];
    let total = chosen_time(&f, time)?;
    let left = budget.wrapping_sub(total);
    if left >= FREE_TIME {
        m = [false; ITEMS];
    } else if left >= 0 {
        m[item] = true;
    } else {
        f[item] = !f[item];
        status = Some(Status::Overruns);
    }
    let total = chosen_time(&f, time)?;
    (*flags, *marks) = (f, m);
    Ok((total, status))
}

/// A setup value stepped: down stops at 0 (a negative one goes on down), up stops at `max`
/// (a value above it becomes `max`).
pub fn step(now: i32, max: i32, up: bool) -> i32 {
    if up {
        if now < max { now.wrapping_add(1) } else { max }
    } else if now != 0 {
        now.wrapping_sub(1)
    } else {
        0
    }
}

/// A change's selection flipped: true when the chosen value goes back to the installed one
/// (the item then not chosen).
pub fn toggle_change(flags: &mut Table, item: usize) -> bool {
    flags[item] = !flags[item];
    !flags[item]
}

/// Whether an edit page opens: the item chosen already, or the budget still covers the
/// total and its time (signed, at least 0).
pub fn may_edit(chosen: bool, total: i32, time: i32, budget: i32) -> bool {
    chosen || budget.wrapping_sub(total.wrapping_add(time)) >= 0
}

/// A change page's value: the one chosen, the one installed, the one at the edit's start,
/// and (ride height and stiffness) the car's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Value {
    pub chosen: u32,
    pub installed: u32,
    pub entry: u32,
    pub in_car: Option<u32>,
}

/// What confirming a change page leaves: the chosen value, the status if trying the item
/// set it, and the total. The edit mode is always left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Confirmed {
    pub chosen: u32,
    pub status: Option<Status>,
    pub total: i32,
}

/// A change page confirmed: the value the car has already, the item's flag cleared; the
/// value unchanged in this edit, its selection flipped (`toggle_change`) and, unless that
/// selected it, that is all; else the flag cleared and `try_toggle` asked: no time left,
/// the chosen value back to the installed one; overrunning, chosen and marked; fitting,
/// the marks cleared and chosen. Then the total (`update_total`). Refused (nothing
/// changed): what those refuse.
pub fn confirm_change(
    flags: &mut Table,
    marks: &mut Table,
    item: usize,
    budget: i32,
    v: Value,
    time: impl Fn(usize) -> Option<i32> + Copy,
) -> Result<Confirmed, Invalid> {
    let (mut f, mut m) = (*flags, *marks);
    let mut chosen = v.chosen;
    let mut status = None;
    let tried = if v.in_car == Some(chosen) {
        f[item] = false;
        false
    } else if v.entry == chosen {
        if toggle_change(&mut f, item) {
            chosen = v.installed;
        }
        f[item]
    } else {
        true
    };
    if tried {
        f[item] = false;
        let (_, st) = try_toggle(&mut f, item, budget, time)?;
        status = Some(st);
        match st {
            Status::NoTime => chosen = v.installed,
            Status::Overruns => (f[item], m[item]) = (true, true),
            Status::Fits => {
                m = [false; ITEMS];
                f[item] = true;
            }
        }
    }
    let total = update_total(&f, &mut m, budget, time)?;
    (*flags, *marks) = (f, m);
    Ok(Confirmed {
        chosen,
        status,
        total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_seconds_a_service_allows_are_the_budget_less_the_free_time() {
        assert_eq!(seconds_available(2400 + 900), 2400);
        assert_eq!(seconds_available(900), 0);
        assert_eq!(seconds_available(10), 0);
    }

    fn table() -> Table {
        [false; ITEMS]
    }

    #[test]
    fn repairs() {
        let time = |n: usize| (n >= 2).then_some(100 * n as i32);
        let mut flags = table();
        flags[2] = true;
        flags[3] = true;
        assert_eq!(chosen_time(&flags, time), Ok(500));
        flags[0] = true;
        assert!(chosen_time(&flags, time).is_err());
        flags[0] = false;
        // Budget 1500: flipping 4 makes 900 chosen, 600 left: overruns, the flag kept.
        assert_eq!(
            try_toggle(&mut flags, 4, 1500, time),
            Ok((900, Status::Overruns))
        );
        assert!(!flags[4]);
        assert_eq!(
            try_toggle(&mut flags, 4, 900, time),
            Ok((900, Status::NoTime))
        );
        let mut marks = table();
        marks[5] = true;
        assert_eq!(
            toggle_choice(&mut flags, &mut marks, 4, 1500, time),
            Ok((900, None))
        );
        assert_eq!((flags[4], marks[4], marks[5]), (true, true, true));
        assert_eq!(
            toggle_choice(&mut flags, &mut marks, 9, 1500, time),
            Ok((900, Some(Status::Overruns)))
        );
        assert!(!flags[9]);
        assert_eq!(update_total(&flags, &mut marks, 5000, time), Ok(900));
        assert_eq!(marks, table());
        assert_eq!(
            (
                step(5, 5, true),
                step(9, 5, true),
                step(0, 5, false),
                step(-2, 5, false)
            ),
            (5, 5, 0, -3)
        );
        assert!(toggle_change(&mut flags, 4));
        assert!(
            may_edit(false, 600, 400, 1000)
                && !may_edit(false, 600, 401, 1000)
                && may_edit(true, 0, 0, -1)
        );
        let mut f = table();
        let mut m = table();
        let v = Value {
            chosen: 3,
            installed: 1,
            entry: 2,
            in_car: None,
        };
        // Budget 2000, item 4 (400): fits; chosen.
        assert_eq!(
            confirm_change(&mut f, &mut m, 4, 2000, v, time),
            Ok(Confirmed {
                chosen: 3,
                status: Some(Status::Fits),
                total: 400
            })
        );
        assert!(f[4]);
        // The car has it already: the flag cleared.
        let v2 = Value {
            in_car: Some(3),
            ..v
        };
        assert_eq!(
            confirm_change(&mut f, &mut m, 4, 2000, v2, time)
                .unwrap()
                .total,
            0
        );
        // No time: back to the installed value.
        assert_eq!(
            confirm_change(&mut f, &mut m, 4, 400, v, time)
                .unwrap()
                .chosen,
            1
        );
    }

    #[test]
    fn the_statuses_have_the_screens_numbers() {
        assert_eq!(
            [Status::Overruns, Status::NoTime, Status::Fits].map(Status::number),
            [1, 2, 3]
        );
    }
}
