//! Moving the highlight about a menu: each item names its neighbours by number, or by a link that
//! leads nowhere or says "ask the item" (its callback for that direction runs instead). The two
//! vertical moves go on along the same link until an item that is not passed over; the two
//! horizontal ones take one step and may first turn a counter.

use crate::Invalid;

/// No menu has more items; a walk past it is refused.
pub(crate) const STEP_LIMIT: u32 = 256;

/// The way a turning counter goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// At rest.
    Still,
    /// After right: the angle runs up to a full turn.
    Right,
    /// After left: the angle runs down to zero.
    Left,
}

/// The angle a turn to the right starts from.
const RIGHT_START: u32 = 0;
/// The angle a turn to the left starts from (a whole turn, -1).
const LEFT_START: u32 = u32::MAX;

/// The counter left and right turn while it is on (`Carousel::count` its count,
/// `Carousel::front` the value, `Carousel::direction` the way,
/// `Carousel::angle` the step).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turn {
    pub count: i32,
    pub value: i32,
    pub way: Way,
    pub step: u32,
}

/// The counter turned: right goes round up (only when the last way was right), left round
/// down (only when it was not). The way and step: right and its start angle, or left and its. A
/// count of 1 has nowhere to turn to and stays at rest.
pub fn turn(t: Turn, right: bool) -> Turn {
    if t.count == 1 {
        return t;
    }
    let mut t = t;
    if right {
        if t.way == Way::Right {
            let next = t.value.wrapping_add(1);
            t.value = if next >= t.count { 0 } else { next };
        }
        (t.way, t.step) = (Way::Right, RIGHT_START);
    } else {
        if t.way != Way::Right {
            let next = t.value.wrapping_sub(1);
            t.value = if next < 0 {
                t.count.wrapping_sub(1)
            } else {
                next
            };
        }
        (t.way, t.step) = (Way::Left, LEFT_START);
    }
    t
}

/// The longest time a turn moves by, in ms.
pub const LONGEST: u32 = 100;

/// The time since the last turn (`clock - last`), held to `LONGEST`.
pub fn passed(clock: u32, last: u32) -> u32 {
    clock.wrapping_sub(last).min(LONGEST)
}

/// How far the angle moves from `from` in `passed` ms. Refused: a time so
/// long that the division traps (above 0x71C71C6; `passed` keeps it from coming).
fn spin_step(from: u32, passed: u32) -> Result<u32, Invalid> {
    let moved = ((from >> 3) + 0x400_0000) as u64 * passed as u64 / 20;
    u32::try_from(moved).map_err(|_| Invalid("a time so long that the division traps"))
}

/// `menu::step_carousel`'s turn (`menu::turn_carousel`): while the way is not still the angle (`step`)
/// moves by `spin_step`, down for left, up for right. Past zero it is 0 and the
/// way still; after a turn to the right the next object is in front (`value`), the first again after the
/// last (`count`).
pub fn spin(t: Turn, passed: u32) -> Result<Turn, Invalid> {
    let mut t = t;
    match t.way {
        Way::Still => {}
        Way::Left => {
            let (left, passed_zero) = t.step.overflowing_sub(spin_step(t.step, passed)?);
            (t.step, t.way) = if passed_zero {
                (0, Way::Still)
            } else {
                (left, t.way)
            };
        }
        Way::Right => {
            let (left, passed_zero) = t
                .step
                .overflowing_add(spin_step(t.step.wrapping_neg(), passed)?);
            if passed_zero {
                (t.step, t.way) = (0, Way::Still);
                let front = t.value.wrapping_add(1);
                t.value = if front == t.count { 0 } else { front };
            } else {
                t.step = left;
            }
        }
    }
    Ok(t)
}

/// Where a link leads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    None,
    Ask,
    To(u32),
}

impl Link {
    /// The number the game's data holds for the link: the item's, or one of two marks.
    pub const fn word(self) -> u32 {
        match self {
            Link::None => 0x6F,
            Link::Ask => 0xFFFF_FC1A,
            Link::To(n) => n,
        }
    }
}

/// A vertical move's end: from `next` on, along each item's link (`item` gives an item's
/// link and whether it is passed over) until one that is not. A link that leads nowhere is
/// followed as the number it is in the game's data. Refused: what `item` refuses, no such
/// item within `STEP_LIMIT`.
pub fn walk(
    mut next: u32,
    item: impl Fn(u32) -> Result<(Link, bool), Invalid>,
) -> Result<u32, Invalid> {
    for _ in 0..STEP_LIMIT {
        let (link, passed_over) = item(next)?;
        if !passed_over {
            return Ok(next);
        }
        next = link.word();
    }
    Err(Invalid("no item that is not passed over along this link"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spinning() {
        assert_eq!((passed(500, 300), passed(310, 300)), (100, 10));
        let t = Turn {
            count: 3,
            value: 2,
            way: Way::Right,
            step: 0xFFFF_FF00,
        };
        // Up from just below zero: past it at once, the first object in front again.
        assert_eq!(
            spin(t, 100),
            Ok(Turn {
                count: 3,
                value: 0,
                way: Way::Still,
                step: 0
            })
        );
        let t = Turn {
            way: Way::Left,
            step: 0x8000_0000,
            ..t
        };
        let s = spin(t, 1).unwrap();
        assert_eq!((s.step, s.way, s.value), (0x7F00_0000, Way::Left, 2));
        let still = Turn {
            way: Way::Still,
            ..t
        };
        assert_eq!(spin(still, 100), Ok(still));
        assert!(spin_step(0, 0x71C_71C7 + 100).is_err());
    }

    #[test]
    fn navigation() {
        let t = Turn {
            count: 3,
            value: 2,
            way: Way::Right,
            step: 5,
        };
        assert_eq!(
            turn(t, true),
            Turn {
                count: 3,
                value: 0,
                way: Way::Right,
                step: 0
            }
        );
        assert_eq!(turn(t, false).value, 2);
        assert_eq!(turn(t, false).way, Way::Left);
        assert_eq!(
            turn(
                Turn {
                    way: Way::Still,
                    value: 0,
                    ..t
                },
                false
            )
            .value,
            2
        );
        let lone = Turn {
            count: 1,
            value: 0,
            way: Way::Still,
            step: 0,
        };
        assert_eq!([turn(lone, true), turn(lone, false)], [lone; 2]);
        assert_eq!(
            (Link::None.word(), Link::Ask.word(), Link::To(4).word()),
            (0x6F, 0xFFFF_FC1A, 4)
        );
        let items = |n: u32| Ok((Link::To(n + 1), n != 3));
        assert_eq!(walk(1, items), Ok(3));
        assert!(walk(4, items).is_err());
    }
}
