//! The plan of a road's texture fade: which textures of the two stages fade into which (`blend`
//! makes their pictures), the entries of both banks the steps' textures are, and so the textures
//! every step of the road's faces has (`road::Fade`).

use super::BuildError;
use super::blend::{self, NO_TURN, Pair, RoadBlend, SHEET_FIRST, SHEETS_END};
use super::course::dword;
use super::entries::Planner;
use super::prefs::{TINTS_AT, Table};
use super::profile::{Profile, Style, pattern_place};
use super::road::{BANDS, Fade};
use crate::game::CORNER_UV_OFFSETS;
use std::collections::HashSet;

/// The picture numbers the sheets take: those of `SHEET_FIRST ..` no picture of the race has.
#[derive(Clone)]
pub struct SheetNumbers {
    free: std::vec::IntoIter<u32>,
}

impl SheetNumbers {
    /// The free numbers, given the pictures the race loads.
    pub fn new(pictures: &HashSet<u32>) -> Self {
        let free: Vec<u32> = (SHEET_FIRST..SHEETS_END)
            .filter(|n| !pictures.contains(n))
            .collect();
        Self {
            free: free.into_iter(),
        }
    }

    /// How many numbers are left.
    pub fn left(&self) -> usize {
        self.free.len()
    }

    /// The next number. Refused: no more room.
    pub fn number(&mut self) -> Result<u32, BuildError> {
        self.free.next().ok_or_else(|| {
            BuildError::new(format!(
                "no more picture numbers for the roads' texture fades ({} are free)",
                SHEETS_END - SHEET_FIRST
            ))
        })
    }
}

/// A road's fades, planned: the fade over its middle, and those at its ends where there are any.
pub struct Planned {
    pub fade: Fade,
    /// The ground's fades at the road's start and finish (`plan`'s `ends`).
    pub ends: [Option<EndPlanned>; 2],
    /// The sheets and records of the pairs that fade, a set for each number of steps the road's
    /// fades have (none when no texture of the fades' ends differs); the fades that have as many
    /// steps share them.
    pub blends: Vec<RoadBlend>,
    /// How many pairs of textures fade in all, and how many entries the steps took in the banks.
    pub pairs: usize,
    pub entries: usize,
}

/// A fade at one end of a road, planned.
pub struct EndPlanned {
    pub fade: Fade,
    /// How many pairs of textures fade in it (some may be the middle's or the other end's too).
    pub pairs: usize,
}

/// What a fade at a road's end is between: the one stage `stage`'s (the road's first or second)
/// ground at the join, and its look further in, as the bands' styles (the stage's own entries).
#[derive(Clone, Copy)]
pub struct EndLook<'a> {
    /// The steps the fade has.
    pub steps: usize,
    pub stage: usize,
    pub first: [Option<&'a Style>; BANDS],
    pub last: [Option<&'a Style>; BANDS],
}

/// How a face lays a texture: the corner pattern its corners are in (`Style::pattern`, where each
/// corner is on the road) and the order of its picture (`Style::orders`, which record corner each
/// face corner takes its picture position from).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Laying {
    pub pattern: u8,
    pub order: u8,
}

impl Laying {
    /// The record corner (0 .. 3) the picture position of the face's corner `k` is the record's.
    fn record_corner(self, k: usize) -> usize {
        CORNER_UV_OFFSETS[usize::from(self.order & 7) * 4 + k] as usize / 4
    }

    /// The face corner of this laying that is at `place` of the face.
    fn corner_at(self, place: (usize, usize)) -> Option<usize> {
        (0..4).find(|&k| pattern_place(self.pattern, k) == place)
    }

    /// The order a face whose corners are in `pattern` gives this laying's picture so that the
    /// picture runs as this laying runs it: the order whose corner `k` takes the record corner
    /// this laying has at the place of corner `k`. None where no order does.
    pub fn order_on(self, pattern: u8) -> Option<u8> {
        let wanted: Vec<usize> = (0..4)
            .map(|k| {
                self.corner_at(pattern_place(pattern, k))
                    .map(|j| self.record_corner(j))
            })
            .collect::<Option<_>>()?;
        (0..8u8).find(|&order| {
            let own = Self { order, pattern };
            (0..4).all(|k| own.record_corner(k) == wanted[k])
        })
    }
}

/// The turn between two ways of laying a texture: for each record corner `c` of the texture laid
/// as `first`, the record corner of the texture laid as `second` whose picture position is at the
/// same place of the face. A texture laid as `first` shows its record corner `c` at the face's
/// place the corner has; the second texture, to run along the road as it does in its own stage,
/// must show its corner `turn[c]` there.
pub fn turn(first: Laying, second: Laying) -> [u8; 4] {
    let mut out = NO_TURN;
    for k in 0..4 {
        let place = pattern_place(first.pattern, k);
        if let Some(j) = second.corner_at(place) {
            out[first.record_corner(k)] = second.record_corner(j) as u8;
        }
    }
    out
}

/// One end of a fade: the bands' styles there, the table of the stage whose textures they name, and
/// the stage whose bank the road holds their copies in.
#[derive(Clone, Copy)]
struct Side<'a> {
    styles: [Option<&'a Style>; BANDS],
    table: Table<'a>,
    stage: usize,
}

/// The two ends of one fade, and what it needs of the pairs of textures.
struct Wanted<'a> {
    sides: [Side<'a>; 2],
    /// The pairs that fade (entry at the first end, at the second, the turn): textures that differ,
    /// or lie turned. A band with a pair fades whole.
    keys: Vec<(u8, u8, [u8; 4])>,
    fades: [bool; BANDS],
}

impl<'a> Wanted<'a> {
    fn new(sides: [Side<'a>; 2]) -> Self {
        let mut wanted = Self {
            sides,
            keys: Vec::new(),
            fades: [false; BANDS],
        };
        for band in 0..BANDS {
            let (a, b) = (wanted.entries(0, band), wanted.entries(1, band));
            for slot in 0..2 {
                let key = (a[slot], b[slot], wanted.turn(band, slot));
                if key.0 != 0
                    && key.1 != 0
                    && (sides[0].table.number(usize::from(key.0))
                        != sides[1].table.number(usize::from(key.1))
                        || key.2 != NO_TURN)
                {
                    wanted.fades[band] = true;
                    if !wanted.keys.contains(&key) {
                        wanted.keys.push(key);
                    }
                }
            }
        }
        // A texture only the second end has, in a band that fades, is laid in the first's corner
        // order for the second half: a pair of itself, turned.
        for band in 0..BANDS {
            let (a, b) = (wanted.entries(0, band), wanted.entries(1, band));
            for slot in 0..2 {
                let key = (0, b[slot], wanted.turn(band, slot));
                if wanted.fades[band] && a[slot] == 0 && b[slot] != 0 && !wanted.keys.contains(&key)
                {
                    wanted.keys.push(key);
                }
            }
        }
        wanted
    }

    /// The two entries of a band at an end (0 and 1), 0 where the end has none.
    fn entries(&self, end: usize, band: usize) -> [u8; 2] {
        self.sides[end].styles[band].map_or([0, 0], Style::entries)
    }

    /// How each end lays the band's picture of a texture (slot), and so how the second's turns to the
    /// first's.
    fn turn(&self, band: usize, slot: usize) -> [u8; 4] {
        let laying = |side: &Side| {
            side.styles[band].map(|s| Laying {
                pattern: s.pattern,
                order: s.orders()[slot],
            })
        };
        match (laying(&self.sides[0]), laying(&self.sides[1])) {
            (Some(a), Some(b)) => turn(a, b),
            _ => NO_TURN,
        }
    }

    /// A pair of textures (numbers) of a key.
    fn pair(&self, key: (u8, u8, [u8; 4])) -> Pair {
        let (a, b, turn) = key;
        let second = self.sides[1].table.number(usize::from(b));
        Pair {
            first: if a == 0 {
                second
            } else {
                self.sides[0].table.number(usize::from(a))
            },
            second,
            turn,
        }
    }

    /// The tints of a key's textures (a texture only the second end has is faded from itself).
    fn tints(&self, key: (u8, u8, [u8; 4])) -> (u32, u32) {
        let (a, b, _) = key;
        let second = dword(self.sides[1].table.bytes, TINTS_AT + 4 * usize::from(b));
        let first = if a == 0 {
            second
        } else {
            dword(self.sides[0].table.bytes, TINTS_AT + 4 * usize::from(a))
        };
        (first, second)
    }

    /// The fade's entries and corner orders at each of `steps` steps, `entry_of(key, step)` being
    /// the entry of a pair of `self.keys` at a step.
    fn fade(
        &self,
        planner: &mut Planner,
        road: usize,
        steps: usize,
        entry_of: &dyn Fn(usize, usize) -> u8,
    ) -> Result<Fade, BuildError> {
        let mut fade = Fade {
            fades: self.fades,
            ..Fade::default()
        };
        for step in 0..steps {
            let mut bands = [[0u8; 2]; BANDS];
            let mut patterns = [0u8; BANDS];
            for (band, out) in bands.iter_mut().enumerate() {
                let (a, b) = (self.entries(0, band), self.entries(1, band));
                let before = step < steps / 2;
                let (pa, pb) = (
                    self.sides[0].styles[band].map(|s| s.pattern),
                    self.sides[1].styles[band].map(|s| s.pattern),
                );
                patterns[band] = if self.fades[band] || before {
                    pa.or(pb)
                } else {
                    pb.or(pa)
                }
                .unwrap_or(0);
                for slot in 0..2 {
                    let key = (a[slot], b[slot], self.turn(band, slot));
                    out[slot] = if let Some(k) = self.keys.iter().position(|&p| p == key) {
                        entry_of(k, step)
                    } else if a[slot] != 0 && b[slot] != 0 {
                        // The same texture, as laid, at both ends.
                        planner.entry(road, self.sides[0].stage, a[slot])?
                    } else if a[slot] == 0 && b[slot] != 0 && self.fades[band] {
                        // Only the second end's: none before the middle, turned after it.
                        match self
                            .keys
                            .iter()
                            .position(|&p| p == (0, b[slot], self.turn(band, slot)))
                        {
                            Some(k) if !before => entry_of(k, step),
                            _ => 0,
                        }
                    } else if before {
                        // A texture only one end has changes at the middle, as the road's kind does.
                        planner.entry(road, self.sides[0].stage, a[slot])?
                    } else {
                        planner.entry(road, self.sides[1].stage, b[slot])?
                    };
                }
            }
            fade.steps.push(bands);
            fade.patterns.push(patterns);
        }
        Ok(fade)
    }
}

/// Plans the fades of the road `road` (between stages `road` and `road + 1`, whose preferences are
/// `prefs[road]` and `prefs[road + 1]`) from the ends' profiles as measured (their textures are
/// entries of the stages' own tables), in the course info `info`. Entries are taken from `planner`.
///
/// The fade over the middle is from `from` to `to`. A band that fades is laid over the fade in the
/// first stage's corner order, the second stage's textures turned to run along the road as in their
/// own stage (`blend::Pair::turn`); a band that does not fade is laid in the first's order before
/// the middle and the second's after it. `ends` are the fades of the ground at the road's start and
/// finish, from the stage's own pictures at the join (`EndLook`); a pair of textures any of the fades
/// share (the same pictures, laid the same) is one pair, its sheets and entries the road's once.
/// The middle's fade has `steps` steps and each end's the steps of its look. Refused: what `blend::plan_road` and the planner refuse.
pub fn plan(
    planner: &mut Planner,
    road: usize,
    (from, to): (&Profile, &Profile),
    ends: [Option<&EndLook>; 2],
    (prefs, info): (&[Vec<u8>], &[u8]),
    steps: usize,
    numbers: &mut SheetNumbers,
) -> Result<Planned, BuildError> {
    let side = |styles, stage: usize| Side {
        styles,
        table: Table {
            bytes: &prefs[stage],
        },
        stage,
    };
    let middle = Wanted::new([side(from.styles(), road), side(to.styles(), road + 1)]);
    let end_wanted: Vec<Option<Wanted>> = ends
        .iter()
        .map(|end| {
            end.map(|look| Wanted::new([side(look.first, look.stage), side(look.last, look.stage)]))
        })
        .collect();
    // The distinct pairs of all the fades (by the pictures, their tints and the steps), and each
    // fade's keys' places among them.
    let mut unique: Vec<(Pair, (u32, u32), usize)> = Vec::new();
    let mut index = |wanted: &Wanted, steps: usize| -> Vec<usize> {
        wanted
            .keys
            .iter()
            .map(|&key| {
                let entry = (wanted.pair(key), wanted.tints(key), steps);
                unique.iter().position(|u| *u == entry).unwrap_or_else(|| {
                    unique.push(entry);
                    unique.len() - 1
                })
            })
            .collect()
    };
    let middle_index = index(&middle, steps);
    let end_index: Vec<Option<Vec<usize>>> = end_wanted
        .iter()
        .zip(&ends)
        .map(|(w, look)| Some(index(w.as_ref()?, look.as_ref()?.steps)))
        .collect();
    // The sheets: the pairs of each number of steps together.
    let mut blends: Vec<RoadBlend> = Vec::new();
    // For each pair: its blend and its place in it.
    let mut places: Vec<(usize, usize)> = vec![(0, 0); unique.len()];
    let mut counts: Vec<usize> = unique.iter().map(|u| u.2).collect();
    counts.sort_unstable();
    counts.dedup();
    for &count in counts.iter().rev() {
        let members: Vec<usize> = (0..unique.len())
            .filter(|&u| unique[u].2 == count)
            .collect();
        let pairs: Vec<Pair> = members.iter().map(|&u| unique[u].0).collect();
        blends.push(blend::plan_road(info, &pairs, count, &mut || {
            numbers.number()
        })?);
        for (k, &u) in members.iter().enumerate() {
            places[u] = (blends.len() - 1, k);
        }
    }
    // The step's entry of each pair: a texture of its own in both banks, its tint mixed.
    let mut taken = 0;
    let mut pair_entries: Vec<Vec<u8>> = Vec::with_capacity(unique.len());
    for (u, &(_, tints, count)) in unique.iter().enumerate() {
        let (b, k) = places[u];
        let mut row = vec![0u8; count];
        for (step, entry) in row.iter_mut().enumerate() {
            let tint = blend::lerp_dword(tints.0, tints.1, blend::weight(step, count));
            *entry = planner.own_entry(road, blends[b].numbers[k][step], tint)?;
            taken += 1;
        }
        pair_entries.push(row);
    }
    let fade_of = |planner: &mut Planner, wanted: &Wanted, steps: usize, index: &[usize]| {
        wanted.fade(planner, road, steps, &|k, step| {
            pair_entries[index[k]][step]
        })
    };
    let fade = fade_of(planner, &middle, steps, &middle_index)?;
    let mut planned_ends = [None, None];
    for (k, planned) in planned_ends.iter_mut().enumerate() {
        if let (Some(wanted), Some(index), Some(look)) = (&end_wanted[k], &end_index[k], ends[k]) {
            *planned = Some(EndPlanned {
                fade: fade_of(planner, wanted, look.steps, index)?,
                pairs: wanted.keys.len(),
            });
        }
    }
    Ok(Planned {
        fade,
        ends: planned_ends,
        blends,
        pairs: unique.len(),
        entries: taken,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blend::STEPS;
    use crate::blend::tests::{info, rect};
    use crate::course::set_dword;
    use crate::game::PREFS_SIZE;
    use crate::prefs::TEXTURES_AT;

    fn prefs(entries: &[(usize, u32)]) -> Vec<u8> {
        let mut p = vec![0u8; PREFS_SIZE];
        for &(t, number) in entries {
            set_dword(&mut p, TEXTURES_AT + 4 * t, number);
        }
        p
    }

    #[test]
    fn a_laying_carries_over_to_another_corner_pattern() {
        // The patterns that put the four corners at the four places.
        let patterns: Vec<u8> = (0..=255u8)
            .filter(|p| (0..4).fold(0u8, |seen, k| seen | 1 << ((p >> (2 * k)) & 3)) == 0b1111)
            .collect();
        assert_eq!(patterns.len(), 24);
        let mut carried = 0;
        for &pattern in &patterns {
            for order in 0..8u8 {
                let laying = Laying { pattern, order };
                // On its own pattern a laying is its own order.
                assert_eq!(laying.order_on(pattern), Some(order));
                for &other in &patterns {
                    let Some(on) = laying.order_on(other) else {
                        continue;
                    };
                    carried += 1;
                    // The picture's record corner at each place of the face is the same.
                    let moved = Laying {
                        pattern: other,
                        order: on,
                    };
                    for k in 0..4 {
                        let place = pattern_place(other, k);
                        let j = laying.corner_at(place).unwrap();
                        assert_eq!(moved.record_corner(k), laying.record_corner(j));
                    }
                }
            }
        }
        assert!(carried > 0);
    }

    #[test]
    fn the_turn_relates_two_ways_of_laying_a_texture() {
        use crate::profile::ACROSS_FIRST;
        let plain = Laying {
            pattern: ACROSS_FIRST,
            order: 0,
        };
        assert_eq!(turn(plain, plain), NO_TURN);
        // The picture position at each place of the face: the first texture's record corner that
        // is there is turned to the second's that is there, for every pattern and every order
        // (stage 41's road is laid in order 4 and pattern 0b01001110, stage 42's in order 0 and
        // 0b00100111: its picture runs the other way across the face).
        let patterns = [0b01_00_11_10u8, 0b00_10_01_11, 0b10_11_00_01, 0b11_01_10_00];
        for &pa in &patterns {
            for &pb in &patterns {
                for (oa, ob) in [(0u8, 0u8), (4, 0), (0, 4), (1, 6), (7, 3), (5, 5)] {
                    let (a, b) = (
                        Laying {
                            pattern: pa,
                            order: oa,
                        },
                        Laying {
                            pattern: pb,
                            order: ob,
                        },
                    );
                    let t = turn(a, b);
                    for k in 0..4 {
                        let place = pattern_place(pa, k);
                        let j = b.corner_at(place).unwrap();
                        assert_eq!(
                            usize::from(t[a.record_corner(k)]),
                            b.record_corner(j),
                            "{pa:#b}/{oa} to {pb:#b}/{ob} at corner {k}"
                        );
                    }
                    // Turning back is the inverse.
                    let back = turn(b, a);
                    for (c, &d) in t.iter().enumerate() {
                        assert_eq!(usize::from(back[usize::from(d)]), c);
                    }
                }
            }
        }
    }

    #[test]
    fn the_pictures_order_turns_a_texture_even_when_the_corner_patterns_are_the_same() {
        let pattern = 0b11_01_10_00u8;
        let a = Laying { pattern, order: 4 };
        let b = Laying { pattern, order: 0 };
        // Order 4 is the picture turned a quarter against order 0.
        assert_ne!(turn(a, b), NO_TURN);
        assert_eq!(
            turn(Laying { pattern, order: 3 }, Laying { pattern, order: 3 }),
            NO_TURN
        );
    }

    #[test]
    fn a_fading_band_keeps_the_first_corner_order_and_a_plain_one_changes_at_the_middle() {
        let tables = [
            prefs(&[(1, 0x1000), (2, 0x2000)]),
            prefs(&[(1, 0x1100), (2, 0x2000)]),
        ];
        let used = vec![vec![false; 256], vec![false; 256]];
        let mut planner = Planner::new(&tables, used);
        let profile = |pattern: u8| {
            let mut p = Profile::plain(1);
            for style in [&mut p.road, &mut p.verge, &mut p.terrain] {
                style.pattern = pattern;
            }
            p.edge = [p.road; 2];
            // The verge and terrain are the same texture at both ends.
            for style in [&mut p.verge, &mut p.terrain] {
                style.texture = 2;
                style.template[1] = 2;
            }
            p
        };
        let (from, to) = (profile(0b01_00_11_10), profile(0b00_10_01_11));
        let info = info(&[
            (0x1000, rect(0, 0, 0x7FFF, 0x7FFF)),
            (0x1100, rect(0x8000, 0, 0x7FFF, 0x7FFF)),
            (0x2000, rect(0, 0x8000, 0x7FFF, 0x7FFF)),
        ]);
        let mut numbers = SheetNumbers::new(&HashSet::new());
        let planned = plan(
            &mut planner,
            0,
            (&from, &to),
            [None, None],
            (&tables, &info),
            STEPS,
            &mut numbers,
        )
        .unwrap();
        for (step, patterns) in planned.fade.patterns.iter().enumerate() {
            // The road fades: the first's order throughout. The verge's texture is the same at
            // both ends but the orders differ, so it fades too (turned).
            assert_eq!(patterns[0], from.road.pattern);
            assert_eq!(patterns[1], from.verge.pattern, "step {step}");
        }
        assert_eq!(planned.pairs, 2);
    }

    #[test]
    fn a_fade_at_a_roads_end_is_between_two_looks_of_one_stage_and_shares_the_roads_sheets() {
        // The stage's own ground at its end has the verge texture of entry 1 (picture 0x100), the
        // rest of it entry 2 (0x110); the road's texture is entry 3 at both ends, and the middle's
        // fade has the verge go from entry 2 of the first stage to entry 1 of the second (the same
        // pictures as the end's, the other way round: another pair).
        let tables = [
            prefs(&[(1, 0x1000), (2, 0x1100), (3, 0x2000)]),
            prefs(&[(1, 0x1000), (3, 0x2000)]),
        ];
        let used = vec![vec![false; 256], vec![false; 256]];
        let mut planner = Planner::new(&tables, used);
        let style = |road: u8, verge: u8| {
            let mut p = Profile::plain(road);
            p.verge.texture = verge;
            p.verge.template[1] = verge;
            p.edge = [p.road; 2];
            p
        };
        let (rim, own) = (style(3, 1), style(3, 2));
        let (from, to) = (style(3, 2), style(3, 1));
        let look = EndLook {
            steps: 4,
            stage: 0,
            first: rim.styles(),
            last: own.styles(),
        };
        let info = info(&[
            (0x1000, rect(0, 0, 0x7FFF, 0x7FFF)),
            (0x1100, rect(0x8000, 0, 0x7FFF, 0x7FFF)),
            (0x2000, rect(0, 0x8000, 0x7FFF, 0x7FFF)),
        ]);
        let mut numbers = SheetNumbers::new(&HashSet::new());
        let planned = plan(
            &mut planner,
            0,
            (&from, &to),
            [Some(&look), None],
            (&tables, &info),
            4,
            &mut numbers,
        )
        .unwrap();
        let end = planned.ends[0].as_ref().unwrap();
        assert!(planned.ends[1].is_none());
        // The road's band is the same texture at both ends of the fade: no fade; the verge's two
        // differ: one pair.
        assert_eq!(end.fade.fades, [false, true, false, false]);
        assert_eq!(end.pairs, 1);
        assert_eq!(end.fade.steps.len(), 4);
        // The middle's pair (0x1100 to 0x1100 of the other stage) is another, the sheets one set.
        assert_eq!(planned.fade.fades, [false, true, false, false]);
        assert_eq!(planned.pairs, 2);
        assert_eq!(
            planned.blends.iter().map(|b| b.sheets.len()).sum::<usize>(),
            4
        );
        // Every step's verge entry is the step's own, the end's not the middle's.
        let verge = |f: &Fade| f.steps.iter().map(|s| s[1][0]).collect::<HashSet<u8>>();
        assert_eq!(verge(&end.fade).len(), 4);
        assert!(verge(&end.fade).is_disjoint(&verge(&planned.fade)));
        // The same end planned twice (as the road's other end, the same look) shares its pair.
        let both = plan(
            &mut Planner::new(&tables, vec![vec![false; 256], vec![false; 256]]),
            0,
            (&from, &to),
            [Some(&look), Some(&look)],
            (&tables, &info),
            4,
            &mut SheetNumbers::new(&HashSet::new()),
        )
        .unwrap();
        assert_eq!(both.pairs, 2);
        assert_eq!(
            both.ends[0].as_ref().unwrap().fade,
            both.ends[1].as_ref().unwrap().fade
        );
        // An end with fewer steps than the middle has sheets of its own.
        let fewer = EndLook { steps: 2, ..look };
        let mixed = plan(
            &mut Planner::new(&tables, vec![vec![false; 256], vec![false; 256]]),
            0,
            (&from, &to),
            [Some(&fewer), None],
            (&tables, &info),
            4,
            &mut SheetNumbers::new(&HashSet::new()),
        )
        .unwrap();
        assert_eq!(mixed.ends[0].as_ref().unwrap().fade.steps.len(), 2);
        assert_eq!(
            mixed.blends.iter().map(|b| b.sheets.len()).sum::<usize>(),
            4 + 2
        );
    }

    #[test]
    fn sheet_numbers_skip_the_pictures_the_race_has() {
        let mut numbers = SheetNumbers::new(&HashSet::from([2000, 2002]));
        assert_eq!(numbers.number().unwrap(), 2001);
        assert_eq!(numbers.number().unwrap(), 2003);
        let all: HashSet<u32> = (SHEET_FIRST..SHEETS_END).collect();
        assert!(SheetNumbers::new(&all).number().is_err());
    }

    #[test]
    fn textures_that_differ_fade_and_the_same_texture_does_not() {
        // Road texture entry 1 is picture 0x100 row 0 in the first stage, picture 0x110 in the
        // second: it fades. The verge's entry 2 is the same texture in both: it stays.
        let tables = [
            prefs(&[(1, 0x1000), (2, 0x2000)]),
            prefs(&[(1, 0x1100), (2, 0x2000)]),
        ];
        let used = vec![vec![false; 256], vec![false; 256]];
        let mut planner = Planner::new(&tables, used);
        let profile = |road: u8, verge: u8| {
            let mut p = Profile::plain(road);
            p.verge.texture = verge;
            p.verge.template[1] = verge;
            p.terrain = p.verge;
            p
        };
        let (from, to) = (profile(1, 2), profile(1, 2));
        let info = info(&[
            (0x1000, rect(0, 0, 0x7FFF, 0x7FFF)),
            (0x1100, rect(0x8000, 0, 0x7FFF, 0x7FFF)),
            (0x2000, rect(0, 0x8000, 0x7FFF, 0x7FFF)),
        ]);
        let mut numbers = SheetNumbers::new(&HashSet::new());
        let planned = plan(
            &mut planner,
            0,
            (&from, &to),
            [None, None],
            (&tables, &info),
            STEPS,
            &mut numbers,
        )
        .unwrap();
        assert_eq!(planned.pairs, 1);
        assert_eq!(planned.entries, STEPS);
        let blend = planned.blends.into_iter().next().unwrap();
        assert_eq!(blend.sheets.len(), STEPS);
        let banks = planner.banks();
        for step in 0..STEPS {
            let [road, verge, ..] = planned.fade.steps[step];
            // The road's entry is the step's sheet texture, the same in both banks; the verge's is
            // the stage's own texture copied.
            for bank in &banks {
                let number = |t: u8| crate::course::dword(bank, TEXTURES_AT + 4 * usize::from(t));
                assert_eq!(number(road[0]), blend.numbers[0][step]);
                assert_eq!(number(verge[0]), 0x2000);
            }
        }
        // The second step's picture is later than the first's.
        assert!(blend.numbers[0][1] > blend.numbers[0][0]);
    }

    #[test]
    fn a_texture_only_one_end_has_changes_at_the_middle() {
        let tables = [prefs(&[(1, 0x1000), (2, 0x2000)]), prefs(&[(1, 0x1100)])];
        let used = vec![vec![false; 256], vec![false; 256]];
        let mut planner = Planner::new(&tables, used);
        let mut from = Profile::plain(1);
        from.verge.texture = 2;
        from.verge.template[1] = 2;
        let mut to = Profile::plain(1);
        to.verge.texture = 0;
        to.verge.template[1] = 0;
        let info = info(&[
            (0x1000, rect(0, 0, 0x7FFF, 0x7FFF)),
            (0x1100, rect(0x8000, 0, 0x7FFF, 0x7FFF)),
        ]);
        let mut numbers = SheetNumbers::new(&HashSet::new());
        let planned = plan(
            &mut planner,
            0,
            (&from, &to),
            [None, None],
            (&tables, &info),
            STEPS,
            &mut numbers,
        )
        .unwrap();
        let verge: Vec<u8> = planned.fade.steps.iter().map(|s| s[1][0]).collect();
        // The first half is the first stage's texture (its own entry in the banks), the second
        // half the second's: none.
        assert!(verge[..STEPS / 2].iter().all(|&e| e != 0 && e == verge[0]));
        assert!(verge[STEPS / 2..].iter().all(|&e| e == 0));
    }
}
