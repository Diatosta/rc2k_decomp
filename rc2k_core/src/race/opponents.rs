//! The computer-driven cars of the arcade and of a network race: how many different cars they
//! drive and which cars those may be. The player sets both on the advanced page; a network race
//! takes the host's, which travel in a byte of its record; a replay keeps what its race had.
//!
//! With the settings as they start (`Rules::default`: three cars, chosen as the original game
//! chooses them) a race draws exactly what the original draws.

use super::car_class::Group;
use super::car_index::MISJUDGED_CARS;

/// The fewest different cars the opponents drive: the original's three.
pub const LEAST_KINDS: u32 = 3;
/// The most different cars the opponents drive.
pub const MOST_KINDS: u32 = 5;

/// Which cars the opponents may drive.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Which {
    /// As the original game: the game's own cars near the first car's in the order of the kinds.
    #[default]
    Original,
    /// The cars of the first car's class or category, and the nearest by pace where they are
    /// too few.
    Category,
    /// The cars nearest to the first car by pace.
    Pace,
    /// Any car the race's machines have: the game's and the mods'.
    Any,
}

impl Which {
    /// The choices in the order the menu steps through them.
    pub const ALL: [Which; 4] = [Which::Original, Which::Category, Which::Pace, Which::Any];

    /// The number the choice is kept as (in the options file, a record's byte and a replay).
    pub fn word(self) -> u32 {
        match self {
            Which::Original => 0,
            Which::Category => 1,
            Which::Pace => 2,
            Which::Any => 3,
        }
    }

    /// The choice a kept number names; none for a number that names no choice.
    pub fn from_word(word: u32) -> Option<Which> {
        Which::ALL.into_iter().find(|w| w.word() == word)
    }

    /// The choice after this one in the menu (`up`) or before it, round again at the ends.
    pub fn stepped(self, up: bool) -> Which {
        let all = Which::ALL;
        let at = all.iter().position(|w| *w == self).unwrap_or(0);
        let step = if up { 1 } else { all.len() - 1 };
        all[(at + step) % all.len()]
    }
}

/// The opponents' settings of a race.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    /// How many different cars the opponents drive, `LEAST_KINDS ..= MOST_KINDS`.
    pub kinds: u32,
    pub which: Which,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            kinds: LEAST_KINDS,
            which: Which::Original,
        }
    }
}

/// The bits of a record's byte that hold the count (less `LEAST_KINDS`) and the choice.
const KINDS_MASK: u8 = 0b0011;
const WHICH_SHIFT: u32 = 2;
const WHICH_MASK: u8 = 0b1100;

impl Rules {
    /// The settings with the count held to what a race can have.
    pub fn held(kinds: u32, which: Which) -> Rules {
        Rules {
            kinds: kinds.clamp(LEAST_KINDS, MOST_KINDS),
            which,
        }
    }

    /// Whether the race draws its opponents exactly as the original game does.
    pub fn is_original(self) -> bool {
        self == Rules::default()
    }

    /// The count one step up or down, held to its ends.
    pub fn kinds_stepped(self, up: bool) -> u32 {
        if up {
            (self.kinds + 1).min(MOST_KINDS)
        } else {
            self.kinds.saturating_sub(1).max(LEAST_KINDS)
        }
    }

    /// The byte the settings travel in with the host's record: 0 for the original's.
    pub fn byte(self) -> u8 {
        let kinds = (self.kinds.clamp(LEAST_KINDS, MOST_KINDS) - LEAST_KINDS) as u8;
        kinds | ((self.which.word() as u8) << WHICH_SHIFT)
    }

    /// The settings a record's byte names; none for a byte no honest machine sends (a count
    /// past the most, a choice not known, bits beside the two fields).
    pub fn from_byte(byte: u8) -> Option<Rules> {
        if byte & !(KINDS_MASK | WHICH_MASK) != 0 {
            return None;
        }
        let kinds = u32::from(byte & KINDS_MASK) + LEAST_KINDS;
        let which = Which::from_word(u32::from((byte & WHICH_MASK) >> WHICH_SHIFT))?;
        (kinds <= MOST_KINDS).then_some(Rules { kinds, which })
    }

    /// The two dwords a replay keeps the settings as.
    pub fn words(self) -> [u32; 2] {
        [self.kinds, self.which.word()]
    }

    /// The settings two kept dwords name; none when they name no settings.
    pub fn from_words(words: [u32; 2]) -> Option<Rules> {
        let which = Which::from_word(words[1])?;
        (LEAST_KINDS..=MOST_KINDS)
            .contains(&words[0])
            .then_some(Rules {
                kinds: words[0],
                which,
            })
    }
}

/// How many different cars a race's opponents drive when `wanted` are asked for and `candidates`
/// cars can be drawn: as many as asked while there are that many, never fewer than the
/// original's three (none: the race cannot be set up).
pub fn kinds_drawn(wanted: u32, candidates: usize) -> Option<u32> {
    let most = u32::try_from(candidates).unwrap_or(u32::MAX);
    let drawn = wanted.clamp(LEAST_KINDS, MOST_KINDS).min(most);
    (drawn >= LEAST_KINDS).then_some(drawn)
}

/// The cars "any" may draw, from the cars `listed` (a list the player chooses a car from, in any
/// order, a car perhaps twice): each once, in the order of their numbers, without the first
/// car's own. The order is the same on every machine that holds the same cars.
pub fn any_candidates(listed: impl IntoIterator<Item = u32>, first: u32) -> Vec<u32> {
    let mut cars: Vec<u32> = listed.into_iter().filter(|&car| car != first).collect();
    cars.sort_unstable();
    cars.dedup();
    cars
}

/// One step of the generator `any_kinds` draws with (a 32-bit xorshift): never 0 from a state
/// that is not 0.
fn next_draw(state: u32) -> u32 {
    let mut x = state;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    x
}

/// The state the generator starts from for a seed of 0, which it could not leave.
const SEED_FOR_ZERO: u32 = 0x9E37_79B9;
/// The odd number a seed is multiplied by first, so that seeds a few bits apart draw apart.
const SEED_SPREAD: u32 = 0x9E37_79B1;

/// `count` different cars of `candidates` (at most all of them), drawn from `seed` alone: the
/// same seed and candidates give the same cars on every machine and at every stage of a level.
pub fn any_kinds(seed: u32, candidates: &[u32], count: u32) -> Vec<u32> {
    let mut left = candidates.to_vec();
    let mut state = match seed.wrapping_mul(SEED_SPREAD) {
        0 => SEED_FOR_ZERO,
        spread => spread,
    };
    let mut drawn = Vec::new();
    while (drawn.len() as u32) < count && !left.is_empty() {
        state = next_draw(state);
        let at = ((u64::from(state) * left.len() as u64) >> 32) as usize;
        drawn.push(left.remove(at));
    }
    drawn
}

/// A car the opponents may drive, and what the choice among them looks at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub car: u32,
    /// The class or category it races in.
    pub group: Group,
    /// How fast it is (`race::car_index`).
    pub index: u32,
}

/// "Similar pace" draws from this many times the cars wanted, so that a race's opponents are not
/// always the same.
const PACE_REACH: usize = 2;

/// The cars of `candidates` by how near their pace is to `index`, the nearest first, equally near
/// ones by number. A car whose index misjudges it is left out.
fn by_pace<'a>(candidates: impl Iterator<Item = &'a Candidate>, index: u32) -> Vec<u32> {
    let mut cars: Vec<(u32, u32)> = candidates
        .filter(|c| !MISJUDGED_CARS.contains(&c.car))
        .map(|c| (c.index.abs_diff(index), c.car))
        .collect();
    cars.sort_unstable();
    cars.into_iter().map(|(_, car)| car).collect()
}

/// The `count` different cars (fewer when there are not that many) the opponents of `first` drive
/// by the choice `which`, of `candidates` (`any_candidates`' cars, in that order), drawn from
/// `seed` as `any_kinds` draws: the same on every machine. None for the original's choice,
/// which has a draw of its own.
pub fn kinds(
    which: Which,
    seed: u32,
    first: &Candidate,
    candidates: &[Candidate],
    count: u32,
) -> Option<Vec<u32>> {
    let numbers = |of: &mut dyn Iterator<Item = &Candidate>| of.map(|c| c.car).collect::<Vec<_>>();
    Some(match which {
        Which::Original => return None,
        Which::Any => any_kinds(seed, &numbers(&mut candidates.iter()), count),
        Which::Pace => {
            let mut near = by_pace(candidates.iter(), first.index);
            near.truncate(count as usize * PACE_REACH);
            any_kinds(seed, &near, count)
        }
        Which::Category => {
            let same = |c: &&Candidate| c.group == first.group;
            let own = numbers(&mut candidates.iter().filter(same));
            let mut drawn = any_kinds(seed, &own, count);
            let missing = count as usize - drawn.len();
            let others = candidates.iter().filter(|c| !same(c));
            drawn.extend(by_pace(others, first.index).into_iter().take(missing));
            drawn
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_start_as_the_original() {
        let rules = Rules::default();
        assert_eq!((rules.kinds, rules.which), (3, Which::Original));
        assert!(rules.is_original());
        assert!(!Rules::held(4, Which::Original).is_original());
        assert!(!Rules::held(3, Which::Any).is_original());
        assert_eq!(Rules::held(9, Which::Any).kinds, 5);
        assert_eq!(Rules::held(0, Which::Any).kinds, 3);
    }

    #[test]
    fn the_menu_steps_within_the_ends() {
        let mut rules = Rules::default();
        let mut seen = Vec::new();
        for _ in 0..4 {
            rules.kinds = rules.kinds_stepped(true);
            seen.push(rules.kinds);
        }
        assert_eq!(seen, [4, 5, 5, 5]);
        rules.kinds = 3;
        assert_eq!(rules.kinds_stepped(false), 3);
        assert_eq!(Which::Original.stepped(true), Which::Category);
        assert_eq!(Which::Category.stepped(true), Which::Pace);
        assert_eq!(Which::Any.stepped(true), Which::Original);
        assert_eq!(Which::Original.stepped(false), Which::Any);
    }

    #[test]
    fn the_settings_travel_in_a_byte() {
        assert_eq!(Rules::default().byte(), 0);
        for kinds in LEAST_KINDS..=MOST_KINDS {
            for which in Which::ALL {
                let rules = Rules { kinds, which };
                assert_eq!(Rules::from_byte(rules.byte()), Some(rules));
                assert_eq!(Rules::from_words(rules.words()), Some(rules));
            }
        }
        // A count past the most, a bit beside the fields, a choice not known.
        assert_eq!(Rules::from_byte(0b0011), None);
        assert_eq!(Rules::from_byte(0b1_0000), None);
        assert_eq!(Rules::from_words([2, 0]), None);
        assert_eq!(Rules::from_words([6, 0]), None);
        assert_eq!(Rules::from_words([3, 4]), None);
        assert_eq!(Which::from_word(3), Some(Which::Any));
    }

    #[test]
    fn a_race_has_as_many_kinds_as_there_are_cars_for() {
        assert_eq!(kinds_drawn(3, 10), Some(3));
        assert_eq!(kinds_drawn(5, 10), Some(5));
        assert_eq!(kinds_drawn(5, 4), Some(4));
        assert_eq!(kinds_drawn(5, 3), Some(3));
        assert_eq!(kinds_drawn(5, 2), None);
        assert_eq!(kinds_drawn(3, 0), None);
        assert_eq!(kinds_drawn(9, 10), Some(5));
    }

    #[test]
    fn any_car_but_the_first_is_a_candidate_once() {
        assert_eq!(any_candidates([9, 2, 40, 2, 7, 34], 7), vec![2, 9, 34, 40]);
        assert!(any_candidates([4], 4).is_empty());
    }

    #[test]
    fn any_draws_different_cars_from_the_seed_alone() {
        let candidates: Vec<u32> = (0..30).collect();
        let drawn = any_kinds(0x1234_5678, &candidates, 5);
        assert_eq!(drawn.len(), 5);
        let mut once = drawn.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!(once.len(), 5);
        assert_eq!(any_kinds(0x1234_5678, &candidates, 5), drawn);
        assert_ne!(any_kinds(0x1234_5679, &candidates, 5), drawn);
        // Seeds one apart do not all draw the same first car.
        let firsts: std::collections::BTreeSet<u32> = (1..=16)
            .map(|seed| any_kinds(seed, &candidates, 1)[0])
            .collect();
        assert!(firsts.len() >= 8, "{firsts:?}");
        // The first three of five are the three of three: a level's cars do not change when
        // more are asked for.
        assert_eq!(any_kinds(0x1234_5678, &candidates, 3), drawn[..3]);
        // A seed of 0 draws too; fewer candidates than asked gives them all.
        assert_eq!(any_kinds(0, &candidates, 4).len(), 4);
        let mut all = any_kinds(7, &[5, 6], 5);
        all.sort_unstable();
        assert_eq!(all, [5, 6]);
        assert!(any_kinds(7, &[], 3).is_empty());
    }

    fn candidate(car: u32, group: &str, index: u32) -> Candidate {
        let group = Group::parse(group).unwrap();
        Candidate { car, group, index }
    }

    #[test]
    fn similar_pace_draws_among_the_nearest() {
        let first = candidate(0, "A7", 1000);
        let cars: Vec<Candidate> = (1..=40)
            .map(|n| candidate(n, "A5", 1000 + 10 * n))
            .collect();
        let drawn = kinds(Which::Pace, 7, &first, &cars, 3).unwrap();
        assert_eq!(drawn.len(), 3);
        assert!(drawn.iter().all(|&car| (1..=6).contains(&car)), "{drawn:?}");
        let seen: std::collections::BTreeSet<u32> = (0..50)
            .flat_map(|seed| kinds(Which::Pace, seed, &first, &cars, 3).unwrap())
            .collect();
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6]);
        // The cars their index misjudges are not near anything.
        let near_skip = candidate(0, "A7", 1000 + 260);
        for seed in 0..50 {
            let drawn = kinds(Which::Pace, seed, &near_skip, &cars, 5).unwrap();
            assert!(drawn.iter().all(|car| !MISJUDGED_CARS.contains(car)));
        }
    }

    #[test]
    fn the_same_category_is_filled_up_with_the_nearest() {
        let first = candidate(0, "N2000", 1000);
        let mut cars = vec![
            candidate(1, "A7", 1010),
            candidate(2, "n2000", 5000),
            candidate(3, "A7", 990),
            candidate(4, "A7", 2000),
        ];
        // The one of the category first, then by pace (the lower number of two as near).
        let drawn = |cars: &[Candidate]| kinds(Which::Category, 3, &first, cars, 3).unwrap();
        assert_eq!(drawn(&cars), [2, 1, 3]);
        cars.extend((5..9).map(|n| candidate(n, "N2000", 9000)));
        assert!(drawn(&cars).iter().all(|car| [2, 5, 6, 7, 8].contains(car)));
        // Fewer cars than wanted are all of them.
        assert_eq!(
            kinds(Which::Category, 3, &first, &cars[..2], 5).unwrap(),
            [2, 1]
        );
        assert_eq!(kinds(Which::Original, 3, &first, &cars, 3), None);
        assert_eq!(
            kinds(Which::Any, 3, &first, &cars, 3),
            Some(any_kinds(3, &[1, 2, 3, 4, 5, 6, 7, 8], 3))
        );
    }
}
