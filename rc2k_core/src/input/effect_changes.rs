//! What a force-feedback effect's function does with a change.
//!
//! A change (set up, start, values, stop) comes with two signed values; each of a record's six
//! effects answers with stores into its effect and at most one call (start, set
//! parameters, stop). A value v is stored as `(v x 10000) >> 8` (arithmetic, signed
//! dword).

use super::effects::Change;
use crate::Invalid;

/// Rows in effect 1's table (four dwords each).
pub const ROWS: i32 = 14;

/// A place in an effect (`ForceEffect`) a change writes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// The effect's duration.
    Duration,
    /// The effect's envelope: it has one, with this fade time (its other figures are 0).
    Envelope,
    /// A dword of the type-specific parameters.
    Specific(u32),
    /// The wanted flag (cleared): the effect is not made.
    NotWanted,
}

/// The call on the effect's pad object a change ends with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Call {
    /// Download and start.
    Start,
    /// Set the type-specific parameters, and start the effect (again) when `start`.
    Set {
        start: bool,
    },
    Stop,
}

/// What a change does: its stores in order, then its call; for effect 1's values also the
/// division's divisor and remainder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub stores: Vec<(Field, u32)>,
    pub call: Option<Call>,
    pub division: Option<(u32, u32)>,
}

pub fn value(v: u32) -> u32 {
    ((v as i32).wrapping_mul(10000) >> 8) as u32
}

/// `a` moved toward `b` by `by` / 256 (signed, wrapping).
fn blend(a: u32, b: u32, by: u32) -> u32 {
    ((((b.wrapping_sub(a) as i32).wrapping_mul(by as i32)) >> 8) as u32).wrapping_add(a)
}

/// Effect `number` (0 .. 5)'s answer to `change` with values `arg_a`, `arg_b`. `sensitivity` is asked
/// only for effect 5's set-up, `row` only for effect 1's values. Refused: for effect 1's
/// values, a row past the table or a blend of 0 (a division by zero).
pub fn plan(
    number: usize,
    change: Change,
    arg_a: u32,
    arg_b: u32,
    sensitivity: impl FnOnce() -> u32,
    row: impl FnOnce(u32) -> [u32; 4],
) -> Result<Plan, Invalid> {
    let mut p = Plan::default();
    let s = &mut p.stores;
    match (change, number) {
        (Change::SetUp, 1) => s.push((Field::Specific(0), 0)),
        (Change::SetUp, 2 | 3 | 5) => {
            let long = [0, 0, 500_000, 250_000, 0, 200_000][number];
            s.push((Field::Duration, long));
            if number != 3 {
                s.push((Field::Envelope, long));
            }
            if number == 2 {
                s.push((Field::Specific(3), 100_000));
            }
            s.push((Field::Specific(0), 0));
            if number == 5 && sensitivity() > 1 {
                s.push((Field::NotWanted, 0));
            }
        }
        (Change::SetUp, 4) => {
            s.push((Field::Specific(1), 0));
            s.push((Field::Specific(2), 0));
        }
        (Change::Start, 0 | 1 | 4) => p.call = Some(Call::Start),
        (Change::Set, 0) => {
            s.push((Field::Specific(1), value(arg_a)));
            s.push((Field::Specific(2), value(arg_a)));
            s.push((Field::Specific(0), value(arg_b)));
            p.call = Some(Call::Set { start: false });
        }
        (Change::Set, 1) => {
            if !(0..ROWS).contains(&(arg_a as i32)) {
                return Err(Invalid("a row past the effect's table"));
            }
            let r = row(arg_a);
            let first = blend(r[0], r[2], arg_b);
            let second = blend(r[1], r[3], arg_b);
            if second == 0 {
                return Err(Invalid("a blend of 0 (the original's idiv traps)"));
            }
            s.push((Field::Specific(0), value(first)));
            s.push((
                Field::Specific(3),
                10_000_000i32.wrapping_div(second as i32) as u32,
            ));
            p.division = Some((second, 10_000_000i32.wrapping_rem(second as i32) as u32));
            p.call = Some(Call::Set { start: false });
        }
        (Change::Set, 2 | 3 | 5) => {
            s.push((Field::Specific(0), value(arg_a)));
            p.call = Some(Call::Set { start: true });
        }
        (Change::Set, 4) => {
            s.push((Field::Specific(1), value(arg_a)));
            s.push((Field::Specific(2), value(arg_a)));
            p.call = Some(Call::Set { start: false });
        }
        (Change::Stop, _) => p.call = Some(Call::Stop),
        _ => {}
    }
    Ok(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes() {
        let none = |_| unreachable!();
        let p = plan(0, Change::Set, 0x80, 0xFFFF_FF00, || unreachable!(), none).unwrap();
        assert_eq!(p.call, Some(Call::Set { start: false }));
        assert_eq!(
            p.stores,
            [
                (Field::Specific(1), 5000),
                (Field::Specific(2), 5000),
                (Field::Specific(0), (-10000i32) as u32)
            ]
        );
        let p = plan(5, Change::SetUp, 0, 0, || 2, none).unwrap();
        assert_eq!(p.stores.first(), Some(&(Field::Duration, 200_000)));
        assert_eq!(p.stores.last(), Some(&(Field::NotWanted, 0)));
        assert_eq!(
            plan(5, Change::SetUp, 0, 0, || 1, none)
                .unwrap()
                .stores
                .len(),
            3
        );
        assert_eq!(
            plan(3, Change::SetUp, 0, 0, || 9, none)
                .unwrap()
                .stores
                .len(),
            2
        );
        assert_eq!(
            plan(3, Change::Start, 0, 0, || 9, none).unwrap(),
            Plan::default()
        );
        assert_eq!(
            plan(4, Change::Start, 0, 0, || 9, none).unwrap().call,
            Some(Call::Start)
        );
        assert_eq!(
            plan(2, Change::Stop, 0, 0, || 9, none).unwrap().call,
            Some(Call::Stop)
        );
    }

    #[test]
    fn effect_1_rows() {
        let row = |n: u32| [n * 0x100, 0x200, n * 0x100 + 0x100, 0x400];
        let p = plan(1, Change::Set, 2, 0x80, || 9, row).unwrap();
        // first 0x200 + 0x80, second 0x200 + 0x100.
        assert_eq!(p.stores[0], (Field::Specific(0), value(0x280)));
        assert_eq!(p.stores[1], (Field::Specific(3), 10_000_000 / 0x300));
        assert_eq!(p.division, Some((0x300, 10_000_000 % 0x300)));
        assert!(plan(1, Change::Set, 14, 0, || 9, row).is_err());
        assert!(plan(1, Change::Set, 0xFFFF_FFFF, 0, || 9, row).is_err());
        assert!(plan(1, Change::Set, 0, 0, || 9, |_| [0, 0, 0, 0]).is_err());
    }
}
