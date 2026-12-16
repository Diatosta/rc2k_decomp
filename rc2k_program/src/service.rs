//! The service of a car as a program that runs it sees it: the 14 parts, the setups, the time the
//! service allows and what going over it costs, and how the 51 damage gauges of a race's results
//! stand for the 14 parts. The game's service area and the programs both use these rules.

use crate::limits::{DAMAGE_GAUGES, SERVICE_PARTS};
use core::ops::Range;

/// The seconds a service may run over the time it allows (the service area's free time).
pub const OVERRUN_LIMIT: u32 = 900;

/// The setups a service offers, in the order the program is told them: gear ratio, tyre, ride
/// height, suspension stiffness, brake balance, steering sensitivity.
pub const SETUPS: usize = 6;
/// The most each setup's value goes to (the least is 0).
pub const SETUP_MOST: [u32; SETUPS] = [4, 5, 100, 100, 100, 100];
/// The place of each setup's service time among the 16 repair times (the gear ratio's is the
/// gearbox's, the tyre's the tyres'); none: the setup costs no time.
pub const SETUP_TIME: [Option<usize>; SETUPS] =
    [Some(12), Some(13), Some(14), Some(15), None, None];
/// The repair times the service area has: the 14 parts' and the ride height's and stiffness's.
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

/// The gauges of each part among the 51 (`rc2k_core::race::snapshot::GAUGES`): the gauges the
/// game keeps from one race to the next. The heats, the brake fade, the dampers' wear and the
/// failure flag (the first seven) belong to no part and are the race's own.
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

/// How worn each of the 14 parts is (0 to 100) by the 51 gauges, as the game's service area
/// shows it: a part's overall gauge, and for the body a tenth of its four wheels' hits and six
/// tenths of the body's hit gauge. All 0 when the gauges are not the 51.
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

/// `gauges` with the parts in `mask` (bit `n` is part `n`) repaired: every gauge of each of them
/// is 0.
pub fn clear_parts(gauges: &mut [u32], mask: u16) {
    for part in (0..SERVICE_PARTS).filter(|part| mask >> part & 1 == 1) {
        for gauge in part_gauges(part) {
            if let Some(g) = gauges.get_mut(gauge) {
                *g = 0;
            }
        }
    }
}

/// The seconds the game's service area takes to repair a part of `damage` when its car's table
/// gives the part `low` and `high` seconds: none when there is no damage, else `low` and the
/// span to `high` in 99 steps of damage (rounded to the nearest second).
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

/// A car's service table: for each of the 14 parts the seconds of repair at the least damage and
/// at the most, and the four flat times (the gear ratio's, the tyre's, the ride height's and the
/// stiffness's).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(feature = "host"), non_exhaustive)]
pub struct ServiceTable {
    pub pairs: [(u32, u32); SERVICE_PARTS],
    pub flat: [u32; 4],
}

impl ServiceTable {
    /// The 16 repair times of a car with `damages` (the part's figure; the gearbox's and the
    /// tyres' are their flat times, as in the service area, whatever the damage).
    pub fn times(&self, damages: &[u32; SERVICE_PARTS]) -> [u32; TIMES] {
        let mut times = [0; TIMES];
        for part in 0..SERVICE_PARTS {
            let (low, high) = self.pairs[part];
            times[part] = repair_seconds(low, high, damages[part]);
        }
        times[12..].copy_from_slice(&self.flat);
        times
    }

    pub fn write(&self, out: &mut crate::wire::Out) {
        for &(low, high) in &self.pairs {
            out.u32(low).u32(high);
        }
        for &flat in &self.flat {
            out.u32(flat);
        }
    }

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

/// The work done so far at one service.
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
