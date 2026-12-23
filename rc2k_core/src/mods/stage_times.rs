//! The times a stage of a mod sets for the computer drivers, in its manifest's `[times]` table, and
//! the rules that fit a stage's times to its length.
//!
//! All the times are in hundredths of a second (the unit of a car's stage time: a pilot drives a
//! 1657 m stage in about 5400 of them). A game stage's four **class times** (the pace of each
//! class of driver) are for the whole stage: the single rally's and the time trial's made-up best
//! times are made from the first (plus a fixed slack), and the championships' and the events'
//! computer drivers' stage times from all four. A stage of a mod is driven as its base stage, so
//! unless it says otherwise it has the base's class times scaled by the stage's length over the
//! base's (`fit`): the same pace over a different distance.
//!
//! What shows of the computer drivers on a stage of a mod (it is raced in a single rally, a time
//! trial or the arcade, not in a championship) is the stage's ten best times in the lists, and in a
//! time trial the car's time against each of them at every timed place. The table of rivals by
//! timed place makes those ten from its first ten rows: each time is the row's finish, each of the
//! entry's checkpoints the row's time at the place. The other 80 rows are the table's, kept for
//! the later lanes that measure a stage. `[times]` sets the table by hand:
//!
//! ```text
//! [times]
//! class = [4727, 5100, 5300, 5500]    the four class times
//! fastest = [1500, 3100, 4727]        the fastest rival's time at each timed place and the finish
//! gap = 20                            hundredths between two rivals next to each other
//! [[times.rival]]
//! rival = 12                          rival 13's own times (the first is 0), laid over the above
//! at = [1700, 3500, 5200]
//! ```

use serde::Deserialize;
use std::ops::RangeInclusive;

/// The rivals of a single race (`physics::splits::RIVALS`).
pub const RIVALS: usize = 90;
/// The most timed places a stage has besides its start: its splits (at most 14) and its finish.
pub const MOST_GATES: usize = 15;
/// The times a stage may have, in hundredths of a second: from a second to a day.
pub const TIME: RangeInclusive<u32> = 100..=8_640_000;
/// The gap between two rivals next to each other, in hundredths of a second.
pub const GAP: RangeInclusive<u32> = 0..=60_000;
/// Metres in a mile, and the length the stage table keeps in hundredths of a mile.
const METRES_PER_MILE_MM: u64 = 1_609_344;

/// A rival's own times at the timed places, laid over what the fastest time and the gap make.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RivalTimes {
    /// The rival, counted from 0 (the fastest).
    pub rival: u32,
    /// The time at each timed place, the splits first and the finish last.
    pub at: Vec<u32>,
}

/// What a stage sets of its computer drivers' times; nothing set is the base stage's, fitted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StageTimes {
    /// The four class times.
    pub class: Option<[u32; 4]>,
    /// The fastest rival's time at each timed place (the splits, then the finish): the rest follow
    /// at `gap` apart.
    pub fastest: Option<Vec<u32>>,
    /// The step between two rivals next to each other; blank is `default_gap` of the finish.
    pub gap: Option<u32>,
    /// Rivals' times set one by one, by rival.
    pub rivals: Vec<RivalTimes>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Raw {
    class: Option<[u32; 4]>,
    fastest: Option<Vec<u32>>,
    gap: Option<u32>,
    #[serde(default)]
    rival: Vec<RawRival>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRival {
    rival: u32,
    at: Vec<u32>,
}

/// A time that is not one a stage may have.
fn time_problem(what: &str, t: u32) -> Option<String> {
    (!TIME.contains(&t)).then(|| {
        format!(
            "{what} is {t}: a time is {} to {} (hundredths of a second)",
            TIME.start(),
            TIME.end()
        )
    })
}

/// A row of times that is not one that rises from place to place.
fn rising_problem(what: &str, row: &[u32]) -> Option<String> {
    if row.is_empty() || row.len() > MOST_GATES {
        return Some(format!(
            "{what} has {} times: one for each timed place of the stage, 1 to {MOST_GATES} (the splits and the finish)",
            row.len()
        ));
    }
    for (k, &t) in row.iter().enumerate() {
        if let Some(why) = time_problem(&format!("{what}, time {}", k + 1), t) {
            return Some(why);
        }
        if k > 0 && t <= row[k - 1] {
            return Some(format!(
                "{what}: time {} ({t}) is not after time {} ({}): the times rise along the stage",
                k + 1,
                k,
                row[k - 1]
            ));
        }
    }
    None
}

/// Four class times that do not rise from the fastest class to the slowest.
fn class_order_problem(class: &[u32; 4]) -> Option<String> {
    (1..class.len())
        .find(|&c| class[c] <= class[c - 1])
        .map(|c| {
            format!(
                "`class`: class {} ({}) is not after class {} ({}): the class times rise from the fastest class to the slowest",
                c + 1,
                class[c],
                c,
                class[c - 1]
            )
        })
}

impl StageTimes {
    /// The times a manifest's `[times]` table sets, checked; the reason when they are not a
    /// stage's.
    pub fn of(raw: Raw) -> Result<StageTimes, String> {
        Self::unchecked(raw)?.checked()
    }

    /// The times a manifest's `[times]` table writes, their numbers as they are (`checked` holds
    /// them to the rules). Refused: a rival written twice, of which only one could be kept.
    pub fn unchecked(raw: Raw) -> Result<StageTimes, String> {
        let mut rivals: Vec<RivalTimes> = Vec::new();
        for r in raw.rival {
            if rivals.iter().any(|o| o.rival == r.rival) {
                return Err(format!("rival {} has its times set twice", r.rival));
            }
            rivals.push(RivalTimes {
                rival: r.rival,
                at: r.at,
            });
        }
        Ok(StageTimes {
            class: raw.class,
            fastest: raw.fastest,
            gap: raw.gap,
            rivals,
        })
    }

    /// The times in their order and checked: the reason when they are not a stage's (a time out of
    /// range, times that do not rise along the stage, a rival past the 90, rows of different
    /// lengths, a `gap` without `fastest`).
    pub fn checked(mut self) -> Result<StageTimes, String> {
        if let Some(class) = self.class {
            for (c, &t) in class.iter().enumerate() {
                if let Some(why) = time_problem(&format!("`class`, class {}", c + 1), t) {
                    return Err(why);
                }
            }
            if let Some(why) = class_order_problem(&class) {
                return Err(why);
            }
        }
        if let Some(fastest) = &self.fastest
            && let Some(why) = rising_problem("`fastest`", fastest)
        {
            return Err(why);
        }
        if let Some(gap) = self.gap {
            if self.fastest.is_none() {
                return Err("`gap` is the step after `fastest`, which is not there".into());
            }
            if !GAP.contains(&gap) {
                return Err(format!(
                    "`gap` is {gap}: between {} and {} (hundredths of a second)",
                    GAP.start(),
                    GAP.end()
                ));
            }
        }
        for r in &self.rivals {
            if r.rival as usize >= RIVALS {
                return Err(format!(
                    "`rival` {} is past the {RIVALS} rivals (0 to {})",
                    r.rival,
                    RIVALS - 1
                ));
            }
            if let Some(why) = rising_problem(&format!("rival {}'s `at`", r.rival), &r.at) {
                return Err(why);
            }
        }
        if self.fastest.is_none()
            && let Some(r) = self.rivals.first()
        {
            return Err(format!(
                "rival {}'s own times are set, and `fastest`, which makes the others', is not",
                r.rival
            ));
        }
        self.rivals.sort_by_key(|r| r.rival);
        if let Some(pair) = self.rivals.windows(2).find(|p| p[0].rival == p[1].rival) {
            return Err(format!("rival {} has its times set twice", pair[0].rival));
        }
        if let Some(n) = self.places()
            && let Some(r) = self.rivals.iter().find(|r| r.at.len() != n)
        {
            return Err(format!(
                "rival {}'s `at` has {} times, the others {n}: every row has one time for each timed place",
                r.rival,
                r.at.len()
            ));
        }
        Ok(self)
    }

    /// Why the times cannot follow the stage's race direction being reversed, if they cannot: the
    /// fastest times and the rivals' own are times at timed places counted from the start, and the
    /// places of the reversed road are not those of the road (the spacing starts at the other end),
    /// so they cannot be mapped. The class times and the gap are for the whole stage and stay.
    pub fn why_not_reversed(fastest_set: bool, rivals_set: bool) -> Option<String> {
        let what = match (fastest_set, rivals_set) {
            (false, false) => return None,
            (true, false) => "the fastest times",
            (false, true) => "the times set by hand for single rivals",
            (true, true) => "the fastest times and the times set by hand for single rivals",
        };
        Some(format!(
            "the stage's computer drivers' times include {what}, per timed place from the start, which cannot be mapped onto the reversed road's places: clear them in Stage details first (and type them again after)"
        ))
    }

    /// Whether nothing is set.
    pub fn is_empty(&self) -> bool {
        *self == StageTimes::default()
    }

    /// The `[times]` table as text (empty when nothing is set), for a manifest.
    pub fn manifest_text(&self) -> String {
        if self.is_empty() {
            return String::new();
        }
        let list = |v: &[u32]| v.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
        let mut text = String::from("\n[times]\n");
        if let Some(c) = self.class {
            text.push_str(&format!("class = [{}]\n", list(&c)));
        }
        if let Some(f) = &self.fastest {
            text.push_str(&format!("fastest = [{}]\n", list(f)));
        }
        if let Some(g) = self.gap {
            text.push_str(&format!("gap = {g}\n"));
        }
        for r in &self.rivals {
            text.push_str(&format!(
                "\n[[times.rival]]\nrival = {}\nat = [{}]\n",
                r.rival,
                list(&r.at)
            ));
        }
        text
    }

    /// The number of timed places the times are for (the splits and the finish); none when the
    /// stage sets no rivals' times.
    pub fn places(&self) -> Option<usize> {
        self.fastest
            .as_ref()
            .map(Vec::len)
            .or_else(|| self.rivals.first().map(|r| r.at.len()))
    }
}

/// A time as the editor reads it, in hundredths of a second: a whole number of hundredths
/// (`8345`), or minutes and seconds as written (`1:23.45`, `1:23`, `83.45`). `None` when it is
/// none of them.
pub fn parse_time(text: &str) -> Option<u32> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    if text.bytes().all(|b| b.is_ascii_digit()) {
        return text.parse().ok();
    }
    let (minutes, seconds) = match text.split_once(':') {
        Some((m, s)) => (m.parse::<u32>().ok()?, s),
        None => (0, text),
    };
    let (whole, fraction) = seconds.split_once('.').unwrap_or((seconds, ""));
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() || !digits(whole) || !digits(fraction) || fraction.len() > 2 {
        return None;
    }
    let hundredths = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<u32>().ok()? * 10,
        _ => fraction.parse::<u32>().ok()?,
    };
    minutes
        .checked_mul(6000)?
        .checked_add(whole.parse::<u32>().ok()?.checked_mul(100)?)?
        .checked_add(hundredths)
}

/// A time of hundredths of a second as it is shown: `m:ss.cc`.
pub fn clock(hundredths: u32) -> String {
    format!(
        "{}:{:02}.{:02}",
        hundredths / 6000,
        hundredths / 100 % 60,
        hundredths % 100
    )
}

/// A time scaled to a stage of `length_m` metres from one of `base_hundredths` hundredths of a
/// mile (the stage table's unit): the same pace over the other distance, rounded to the nearest
/// hundredth and kept to `TIME`. A base of no length leaves the time as it is.
pub fn fit(time: u32, base_hundredths: u32, length_m: u32) -> u32 {
    if base_hundredths == 0 || length_m == 0 {
        return time;
    }
    // time x metres / (hundredths x 16.09344 m), in whole numbers.
    let top = u64::from(time) * u64::from(length_m) * 100_000;
    let bottom = u64::from(base_hundredths) * METRES_PER_MILE_MM;
    let fitted = (top + bottom / 2) / bottom;
    let least = (*TIME.start()).min(time);
    fitted.clamp(u64::from(least), u64::from(*TIME.end())) as u32
}

/// A made-up best time (a game stage's class time plus the fixed slack) of a stage of another length:
/// the slack is the one for the base stage's length, so the stage has the slack of the same pace
/// over its own. A stage with no length of its own keeps `time`.
pub fn fit_made_up(time: u32, slack: u32, base_hundredths: u32, length_m: Option<u32>) -> u32 {
    let Some(length_m) = length_m else {
        return time;
    };
    let fitted =
        i64::from(time) + i64::from(fit(slack, base_hundredths, length_m)) - i64::from(slack);
    fitted.clamp(0, i64::from(u32::MAX)) as u32
}

/// Whether the times a stage sets for each timed place from its start (`StageTimes::places`) are
/// laid in the table of stage set `set` (0 .. 3: the first group's stage page, the second's, then
/// the times a race of each group sets) for the stage a rally lists as `listed`: only where the
/// stage is driven the way the road was built, because the timed places of the reversed road are
/// not those counted from the start. The other tables have the class times' fitted ones.
pub fn per_place_in_set(listed: super::rally::Direction, set: usize) -> bool {
    super::rally::direction_in_group(listed, set as u32) == 0
}

/// The four class times a stage has: its own `class`, else the base's fitted to its length (the
/// base's when it sets no length) and to its road: each scaled by `pace`, how much slower a metre
/// of the stage's route is than a metre of the base's (`stage_pace::against_base`, in
/// ten-thousandths), when the stage has a route the pace is known of. Each kept to `TIME`.
pub fn class_times(
    set: &StageTimes,
    base: [u32; 4],
    base_hundredths: u32,
    length_m: Option<u32>,
    pace: Option<u32>,
) -> [u32; 4] {
    set.class.unwrap_or_else(|| {
        let mut out = match length_m {
            Some(m) => base.map(|t| fit(t, base_hundredths, m)),
            None => base,
        };
        if let Some(pace) = pace {
            let unit = u64::from(super::stage_pace::PROPORTION);
            for t in &mut out {
                let scaled = (u64::from(*t) * u64::from(pace) + unit / 2) / unit;
                *t = scaled.clamp(u64::from(*TIME.start()), u64::from(*TIME.end())) as u32;
            }
        }
        out
    })
}

/// The fastest rival's time at each timed place of a stage whose fastest finish is `finish`: the
/// share of the finish time that the place's way along the route (`ways`, in metres, the finish
/// last) is of the route. Rising, so long as the ways do and `finish` is at least `ways.len()` x
/// 2 hundredths; the last is `finish`.
pub fn default_fastest(finish: u32, ways: &[f64]) -> Vec<u32> {
    let total = ways.last().copied().unwrap_or(0.0);
    if total <= 0.0 {
        return vec![finish; ways.len().min(1)];
    }
    let mut out: Vec<u32> = ways
        .iter()
        .map(|&w| (f64::from(finish) * w / total).round() as u32)
        .collect();
    // Never two the same (a place a hundredth after the one before at the least).
    for k in 1..out.len() {
        out[k] = out[k].max(out[k - 1] + 1);
    }
    out
}

/// The step between two rivals when none is set: the game's own proportion of its rivals' step
/// (1000) to the fastest rival's finish (12000), of the stage's fastest finish; at least 1.
pub fn default_gap(fastest_finish: u32) -> u32 {
    (fastest_finish / 12).max(1)
}

/// What a rival's own row is, with the rest of the table: the time of each rival at each timed
/// place, as the quick mode (`fastest` and `gap`) makes them with the rows set by hand laid over.
/// Refused when a row's length is not the stage's timed places, `places`, or a rival's times do not
/// rise (a hand-set row between two of the quick mode's may not).
pub fn rival_table(set: &StageTimes, places: usize) -> Result<Option<Vec<Vec<u32>>>, String> {
    let Some(fastest) = set.fastest.as_ref() else {
        if set.rivals.is_empty() {
            return Ok(None);
        }
        return Err(
            "rivals' own times are set, and `fastest`, which makes the others', is not".into(),
        );
    };
    if fastest.len() != places {
        return Err(format!(
            "`fastest` has {} times and the stage has {places} timed places (its splits and its finish)",
            fastest.len()
        ));
    }
    let finish = *fastest.last().expect("checked: at least one time");
    let gap = set.gap.unwrap_or_else(|| default_gap(finish));
    let mut table: Vec<Vec<u32>> = (0..RIVALS as u32)
        .map(|c| fastest.iter().map(|&t| t.saturating_add(c * gap)).collect())
        .collect();
    for r in &set.rivals {
        if r.at.len() != places {
            return Err(format!(
                "rival {}'s `at` has {} times and the stage has {places} timed places",
                r.rival,
                r.at.len()
            ));
        }
        table[r.rival as usize] = r.at.clone();
    }
    // The rivals are in finishing order: the list's ten best times are the first ten rows.
    if let Some(k) = (1..table.len()).find(|&k| table[k].last() < table[k - 1].last()) {
        return Err(format!(
            "rival {k}'s finish ({}) is before rival {}'s ({}): the rivals' finishes rise from the fastest rival to the slowest, so move or change the rows set by hand",
            table[k].last().copied().unwrap_or(0),
            k - 1,
            table[k - 1].last().copied().unwrap_or(0)
        ));
    }
    Ok(Some(table))
}

/// The car class (0: the fastest, A8, .. 3: A5) of each of a stage's ten made-up best drives when
/// the stage sets its rivals' times: every class has some, so that a time trial, which compares a
/// car with the drives of its own class, has made-up rivals in each.
pub const MADE_UP_CLASSES: [usize; 10] = [0, 1, 2, 3, 0, 1, 2, 3, 0, 1];

/// One of a stage's made-up best drives paced for its class.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PacedDrive {
    /// The drive's car class (0 .. 3).
    pub class: usize,
    /// Its rank among the made-up drives of its class (0: the fastest).
    pub rank: usize,
    /// Its time at each timed place, the finish last.
    pub at: Vec<u32>,
}

/// The ten made-up best drives of a stage whose rivals' table is `rows` (the fastest first, at the
/// first class's pace) and whose class times are `class`: drive n is of class `MADE_UP_CLASSES[n]`
/// and drives as that class's rival of its rank does, the row of its rank scaled by its class's time
/// over the first's (each time rounded, kept to `TIME` and after the one before); then the drives are
/// put in the order of their finishes (a tie keeps the order of the classes).
pub fn class_paced_drives(rows: &[Vec<u32>], class: [u32; 4]) -> Vec<PacedDrive> {
    let mut ranks = [0usize; 4];
    let first = u64::from(class[0].max(1));
    let mut drives: Vec<PacedDrive> = MADE_UP_CLASSES
        .iter()
        .filter_map(|&c| {
            let rank = ranks[c];
            let row = rows.get(rank)?;
            ranks[c] += 1;
            let mut before = 0u32;
            let at = row
                .iter()
                .map(|&t| {
                    let scaled = (u64::from(t) * u64::from(class[c]) + first / 2) / first;
                    let kept =
                        scaled.clamp(u64::from(*TIME.start()), u64::from(*TIME.end())) as u32;
                    before = kept.max(before.saturating_add(1));
                    before
                })
                .collect();
            Some(PacedDrive { class: c, rank, at })
        })
        .collect();
    drives.sort_by_key(|d| d.at.last().copied().unwrap_or(0));
    drives
}

/// The driver (by number among the game's drivers) of a made-up drive of class `class` and rank
/// `rank` in the list of stage slot `slot`: one of the class's own drivers, the same every time
/// the list is made (no random number is drawn), and another for each rank and stage.
pub fn made_up_driver(class: usize, rank: usize, slot: usize) -> u32 {
    use crate::saves::defaults::{CLASS_DRIVER_COUNTS, CLASS_FIRST_DRIVERS};
    let count = CLASS_DRIVER_COUNTS[class] as usize;
    CLASS_FIRST_DRIVERS[class] + ((slot * 7 + rank * 3) % count) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_made_up_drive_has_a_driver_of_its_class() {
        use crate::saves::defaults::{CLASS_DRIVER_COUNTS, CLASS_FIRST_DRIVERS};
        for class in 0..4 {
            let first = CLASS_FIRST_DRIVERS[class];
            let range = first..first + CLASS_DRIVER_COUNTS[class];
            for slot in 0..40 {
                assert!(range.contains(&made_up_driver(class, 0, slot)));
                assert!(range.contains(&made_up_driver(class, 2, slot)));
            }
            assert_ne!(made_up_driver(class, 0, 5), made_up_driver(class, 1, 5));
        }
    }

    #[test]
    fn the_made_up_drives_are_paced_for_their_own_class() {
        let rows: Vec<Vec<u32>> = (0..10)
            .map(|r| vec![1000 + r * 10, 2000 + r * 20])
            .collect();
        let class = [2000, 2200, 2400, 3000];
        let drives = class_paced_drives(&rows, class);
        assert_eq!(drives.len(), 10);
        // Each class has drives, ranked from its own fastest.
        for c in 0..4 {
            let of: Vec<_> = drives.iter().filter(|d| d.class == c).collect();
            assert!(!of.is_empty(), "class {c}");
            assert_eq!(of[0].rank, 0);
        }
        // The fastest drive of the first class is the first row; of the second, the first row at
        // its pace (2200 / 2000).
        assert_eq!(drives[0].at, vec![1000, 2000]);
        let second = drives.iter().find(|d| d.class == 1).unwrap();
        assert_eq!(second.at, vec![1100, 2200]);
        // In the order of their finishes.
        assert!(drives.windows(2).all(|w| w[0].at[1] <= w[1].at[1]));
        // A table of fewer rows gives fewer drives; none gives none.
        assert_eq!(class_paced_drives(&rows[..1], class).len(), 4);
        assert!(class_paced_drives(&[], class).is_empty());
    }

    #[test]
    fn times_are_read_as_hundredths_or_as_minutes_and_seconds() {
        assert_eq!(parse_time("8345"), Some(8345));
        assert_eq!(parse_time(" 1:23.45 "), Some(8345));
        assert_eq!(parse_time("1:23"), Some(8300));
        assert_eq!(parse_time("83.4"), Some(8340));
        assert_eq!(parse_time("0:05.07"), Some(507));
        assert_eq!(parse_time("1:23.456"), None);
        assert_eq!(parse_time("a"), None);
        assert_eq!(parse_time(""), None);
        assert_eq!(parse_time("1:"), None);
        assert_eq!(parse_time("99999999999"), None);
        assert_eq!(clock(8345), "1:23.45");
        assert_eq!(clock(507), "0:05.07");
        assert_eq!(parse_time(&clock(123_456)), Some(123_456));
    }

    fn parse(text: &str) -> Result<StageTimes, String> {
        let raw: Raw = toml::from_str(text).map_err(|e| e.to_string())?;
        StageTimes::of(raw)
    }

    #[test]
    fn the_made_up_slack_follows_the_stages_length() {
        // A stage of the base's length, or of none, keeps its time; a longer one gets more slack.
        assert_eq!(fit_made_up(5000, 24000, 1000, None), 5000);
        // (Rounded to the nearest hundredth.)
        assert!(fit_made_up(5000, 24000, 1000, Some(16093)).abs_diff(5000) <= 1);
        let longer = fit_made_up(5000, 24000, 1000, Some(32187));
        assert!(longer.abs_diff(5000 + 24000) <= 2, "{longer}");
    }

    #[test]
    fn the_per_place_times_go_only_where_the_stage_is_driven_forward() {
        use super::super::rally::Direction::{Forward, Reverse};
        // A stage listed forward: the first group's tables (0, 2) have it forward, the second's
        // (1, 3: the arcade) reversed; a stage listed reverse is the other way round.
        let forward: Vec<bool> = (0..4).map(|set| per_place_in_set(Forward, set)).collect();
        assert_eq!(forward, [true, false, true, false]);
        let reverse: Vec<bool> = (0..4).map(|set| per_place_in_set(Reverse, set)).collect();
        assert_eq!(reverse, [false, true, false, true]);
    }

    #[test]
    fn a_time_keeps_its_pace_over_another_length() {
        // A stage of 1200 hundredths of a mile is 19312 m: the same stage is the same time.
        assert_eq!(fit(55100, 1200, 19312), 55100);
        // Half the length is half the time.
        assert_eq!(fit(55100, 1200, 9656), 27550);
        // No base length or no length leaves it.
        assert_eq!(fit(55100, 0, 1657), 55100);
        // Never less than the least a time can be, unless it was less already.
        assert_eq!(fit(5000, 1200, 100), 100);
    }

    #[test]
    fn the_class_times_are_set_or_fitted() {
        let base = [55100, 61000, 63800, 66000];
        let none = StageTimes::default();
        assert_eq!(class_times(&none, base, 1200, None, None), base);
        let half = class_times(&none, base, 1200, Some(9656), None);
        assert_eq!(half, [27550, 30500, 31900, 33000]);
        let own = StageTimes {
            class: Some([1, 2, 3, 4]),
            ..none.clone()
        };
        assert_eq!(
            class_times(&own, base, 1200, Some(9656), None),
            [1, 2, 3, 4]
        );
        // A road a tenth slower a metre than its base's.
        let paced = class_times(&none, base, 1200, Some(9656), Some(11_000));
        assert_eq!(paced, [30305, 33550, 35090, 36300]);
        // Set class times are the stage's whatever its road.
        assert_eq!(class_times(&own, base, 1200, None, Some(1)), [1, 2, 3, 4]);
    }

    #[test]
    fn class_times_must_rise() {
        let why = |t: &str| parse(t).unwrap_err();
        assert!(
            why("class = [5000, 4000, 6000, 7000]").contains("class 2 (4000) is not after class 1")
        );
        assert!(why("class = [4000, 5000, 5000, 7000]").contains("class 3"));
        assert!(parse("class = [4000, 5000, 6000, 7000]").is_ok());
    }

    #[test]
    fn times_are_read_and_written_back() {
        let text = "class = [4727, 5100, 5300, 5500]\nfastest = [1500, 3100, 4727]\ngap = 20\n\n[[rival]]\nrival = 12\nat = [1700, 3500, 5200]\n";
        let times = parse(text).unwrap();
        assert_eq!(times.class, Some([4727, 5100, 5300, 5500]));
        assert_eq!(times.fastest, Some(vec![1500, 3100, 4727]));
        assert_eq!(times.gap, Some(20));
        assert_eq!(times.rivals[0].rival, 12);
        assert_eq!(times.places(), Some(3));
        let written = times
            .manifest_text()
            .replace("[times]\n", "")
            .replace("times.rival", "rival");
        assert_eq!(parse(&written).unwrap(), times);
        assert_eq!(StageTimes::default().manifest_text(), "");
    }

    #[test]
    fn times_that_are_not_a_stages_are_refused_with_the_reason() {
        let why = |t: &str| parse(t).unwrap_err();
        assert!(why("class = [1, 2, 3, 4]").contains("100 to"));
        assert!(why("fastest = [500, 400]").contains("rise along the stage"));
        assert!(why("fastest = []").contains("0 times"));
        assert!(why("gap = 5").contains("after `fastest`"));
        assert!(why("fastest = [500]\ngap = 99999").contains("between 0"));
        assert!(why("[[rival]]\nrival = 90\nat = [500]").contains("past the 90"));
        assert!(
            why("[[rival]]\nrival = 1\nat = [500]\n[[rival]]\nrival = 1\nat = [600]")
                .contains("set twice")
        );
        assert!(
            why("fastest = [500, 900]\n[[rival]]\nrival = 1\nat = [500]").contains("every row")
        );
        assert!(why("speed = 3").contains("unknown field"));
    }

    #[test]
    fn the_fastest_times_follow_the_ways_and_end_at_the_finish() {
        let at = default_fastest(4727, &[500.0, 1000.0, 1657.0]);
        assert_eq!(at.len(), 3);
        assert_eq!(*at.last().unwrap(), 4727);
        assert!(at.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(at[0], 1426);
        // Places a hair apart still rise.
        let close = default_fastest(1000, &[0.0, 0.0, 100.0]);
        assert!(close.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn the_table_is_the_quick_mode_with_the_rows_laid_over() {
        let set = parse("fastest = [1500, 3100, 4727]\ngap = 20\n[[rival]]\nrival = 2\nat = [1600, 3300, 4770]\n")
            .unwrap();
        let table = rival_table(&set, 3).unwrap().unwrap();
        assert_eq!(table.len(), RIVALS);
        assert_eq!(table[0], [1500, 3100, 4727]);
        assert_eq!(table[1], [1520, 3120, 4747]);
        assert_eq!(table[2], [1600, 3300, 4770]);
        assert_eq!(table[89][2], 4727 + 89 * 20);
        // The stage's own count of places must be the file's.
        let why = rival_table(&set, 4).unwrap_err();
        assert!(why.contains("3 times and the stage has 4"));
        // The default gap keeps the game's proportion: 1000 to 12000.
        let set = parse("fastest = [12000]").unwrap();
        assert_eq!(rival_table(&set, 1).unwrap().unwrap()[1], [13000]);
        assert_eq!(rival_table(&StageTimes::default(), 3).unwrap(), None);
        // A row set by hand whose finish passes the next rival's is refused.
        let set = parse("fastest = [1500, 3100, 4727]\ngap = 20\n[[rival]]\nrival = 2\nat = [1600, 3300, 6000]\n")
            .unwrap();
        let why = rival_table(&set, 3).unwrap_err();
        assert!(
            why.contains("rival 3's finish (4787) is before rival 2's (6000)"),
            "{why}"
        );
        // The same finish as the next is allowed (a gap of 0 gives that too).
        let set = parse("fastest = [1500, 3100, 4727]\ngap = 0").unwrap();
        assert!(rival_table(&set, 3).is_ok());
    }
}
