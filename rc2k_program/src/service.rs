//! The rules of a car's service, for a program that runs one of its own.
//!
//! Between two stages of a whole rally the game shows its service area, where the player
//! repairs the car's fourteen parts and changes its set-up, against a time the service allows.
//! A program that started the rally may show a page of its own in its place
//! ([`Event::RallyService`](crate::event::Event::RallyService)). This module holds the service
//! area's own rules, so that such a page counts as the game does:
//!
//! - how the 51 damage gauges of a race's results stand for the fourteen parts
//!   ([`part_damages`], [`part_gauges`], [`clear_parts`]);
//! - how long a repair takes ([`repair_seconds`], [`ServiceTable`]);
//! - what going over the service's time costs ([`penalty_seconds`], [`most_seconds`]);
//! - the count of the work done at one service ([`Account`]).
//!
//! The fourteen parts, in their order everywhere here: 0 engine, 1 body, 2 exhaust,
//! 3 electrics, 4 turbo, 5 lights, 6 cooling, 7 steering, 8 clutch, 9 suspension,
//! 10 differential, 11 brakes, 12 gearbox, 13 tyres.
//!
//! ```
//! use rc2k_program::service::{Account, SETUPS, TIMES, penalty_seconds};
//!
//! // A service that allows 20 minutes; the engine (item 0) takes 15 minutes to repair and
//! // the body (item 1) takes 10.
//! let mut times = [0; TIMES];
//! times[0] = 900;
//! times[1] = 600;
//! let mut account = Account::new(times, 1200, [0; SETUPS]);
//!
//! // The player repairs both: bit 0 and bit 1.
//! account.repair(0b11).unwrap();
//! assert_eq!(account.used(), 1500);
//! // 300 seconds over the time: the sixth minute over has begun, at 10 seconds a minute.
//! assert_eq!(account.penalty(), penalty_seconds(1200, 1500));
//! assert_eq!(account.penalty(), 60);
//! ```

use crate::limits::{DAMAGE_GAUGES, SERVICE_PARTS};
use core::ops::Range;

/// The seconds of work a service may run over the time it allows
/// ([`ServiceIn::seconds_available`](crate::results::ServiceIn::seconds_available)), at the
/// cost of a penalty ([`penalty_seconds`]). More work than that is not allowed.
pub const OVERRUN_LIMIT: u32 = 900;

/// How many set-up values a car has at a service. Their order everywhere: 0 gear ratio, 1 tyre,
/// 2 ride height, 3 suspension stiffness, 4 brake balance, 5 steering sensitivity.
pub const SETUPS: usize = 6;
/// The most each set-up value goes to, in the order of [`SETUPS`]; the least is 0.
pub const SETUP_MOST: [u32; SETUPS] = [4, 5, 100, 100, 100, 100];
/// Where the time of a change of each set-up value is among the [`TIMES`] times of a service,
/// in the order of [`SETUPS`]. The gear ratio's is the gearbox's (item 12) and the tyre's is the
/// tyres' (item 13). `None`: the change takes no time (brake balance, steering sensitivity).
pub const SETUP_TIME: [Option<usize>; SETUPS] =
    [Some(12), Some(13), Some(14), Some(15), None, None];
/// How many timed items a service has: the fourteen parts (items 0 to 13), then the change of
/// the ride height (14) and of the suspension stiffness (15).
pub const TIMES: usize = 16;

/// The seconds a service adds to the next stage's time for `used` seconds of work when it
/// allows `available`: none within it, else 10 for each minute begun over (a second over is a
/// minute begun).
pub fn penalty_seconds(available: u32, used: u32) -> u32 {
    match used.checked_sub(available) {
        None | Some(0) => 0,
        Some(over) => (over + 60) / 60 * 10,
    }
}

/// The most seconds of work a service allows when it allows `available` and the overrun is taken.
pub fn most_seconds(available: u32) -> u32 {
    available.saturating_add(OVERRUN_LIMIT)
}

/// Which of the 51 damage gauges ([`hud::gauge`](crate::hud::gauge)) belong to part `part` (0
/// to 13), as a range of their places. Empty for a number that is no part.
///
/// The first seven gauges (the heats, the brake fade, the dampers' wear and the failure flag)
/// belong to no part: they are a race's own, and the game does not carry them to the next
/// race.
pub fn part_gauges(part: usize) -> Range<usize> {
    match part {
        0 => 7..8,
        1 => 23..29,
        2 => 8..9,
        3 => 29..30,
        4 => 9..10,
        5 => 30..37,
        6 => 10..11,
        7 => 37..38,
        8 => 11..12,
        9 => 38..43,
        10 => 12..13,
        11 => 43..46,
        12 => 13..23,
        13 => 46..51,
        _ => 0..0,
    }
}

/// The gauge that is a part's own figure, as the service area shows it (the parts that are one
/// gauge, the overall gauge of those that are several). The body has none: see `part_damages`.
const OVERALL: [Option<usize>; SERVICE_PARTS] = [
    Some(7),
    None,
    Some(8),
    Some(29),
    Some(9),
    Some(36),
    Some(10),
    Some(37),
    Some(11),
    Some(42),
    Some(12),
    Some(45),
    Some(22),
    Some(50),
];

/// How worn each of the fourteen parts is, 0 (whole) to 100 (gone), from a car's 51 damage
/// gauges ([`CarResult::damage`](crate::results::CarResult::damage)), as the game's service
/// area shows it. All 0 when `gauges` is not 51 long.
///
/// A part's figure is its overall gauge. The body has none: its figure is a tenth of the sum
/// of the four wheels' hit gauges, and six tenths of the body's hit gauge.
pub fn part_damages(gauges: &[u32]) -> [u32; SERVICE_PARTS] {
    if gauges.len() != DAMAGE_GAUGES {
        return [0; SERVICE_PARTS];
    }
    core::array::from_fn(|part| {
        let damage = match OVERALL[part] {
            Some(gauge) => gauges[gauge],
            None => {
                let wheels: u32 = gauges[23..27].iter().map(|&g| g.min(100)).sum();
                wheels / 10 + gauges[27].min(100) * 6 / 10
            }
        };
        damage.min(100)
    })
}

/// Repairs the parts of `mask` in a car's 51 damage gauges: every gauge of each of them is set
/// to 0. Bit `n` of `mask` is part `n`, as in
/// [`Action::RepairParts`](crate::action::Action::RepairParts).
pub fn clear_parts(gauges: &mut [u32], mask: u16) {
    for part in (0..SERVICE_PARTS).filter(|part| mask >> part & 1 == 1) {
        for gauge in part_gauges(part) {
            if let Some(g) = gauges.get_mut(gauge) {
                *g = 0;
            }
        }
    }
}

/// The seconds the game's service area takes to repair a part that is `damage` worn (0 to
/// 100), when the car's table gives the part `low` and `high` seconds
/// ([`ServiceTable::pairs`]): 0 with no damage, `low` at a damage of 1, `high` at 100, and in
/// between in 99 even steps, rounded to the nearest second.
pub fn repair_seconds(low: u32, high: u32, damage: u32) -> u32 {
    if damage == 0 {
        return 0;
    }
    let span = high.wrapping_sub(low);
    if span == 0 || high < low {
        return low;
    }
    let step = u64::from(damage.min(100) - 1);
    low + ((u64::from(span) * step + 49) / 99) as u32
}

/// A car's repair times: the one record of the answer to a query of
/// [`Topic::ServiceTable`](crate::query::Topic::ServiceTable) for the car.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ServiceTable {
    /// For each of the fourteen parts, the seconds its repair takes at the least damage and at
    /// the most ([`repair_seconds`]).
    pub pairs: [(u32, u32); SERVICE_PARTS],
    /// The seconds of the four changes that take the same time whatever the damage: gear
    /// ratio, tyre, ride height, suspension stiffness.
    pub flat: [u32; 4],
}

impl ServiceTable {
    /// The [`TIMES`] times of a service for a car whose parts are worn as `damages` says
    /// ([`part_damages`]): what [`Account::new`] takes. The gearbox's and the tyres' times
    /// (items 12 and 13) are their flat times whatever the damage, as in the game's service
    /// area.
    pub fn times(&self, damages: &[u32; SERVICE_PARTS]) -> [u32; TIMES] {
        let mut times = [0; TIMES];
        for part in 0..SERVICE_PARTS {
            let (low, high) = self.pairs[part];
            times[part] = repair_seconds(low, high, damages[part]);
        }
        times[12..].copy_from_slice(&self.flat);
        times
    }

    #[doc(hidden)]
    pub fn write(&self, out: &mut crate::wire::Out) {
        for &(low, high) in &self.pairs {
            out.u32(low).u32(high);
        }
        for &flat in &self.flat {
            out.u32(flat);
        }
    }

    #[doc(hidden)]
    pub fn read(f: &mut crate::block::Fields<'_>) -> Option<ServiceTable> {
        let mut pairs = [(0, 0); SERVICE_PARTS];
        for pair in &mut pairs {
            *pair = (f.u32()?, f.u32()?);
        }
        let mut flat = [0; 4];
        for time in &mut flat {
            *time = f.u32()?;
        }
        Some(ServiceTable { pairs, flat })
    }
}

// ---- the account of a service ----

/// The count of the work done so far at one service: which parts are repaired and which
/// set-up values are changed, and so how much of the service's time is used.
///
/// The game keeps one for a program's service page and checks every
/// [`Action::RepairParts`](crate::action::Action::RepairParts) and
/// [`Action::SetSetup`](crate::action::Action::SetSetup) against it. A program that keeps the
/// same count knows what the game will allow, and what the penalty will be, before it asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    /// The repair time of each of the 16 items, as the service area figured them.
    times: [u32; TIMES],
    /// The seconds the service allows without a penalty.
    available: u32,
    /// The setups as the service began: a change is a value other than these.
    start: [u32; SETUPS],
    /// The parts repaired (a bit each), and the timed items whose setup is changed now.
    repaired: u16,
    changed: u16,
}

impl Account {
    /// A service with no work done yet. `times`: the seconds each of the [`TIMES`] items takes
    /// (the parts' are [`ServicePart::seconds`](crate::results::ServicePart::seconds), the last
    /// four are [`ServiceIn::flat_seconds`](crate::results::ServiceIn::flat_seconds)).
    /// `available`: the seconds the service allows with no penalty. `start`: the car's set-up
    /// values as the service begins.
    pub fn new(times: [u32; TIMES], available: u32, start: [u32; SETUPS]) -> Account {
        Account {
            times,
            available,
            start,
            repaired: 0,
            changed: 0,
        }
    }

    /// The seconds of the work done: each item that is repaired or changed counts once.
    pub fn used(&self) -> u32 {
        let items = self.repaired | self.changed;
        (0..TIMES)
            .filter(|item| items >> item & 1 == 1)
            .map(|item| self.times[item])
            .fold(0, u32::saturating_add)
    }

    /// What the work done costs the next stage, in seconds.
    pub fn penalty(&self) -> u32 {
        penalty_seconds(self.available, self.used())
    }

    /// The seconds the service area takes to change setup `setup` (none for a setup that takes
    /// no time or is none).
    pub fn setup_seconds(&self, setup: usize) -> u32 {
        SETUP_TIME
            .get(setup)
            .copied()
            .flatten()
            .map_or(0, |item| self.times[item])
    }

    /// The parts in `mask` repaired. Refused, and nothing done: a part past the 14, or work past
    /// what the service allows with its overrun.
    pub fn repair(&mut self, mask: u16) -> Result<(), &'static str> {
        if mask >> SERVICE_PARTS != 0 {
            return Err("a part past the car's fourteen");
        }
        let mut next = self.clone();
        next.repaired |= mask;
        next.check()?;
        *self = next;
        Ok(())
    }

    /// The setup `setup` (a place in `SETUPS`) set to `value`. Refused, and nothing done: a
    /// setup or a value that is none, or work past what the service allows.
    pub fn set_setup(&mut self, setup: usize, value: u32) -> Result<(), &'static str> {
        if value > *SETUP_MOST.get(setup).ok_or("a setup that is none")? {
            return Err("a setup's value past its most");
        }
        let mut next = self.clone();
        if let Some(item) = SETUP_TIME[setup] {
            let bit = 1 << item;
            if value == self.start[setup] {
                next.changed &= !bit;
            } else {
                next.changed |= bit;
            }
        }
        next.check()?;
        *self = next;
        Ok(())
    }

    fn check(&self) -> Result<(), &'static str> {
        if self.used() > most_seconds(self.available) {
            return Err("more work than the service allows, overrun included");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn going_over_the_time_costs_ten_seconds_for_each_minute_begun() {
        assert_eq!(penalty_seconds(900, 900), 0);
        assert_eq!(penalty_seconds(900, 100), 0);
        assert_eq!(penalty_seconds(900, 901), 10);
        assert_eq!(penalty_seconds(900, 959), 10);
        assert_eq!(penalty_seconds(900, 960), 20);
        assert_eq!(penalty_seconds(900, 900 + OVERRUN_LIMIT), 160);
        assert_eq!(most_seconds(900), 1800);
    }

    #[test]
    fn every_kept_gauge_is_a_part_s_and_the_race_s_own_are_none() {
        let mut owner = [0u8; DAMAGE_GAUGES];
        for part in 0..SERVICE_PARTS {
            for gauge in part_gauges(part) {
                owner[gauge] += 1;
            }
        }
        assert!(owner[..7].iter().all(|&n| n == 0), "the race's own");
        assert!(owner[7..].iter().all(|&n| n == 1), "{owner:?}");
        assert_eq!(part_gauges(SERVICE_PARTS), 0..0);
        // The overall gauge of each part is among its gauges.
        for (part, overall) in OVERALL.iter().enumerate() {
            if let Some(gauge) = overall {
                assert!(part_gauges(part).contains(gauge), "part {part}");
            }
        }
    }

    #[test]
    fn the_parts_wear_by_their_overall_gauge_and_the_body_by_the_hits() {
        let mut gauges = [0u32; DAMAGE_GAUGES];
        gauges[7] = 65;
        gauges[36] = 45;
        gauges[50] = 200;
        gauges[23] = 30;
        gauges[26] = 20;
        gauges[27] = 50;
        // A wheel's own gauge counts in the overall one only: the part shows the overall.
        gauges[46] = 99;
        let wear = part_damages(&gauges);
        assert_eq!((wear[0], wear[5], wear[13]), (65, 45, 100));
        assert_eq!(wear[1], 5 + 30);
        assert_eq!(wear[3], 0);
        assert_eq!(part_damages(&gauges[..10]), [0; SERVICE_PARTS]);
    }

    #[test]
    fn repairing_a_part_clears_its_gauges_and_no_others() {
        let mut gauges = [7u32; DAMAGE_GAUGES];
        clear_parts(&mut gauges, 0b10_0000_0000_0010);
        for (gauge, &value) in gauges.iter().enumerate() {
            let cleared = part_gauges(1).contains(&gauge) || part_gauges(13).contains(&gauge);
            assert_eq!(value == 0, cleared, "gauge {gauge}");
        }
        let after = part_damages(&gauges);
        assert_eq!((after[1], after[13]), (0, 0));
        assert_eq!(after[0], 7);
        clear_parts(&mut gauges, u16::MAX);
        assert!(gauges[7..].iter().all(|&g| g == 0));
        assert_eq!(gauges[0], 7);
    }

    #[test]
    fn a_repair_takes_the_low_time_at_one_point_and_the_high_at_the_top() {
        assert_eq!(repair_seconds(60, 460, 0), 0);
        assert_eq!(repair_seconds(60, 460, 1), 60);
        assert_eq!(repair_seconds(60, 460, 100), 460);
        assert_eq!(repair_seconds(60, 460, 50), 60 + 198);
        assert_eq!(repair_seconds(90, 90, 40), 90);
        let table = ServiceTable {
            pairs: [(10, 110); SERVICE_PARTS],
            flat: [5, 6, 7, 8],
        };
        let mut damages = [0u32; SERVICE_PARTS];
        damages[2] = 100;
        damages[12] = 3;
        let times = table.times(&damages);
        assert_eq!((times[0], times[2], times[12], times[13]), (0, 110, 5, 6));
        assert_eq!(times[14..], [7, 8]);
    }
}

#[cfg(test)]
mod account_tests {
    use super::*;

    fn account() -> Account {
        let mut times = [0; TIMES];
        times[0] = 300;
        times[1] = 200;
        times[12] = 100;
        times[14] = 50;
        Account::new(times, 400, [2, 3, 50, 50, 50, 50])
    }

    #[test]
    fn each_item_counts_once_and_the_gearbox_and_its_ratio_share_their_time() {
        let mut a = account();
        a.repair(0b1).unwrap();
        a.repair(0b1).unwrap();
        assert_eq!(a.used(), 300);
        a.repair(1 << 12).unwrap();
        a.set_setup(0, 4).unwrap();
        assert_eq!(a.used(), 400);
        assert_eq!(a.penalty(), 0);
        // The ratio back where it was costs nothing of its own; the gearbox repair stays.
        a.set_setup(0, 2).unwrap();
        assert_eq!(a.used(), 400);
    }

    #[test]
    fn a_setup_changed_costs_its_time_until_it_is_put_back() {
        let mut a = account();
        a.set_setup(2, 60).unwrap();
        assert_eq!(a.used(), 50);
        a.set_setup(2, 50).unwrap();
        assert_eq!(a.used(), 0);
        // The brake balance is free.
        a.set_setup(4, 100).unwrap();
        assert_eq!(a.used(), 0);
        assert!(a.set_setup(4, 101).is_err());
        assert!(a.set_setup(6, 0).is_err());
        assert!(a.set_setup(0, 5).is_err());
    }

    #[test]
    fn going_over_costs_ten_seconds_a_minute_begun_and_the_overrun_has_a_limit() {
        let mut a = account();
        a.repair(0b1).unwrap();
        assert_eq!(a.penalty(), 0);
        a.repair(0b10).unwrap();
        // 500 against 400: 100 over, two minutes begun.
        assert_eq!(a.used(), 500);
        assert_eq!(a.penalty(), 20);
        let mut times = [0; TIMES];
        times[3] = 2000;
        let mut b = Account::new(times, 400, [0; SETUPS]);
        assert!(b.repair(1 << 3).is_err());
        assert_eq!(b.used(), 0);
        assert!(b.repair(1 << 14).is_err());
    }
}
