//! The career's arithmetic, with no game in it: what things cost, what a race pays, where a time
//! places among the rivals, what repairs cost. Every figure is a whole number of money units or
//! of the game's own units (metres, milliseconds, thousandths).

/// The money a new career starts with.
pub const START_MONEY: i64 = 20_000;
/// The most money a career holds: a stored figure above it is refused, a prize that would pass it
/// stops at it.
pub const MOST_MONEY: i64 = 1_000_000_000;
/// How many cars the garage sells.
pub const CARS_FOR_SALE: usize = 3;
/// How many events the calendar has.
pub const EVENTS: usize = 5;
/// The upgrades: the car's power, grip and brakes.
pub const UPGRADES: usize = 3;
/// The most levels an upgrade has.
pub const MAX_LEVEL: u8 = 3;
/// The game's damage gauges (the 51 of a race's results) and the ones that are the four tyres and
/// their mean (the last five).
pub const GAUGES: usize = 51;
pub const TYRE_FIRST: usize = 46;

/// What a car costs: a base and more for its engine's bhp.
pub fn car_price(power_hp: u32) -> i64 {
    2000 + i64::from(power_hp) * 10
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

/// The time rival `j` (from 0, the best) takes over a stage of `length_m`, in milliseconds: the
/// field's pace rises with the skill, and each rival after the first is a little slower.
pub fn rival_time_ms(length_m: u32, skill: u8, j: usize) -> u32 {
    // Metres per second, in tenths.
    let pace = 240 + 2 * i64::from(skill) - 5 * j as i64;
    let ms = i64::from(length_m) * 10_000 / pace.max(1);
    u32::try_from(ms).unwrap_or(u32::MAX)
}

/// The player's place (1 first) with `time_ms` among the rivals of the event.
pub fn place_of(time_ms: u32, length_m: u32, terms: Terms) -> usize {
    1 + (0..terms.rivals)
        .filter(|&j| rival_time_ms(length_m, terms.skill, j) < time_ms)
        .count()
}

/// What the repairs cost: the body (every gauge but the tyres) and the tyres.
pub fn repair_costs(damage: &[u32]) -> (i64, i64) {
    let sum = |gauges: &[u32]| gauges.iter().map(|&g| i64::from(g.min(100))).sum::<i64>();
    let split = TYRE_FIRST.min(damage.len());
    let (body, tyres) = damage.split_at(split);
    (sum(body), sum(tyres))
}

/// The damage with the body repaired (everything before the tyres 0).
pub fn body_repaired(damage: &[u32]) -> Vec<u32> {
    let mut repaired = damage.to_vec();
    let split = TYRE_FIRST.min(repaired.len());
    repaired[..split].fill(0);
    repaired
}

/// The damage with new tyres (the tyres and their mean 0).
pub fn tyres_renewed(damage: &[u32]) -> Vec<u32> {
    let mut renewed = damage.to_vec();
    let split = TYRE_FIRST.min(renewed.len());
    renewed[split..].fill(0);
    renewed
}

/// A time as `m:ss.t`.
pub fn clock(ms: u32) -> String {
    format!("{}:{:02}.{}", ms / 60_000, ms / 1000 % 60, ms / 100 % 10)
}

/// `text` cut to `most` characters, with `..` at the cut.
pub fn fit(text: &str, most: usize) -> String {
    // A key of the mod's texts is replaced by the game: cutting it would name another key.
    if text.starts_with("text:") || text.chars().count() <= most {
        return text.to_owned();
    }
    let mut cut: String = text.chars().take(most.saturating_sub(2)).collect();
    cut.push_str("..");
    cut
}

/// The word for a place.
pub fn ordinal(place: usize) -> String {
    let suffix = match (place % 10, place % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{place}{suffix}")
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn a_quicker_time_places_higher_and_better_rivals_are_quicker() {
        let t = terms(2);
        let quick = rival_time_ms(4000, t.skill, 0) - 1;
        assert_eq!(place_of(quick, 4000, t), 1);
        assert_eq!(place_of(u32::MAX, 4000, t), 1 + t.rivals);
        assert!(rival_time_ms(4000, 80, 0) < rival_time_ms(4000, 20, 0));
        assert!(rival_time_ms(4000, 50, 3) > rival_time_ms(4000, 50, 0));
    }

    #[test]
    fn repairs_are_priced_by_the_gauges_and_split_body_and_tyres() {
        let mut damage = vec![0u32; GAUGES];
        assert_eq!(repair_costs(&damage), (0, 0));
        damage[3] = 10;
        damage[TYRE_FIRST] = 20;
        damage[GAUGES - 1] = 20;
        assert_eq!(repair_costs(&damage), (10, 40));
        assert_eq!(repair_costs(&[]), (0, 0));
        let body = body_repaired(&damage);
        assert_eq!(repair_costs(&body), (0, 40));
        let tyres = tyres_renewed(&damage);
        assert_eq!(repair_costs(&tyres), (10, 0));
        // Values past 100 are not charged past 100.
        assert_eq!(repair_costs(&[1000]), (100, 0));
    }

    #[test]
    fn times_and_words() {
        assert_eq!(clock(192_400), "3:12.4");
        assert_eq!(clock(5_000), "0:05.0");
        assert_eq!(ordinal(1), "1st");
        assert_eq!(ordinal(2), "2nd");
        assert_eq!(ordinal(3), "3rd");
        assert_eq!(ordinal(4), "4th");
        assert_eq!(ordinal(11), "11th");
        assert_eq!(ordinal(22), "22nd");
        assert_eq!(fit("short", 10), "short");
        assert_eq!(fit("a very long name", 8), "a very..");
    }
}
