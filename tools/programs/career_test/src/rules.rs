//! The career's arithmetic, with no game in it: what things cost, what a rally pays by the place
//! the game ranked the player at, what repairs cost. Every figure is a whole number of money units or
//! of the game's own units (metres, milliseconds, thousandths).

use rc2k_program::service::{SETUPS, most_seconds};

/// The money a new career starts with.
pub const START_MONEY: i64 = 20_000;
/// The most money a career holds: a stored figure above it is refused, a prize that would pass it
/// stops at it.
pub const MOST_MONEY: i64 = 1_000_000_000;
/// How many cars the dealer sells.
pub const CARS_FOR_SALE: usize = 8;
/// How many events the calendar has.
pub const EVENTS: usize = 5;
/// The upgrades: the car's power, grip and brakes.
pub const UPGRADES: usize = 3;
/// The most levels an upgrade has.
pub const MAX_LEVEL: u8 = 3;
/// The game's damage gauges (the 51 of a race's results).
pub const GAUGES: usize = 51;

/// The weather of an event: the stages' own, or one the career gives every stage of the rally.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weather {
    /// As the game's rally has it.
    Own,
    Rain,
    Night,
    Snow,
}

/// The weather of event `n` (from 0): the first in the stages' own, then one of each kind the
/// career shows (rain, night, snow), the last in the stages' own again.
pub fn weather(n: usize) -> Weather {
    match n {
        1 => Weather::Rain,
        2 => Weather::Night,
        3 => Weather::Snow,
        _ => Weather::Own,
    }
}

/// The key of the events page's text that puts the weather before an event's name (`{0}` the
/// name), so that it shows however much of the name is cut; none for the stages' own weather.
pub fn weather_key(weather: Weather) -> Option<&'static str> {
    match weather {
        Weather::Own => None,
        Weather::Rain => Some("event_rain"),
        Weather::Night => Some("event_night"),
        Weather::Snow => Some("event_snow"),
    }
}

/// What a car costs: a base and more for its engine's bhp.
pub fn car_price(power_hp: u32) -> i64 {
    2000 + i64::from(power_hp) * 70
}

/// Which of `count` cars, dearest last, the dealer sells: `CARS_FOR_SALE` of them spread over the whole
/// range, the cheapest first and the dearest last (all of them when there are no more than that).
pub fn for_sale(count: usize) -> Vec<usize> {
    if count <= CARS_FOR_SALE {
        return (0..count).collect();
    }
    (0..CARS_FOR_SALE)
        .map(|n| n * (count - 1) / (CARS_FOR_SALE - 1))
        .collect()
}

/// How a car stands in the dealer's car choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dealing {
    /// The player's car already.
    Owned,
    /// Dearer than the money.
    TooDear,
    /// It can be bought.
    Buy,
}

pub fn dealing(price: i64, money: i64, owned: bool) -> Dealing {
    if owned {
        Dealing::Owned
    } else if price > money {
        Dealing::TooDear
    } else {
        Dealing::Buy
    }
}

/// The modifier (thousandths of the car's figure) an upgrade level gives; a level 0 to MAX_LEVEL stays near the car's own figure.
pub fn modifier(level: u8) -> u16 {
    1000 + 60 * u16::from(level.min(MAX_LEVEL))
}

/// What the step from `level` to the next costs (none at the top).
pub fn upgrade_price(level: u8) -> Option<i64> {
    (level < MAX_LEVEL).then(|| 1000 * (i64::from(level) + 1))
}

/// An event's terms: its entry fee, the skill of the rivals and how many there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Terms {
    pub fee: i64,
    pub skill: u8,
    pub rivals: usize,
}

/// The terms of event `n` (from 0): dearer, with better and more rivals, each one up.
pub fn terms(n: usize) -> Terms {
    let n = n.min(EVENTS - 1);
    Terms {
        fee: 300 + 200 * n as i64,
        skill: (20 + 15 * n) as u8,
        rivals: 3 + n.min(4),
    }
}

/// What a place pays at an event with the fee `fee`: the win pays five fees, then three, two, one,
/// and nothing for the rest.
pub fn prize(place: usize, fee: i64) -> i64 {
    match place {
        1 => 5 * fee,
        2 => 3 * fee,
        3 => 2 * fee,
        4 => fee,
        _ => 0,
    }
}

/// The money after a prize: never above `MOST_MONEY`.
pub fn paid(money: i64, prize: i64) -> i64 {
    money.saturating_add(prize).clamp(0, MOST_MONEY)
}

/// The place in a list of `len` rivals of the one `j` of event `n` races: none when the list is empty.
pub fn rival_slot(n: usize, j: usize, len: usize) -> Option<usize> {
    (2 * n + 3 * j).checked_rem(len)
}

/// The parts the service repairs, in the order the game tells them in: engine, body, exhaust,
/// electrics, turbo, lights, cooling, steering, clutch, suspension, differential, brakes, gearbox,
/// tyres.
pub const PARTS: usize = 14;

/// What repairing a part costs for each point of its damage (0 to 100), by part. A mod's own
/// prices: change a figure and the repair page charges it.
pub const REPAIR_PRICE_PER_POINT: [i64; PARTS] = [6, 4, 2, 3, 5, 1, 3, 2, 4, 3, 5, 3, 6, 3];

/// What repairing `part` at `damage` costs (damage past 100 is not charged past 100).
pub fn part_price(part: usize, damage: u32) -> i64 {
    REPAIR_PRICE_PER_POINT.get(part).copied().unwrap_or(0) * i64::from(damage.min(100))
}

/// A part at the service: its damage and the seconds the game's service area would take to repair it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Part {
    pub damage: u32,
    pub seconds: u32,
}

/// Why a repair is not done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotRepaired {
    /// The part has no damage.
    Sound,
    NoMoney,
    NoTime,
}

/// What repairing `part` costs when the player has `money` and `seconds_left` of the service's
/// time: its price, or why not.
pub fn repair_check(
    part: usize,
    parts: &[Part; PARTS],
    money: i64,
    seconds_left: u32,
) -> Result<i64, NotRepaired> {
    let at = parts
        .get(part)
        .filter(|p| p.damage > 0)
        .ok_or(NotRepaired::Sound)?;
    let price = part_price(part, at.damage);
    if price > money {
        Err(NotRepaired::NoMoney)
    } else if at.seconds > seconds_left {
        Err(NotRepaired::NoTime)
    } else {
        Ok(price)
    }
}

/// The parts "repair all" does: the most damaged first, each one that still fits the money and the
/// time left. The parts' mask (a bit for each), the price and the seconds.
pub fn plan_all(parts: &[Part; PARTS], money: i64, seconds_left: u32) -> (u16, i64, u32) {
    let mut order: Vec<usize> = (0..PARTS).filter(|&k| parts[k].damage > 0).collect();
    order.sort_by_key(|&k| std::cmp::Reverse(parts[k].damage));
    let (mut mask, mut spent, mut used) = (0u16, 0i64, 0u32);
    for k in order {
        if let Ok(price) = repair_check(k, parts, money - spent, seconds_left - used) {
            mask |= 1 << k;
            spent += price;
            used += parts[k].seconds;
        }
    }
    (mask, spent, used)
}

/// What each setup's change costs (gear ratio, tyre, ride height, suspension stiffness, brake
/// balance, steering sensitivity): charged once at a service for a setup that is not as the
/// service found it, and given back when it is put back. The last two are free, as they take no
/// time.
pub const SETUP_PRICE: [i64; SETUPS] = [150, 200, 100, 100, 0, 0];

/// The seconds of the service between rallies, the time the game's first service of a rally gives
/// (the 40 minutes the first service record of the game's rallies has). It has no overrun: the
/// time a stage's penalty would be added to is not there between rallies.
pub const GARAGE_SECONDS: u32 = 2400;

/// What repairing every part costs, from each part's damage (0 to 100).
pub fn repair_total(damages: &[u32; PARTS]) -> i64 {
    let mut total = 0;
    for (part, damage) in damages.iter().enumerate() {
        total += part_price(part, *damage);
    }
    total
}

/// The seconds of work a service allows: with the overrun the game's service has, `available` and
/// the most the overrun goes to; without it only `available`.
pub fn work_limit(overrun: bool, available: u32) -> u32 {
    if overrun {
        most_seconds(available)
    } else {
        available
    }
}

/// What a setup change at `price` leaves the money at when the setup goes from `was` to `now`
/// with `start` the value it had when the service began: the price paid for a change begun, given
/// back for one undone. None: the money does not cover it.
pub fn setup_money(money: i64, price: i64, start: u32, was: u32, now: u32) -> Option<i64> {
    match (was != start, now != start) {
        (false, true) => (money >= price).then(|| money - price),
        (true, false) => Some(paid(money, price)),
        _ => Some(money),
    }
}

/// A number of seconds as `m:ss`.
pub fn seconds_clock(seconds: u32) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// A time as `m:ss.t`.
pub fn clock(ms: u32) -> String {
    format!("{}:{:02}.{}", ms / 60_000, ms / 1000 % 60, ms / 100 % 10)
}

/// `text` cut to `most` characters, with `..` at the cut.
pub fn fit(text: &str, most: usize) -> String {
    // A key of the mod's texts (`text:...`, a line of mods/career_test/lang/en.toml or pt.toml)
    // is replaced by the game: cutting it would name another key.
    if text.starts_with("text:") || text.chars().count() <= most {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(most.saturating_sub(2)).collect();
    cut.push_str("..");
    cut
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dealer_sells_cars_from_the_cheapest_to_the_dearest() {
        assert_eq!(for_sale(3), vec![0, 1, 2]);
        assert_eq!(
            for_sale(CARS_FOR_SALE),
            (0..CARS_FOR_SALE).collect::<Vec<_>>()
        );
        let spread = for_sale(34);
        assert_eq!(spread.len(), CARS_FOR_SALE);
        assert_eq!((spread[0], spread[CARS_FOR_SALE - 1]), (0, 33));
        assert!(spread.windows(2).all(|pair| pair[0] < pair[1]));
        // Some car is out of the start money's reach, and some is within it.
        assert!(car_price(100) < START_MONEY && car_price(400) > START_MONEY);
    }

    #[test]
    fn a_car_is_owned_too_dear_or_to_buy() {
        assert_eq!(dealing(5000, 1000, true), Dealing::Owned);
        assert_eq!(dealing(5000, 4999, false), Dealing::TooDear);
        assert_eq!(dealing(5000, 5000, false), Dealing::Buy);
    }

    #[test]
    fn upgrade_levels_stay_near_the_cars_own_figure() {
        for level in 0..=MAX_LEVEL {
            assert!((800..=1250).contains(&modifier(level)));
        }
        assert_eq!(modifier(0), 1000);
        assert_eq!(modifier(200), modifier(MAX_LEVEL));
        assert_eq!(upgrade_price(0), Some(1000));
        assert_eq!(upgrade_price(2), Some(3000));
        assert_eq!(upgrade_price(MAX_LEVEL), None);
    }

    #[test]
    fn the_calendar_shows_each_weather_once_and_each_says_it() {
        let all: Vec<Weather> = (0..EVENTS).map(weather).collect();
        for kind in [Weather::Rain, Weather::Night, Weather::Snow] {
            assert_eq!(all.iter().filter(|w| **w == kind).count(), 1, "{kind:?}");
        }
        assert_eq!(all[0], Weather::Own);
        let keys = [Weather::Rain, Weather::Night, Weather::Snow].map(weather_key);
        assert!(keys.iter().all(Option::is_some));
        assert!(
            keys.iter()
                .enumerate()
                .all(|(n, k)| !keys[n + 1..].contains(k))
        );
        assert_eq!(weather_key(Weather::Own), None);
    }

    #[test]
    fn the_events_get_harder_and_dearer() {
        for n in 1..EVENTS {
            assert!(terms(n).fee > terms(n - 1).fee);
            assert!(terms(n).skill > terms(n - 1).skill);
            assert!(terms(n).rivals >= terms(n - 1).rivals);
        }
        assert!(terms(EVENTS - 1).rivals <= 7);
        assert!(terms(EVENTS - 1).skill <= 100);
        assert_eq!(terms(99), terms(EVENTS - 1));
    }

    #[test]
    fn money_never_wraps_or_passes_the_most() {
        assert_eq!(paid(100, 50), 150);
        assert_eq!(paid(MOST_MONEY - 1, 1_000), MOST_MONEY);
        assert_eq!(paid(i64::MAX, i64::MAX), MOST_MONEY);
        assert_eq!(paid(5, -10), 0);
    }

    #[test]
    fn no_rivals_give_no_slot() {
        assert_eq!(rival_slot(1, 2, 0), None);
        assert_eq!(rival_slot(1, 2, 5), Some(3));
    }

    #[test]
    fn a_win_pays_most_and_the_back_of_the_field_nothing() {
        assert_eq!(prize(1, 300), 1500);
        assert_eq!(prize(4, 300), 300);
        assert_eq!(prize(5, 300), 0);
        assert!(prize(1, 300) > prize(2, 300));
    }

    fn parts(damaged: &[(usize, u32, u32)]) -> [Part; PARTS] {
        let mut parts = [Part::default(); PARTS];
        for &(k, damage, seconds) in damaged {
            parts[k] = Part { damage, seconds };
        }
        parts
    }

    #[test]
    fn a_part_is_repaired_for_its_price_by_its_damage_if_money_and_time_allow() {
        let p = parts(&[(0, 40, 300), (3, 10, 100), (13, 100, 600)]);
        assert_eq!(part_price(0, 40), 240);
        assert_eq!(part_price(0, 500), 600);
        assert_eq!(repair_check(0, &p, 240, 300), Ok(240));
        assert_eq!(repair_check(0, &p, 239, 300), Err(NotRepaired::NoMoney));
        assert_eq!(repair_check(0, &p, 1000, 299), Err(NotRepaired::NoTime));
        assert_eq!(repair_check(1, &p, 1000, 999), Err(NotRepaired::Sound));
        assert_eq!(repair_check(PARTS, &p, 1000, 999), Err(NotRepaired::Sound));
        // The money is looked at first: a part that costs too much says so, not the time.
        assert_eq!(repair_check(13, &p, 10, 0), Err(NotRepaired::NoMoney));
    }

    #[test]
    fn repair_all_takes_the_worst_first_and_what_still_fits() {
        let p = parts(&[(0, 40, 300), (3, 10, 100), (13, 100, 600)]);
        // Everything fits.
        assert_eq!(
            plan_all(&p, 10_000, 1000),
            (0b10_0000_0000_1001, 300 + 240 + 30, 1000)
        );
        // Time for the tyres (600) and the electrics (100) but not the engine (300) after the tyres.
        assert_eq!(plan_all(&p, 10_000, 700), (0b10_0000_0000_1000, 330, 700));
        // Money for the engine and the electrics only.
        assert_eq!(plan_all(&p, 280, 1000), (0b1001, 270, 400));
        assert_eq!(plan_all(&p, 0, 1000).0, 0);
        assert_eq!(plan_all(&parts(&[]), 100, 100).0, 0);
    }

    #[test]
    fn a_setup_is_paid_when_changed_and_given_back_when_put_back() {
        assert_eq!(setup_money(500, 150, 2, 2, 3), Some(350));
        assert_eq!(setup_money(100, 150, 2, 2, 3), None);
        // A further step of a change already paid costs nothing more.
        assert_eq!(setup_money(350, 150, 2, 3, 4), Some(350));
        assert_eq!(setup_money(350, 150, 2, 4, 2), Some(500));
        assert_eq!(setup_money(0, 0, 50, 50, 60), Some(0));
        assert_eq!(work_limit(true, 900), 1800);
        assert_eq!(work_limit(false, 900), 900);
        let mut damages = [0; PARTS];
        damages[0] = 40;
        damages[3] = 10;
        assert_eq!(repair_total(&damages), 270);
    }

    #[test]
    fn times_and_words() {
        assert_eq!(seconds_clock(2400), "40:00");
        assert_eq!(seconds_clock(75), "1:15");
        assert_eq!(clock(192_400), "3:12.4");
        assert_eq!(clock(5_000), "0:05.0");
        assert_eq!(fit("short", 10), "short");
        assert_eq!(fit("a very long name", 8), "a very..");
    }
}
