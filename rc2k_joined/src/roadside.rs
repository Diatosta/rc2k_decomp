//! What stands beside a stage's ordinary route, measured, and laid again along a generated road
//! with the same statistics.
//!
//! The objects seen along a stretch of a stage's route are sorted by side and by distance from the
//! ground's edge into bands. Each band of each side keeps its objects in order along the stretch,
//! each with the gap from the one before: a measure of how often and in what rhythm that band has
//! something (a row of posts is a run of equal gaps, a thicket a run of small ones). Laying a road
//! draws (gap, object) pairs from that list again and again with a fixed pseudo-random sequence, so
//! the road's bands have the same kinds, rate and rhythm as the stretch, with the same course on
//! every machine. Objects that only belong at a start or a finish (boards, banners, tape) are
//! found by where a stage has them and left out.

use super::course::FACE;
use std::collections::{HashMap, HashSet};

/// The edges of the bands, in metres beyond the ground's edge. Nearer than the first is the car's
/// way (kept clear); farther than the last is too far to read as roadside.
pub const BAND_EDGES: [f64; 6] = [1.0, 3.0, 8.0, 20.0, 40.0, 80.0];
/// The bands' number.
pub const BANDS: usize = BAND_EDGES.len() - 1;
/// The metres at each end of a stage that its start and finish furniture stands within.
pub const FURNITURE_REACH: f64 = 300.0;
/// A kind is furniture when it stands at least this many times as thick within `FURNITURE_REACH`
/// of an end of the stage as along the rest of it ...
pub const FURNITURE_RATIO: f64 = 10.0;
/// ... and at least this many stand there.
pub const FURNITURE_LEAST: usize = 3;
/// Whether an object kind (the game's object number) is start, finish or building-site furniture,
/// which no roadside has: shipping containers (65, 66), the digger (38), the marquee (135),
/// billboards and banners (90, 98), the runs of flat boards (136 ..= 142, 146 ..= 149) and flags
/// (150, 151) that line a start or a finish.
pub fn is_furniture_kind(kind: u32) -> bool {
    matches!(kind, 38 | 65 | 66 | 90 | 98 | 135 | 136..=142 | 146..=151)
}

/// Whether an object kind is a spectator: the crowds behind their barriers and the people who
/// stand at the roadside (90 ..= 98 and 136 ..= 142 are all drawn from the one picture of the
/// crowd). They stand where a stage has them, not along a generated road, where they would be
/// loose in the road.
pub fn is_spectator_kind(kind: u32) -> bool {
    matches!(kind, 90..=98 | 136..=142)
}

/// Whether an object kind is a building whose model reaches far beyond its place (the stone barn,
/// 50): of the stages' own objects those within `BULKY_CLEAR` metres of a road are taken away, not only those
/// within the usual reach, or the road runs into a wall; no roadside has them either.
pub fn is_bulky_kind(kind: u32) -> bool {
    kind == 50
}

/// The metres from a road within which a bulky kind's objects are taken away.
pub const BULKY_CLEAR: f64 = 45.0;

/// The metres between a road's edge and the nearest part of an object's model, at the least.
pub const ROAD_MARGIN: f64 = 0.5;

/// The metres an object's distance is varied by, at most (each way), when it is laid again.
const JITTER: f64 = 0.4;

/// The band a distance beyond the ground's edge is in; none for what is too near or too far.
pub fn band_of(offset: f64) -> Option<usize> {
    if offset < BAND_EDGES[0] || offset >= BAND_EDGES[BANDS] {
        return None;
    }
    Some(BAND_EDGES.partition_point(|&edge| edge <= offset) - 1)
}

/// The metres an object stands from the ground's edge, at the least, so that its model (`reach`
/// metres from its place at the most) stays off the road by `ROAD_MARGIN`; never nearer than the
/// first band.
pub fn least_offset(reach: f64) -> f64 {
    (reach + ROAD_MARGIN).max(BAND_EDGES[0])
}

/// The first point of an object model file, and the header before it.
const MODEL_POINTS_AT: usize = 0x2C;
/// The model file's number of points (a word).
const MODEL_COUNT_AT: usize = 4;
/// The most points a model file may have.
const MODEL_MOST_POINTS: usize = 0x1000;

/// How far an object's model reaches from its place, in metres: the greatest distance on the
/// ground plane from the middle of its extent to a point. The file is the object's `.ro3`: a
/// header, then the points as three 16.16 numbers each (x, y up, z). Refused: a file without
/// points or with more than it has room for.
pub fn model_reach(file: &[u8]) -> Result<f64, &'static str> {
    let word = |at: usize| {
        file.get(at..at + 4)
            .map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    let count = word(MODEL_COUNT_AT)
        .and_then(|n| usize::try_from(n).ok())
        .ok_or("an object model without a header")?;
    if count == 0 || count > MODEL_MOST_POINTS {
        return Err("an object model with no points or too many");
    }
    let mut points = Vec::with_capacity(count);
    for n in 0..count {
        let at = MODEL_POINTS_AT + 12 * n;
        let (Some(x), Some(z)) = (word(at), word(at + 8)) else {
            return Err("an object model whose points run past its file");
        };
        points.push([f64::from(x), f64::from(z)]);
    }
    let middle = [0, 1].map(|a| {
        let (low, high) = points
            .iter()
            .fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p[a]), h.max(p[a])));
        (low + high) / 2.0
    });
    let units = f64::from(super::course::UNIT);
    Ok(points
        .iter()
        .map(|p| super::maths::hypot(p[0] - middle[0], p[1] - middle[1]))
        .fold(0.0, f64::max)
        / units)
}

/// An object seen beside a stretch of route.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    /// The object's marker, as the stage has it.
    pub marker: [u8; FACE],
    /// Metres along the stretch from its first end.
    pub along: f64,
    /// Metres to the left of the route (negative: to the right).
    pub left: f64,
    /// The object's yaw (a turn is 256) less the route's.
    pub yaw_from_route: u8,
}

/// One object of a band, with the metres along the stretch since the band's object before it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Item {
    pub gap: f64,
    pub marker: [u8; FACE],
    /// Metres beyond the ground's edge.
    pub offset: f64,
    pub yaw_from_route: u8,
    /// Whether the object stood behind the stage's wall (it must again).
    pub behind_wall: bool,
}

/// The objects of one band of one side.
#[derive(Clone, Debug, PartialEq)]
pub struct Cell {
    pub left: bool,
    pub band: usize,
    pub items: Vec<Item>,
}

/// An object laid along a road.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// Metres from the road's start.
    pub along: f64,
    pub left: bool,
    /// Metres beyond the ground's edge.
    pub offset: f64,
    pub marker: [u8; FACE],
    pub yaw_from_route: u8,
    pub behind_wall: bool,
}

/// What stands beside a stretch of a stage's route.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Roadside {
    /// The stretch's length in metres.
    pub length: f64,
    pub cells: Vec<Cell>,
}

impl Roadside {
    /// How many objects the stretch has.
    pub fn count(&self) -> usize {
        self.cells.iter().map(|c| c.items.len()).sum()
    }

    /// Sorts what was `seen` along a stretch of `length` metres into bands. `ground_half` is the
    /// stretch's ground half width and `wall` the metres from the route its wall stands at, if it
    /// has one. Objects nearer the route than the first band (on the road, in the car's way) or
    /// beyond the last are left out, and so are the kinds in `skip`.
    pub fn measure(
        seen: &[Seen],
        length: f64,
        ground_half: f64,
        wall: Option<f64>,
        skip: &HashSet<u8>,
    ) -> Self {
        let mut cells: Vec<Cell> = Vec::new();
        for left in [true, false] {
            for band in 0..BANDS {
                let mut list: Vec<(&Seen, f64)> = seen
                    .iter()
                    .filter(|s| (s.left > 0.0) == left && !skip.contains(&s.marker[1]))
                    .map(|s| (s, s.left.abs() - ground_half))
                    .filter(|&(_, offset)| band_of(offset) == Some(band))
                    .filter(|(s, _)| (0.0..=length).contains(&s.along))
                    .collect();
                if list.is_empty() {
                    continue;
                }
                list.sort_by(|a, b| a.0.along.total_cmp(&b.0.along));
                let mut before = 0.0;
                let items = list
                    .into_iter()
                    .map(|(s, offset)| {
                        let item = Item {
                            gap: s.along - before,
                            marker: s.marker,
                            offset,
                            yaw_from_route: s.yaw_from_route,
                            behind_wall: wall.is_some_and(|w| s.left.abs() > w),
                        };
                        before = s.along;
                        item
                    })
                    .collect();
                cells.push(Cell { left, band, items });
            }
        }
        Self { length, cells }
    }

    /// The objects of a road `total` metres long: each band draws its (gap, object) pairs again
    /// with the sequence `seed` gives, keeping the object at `along` with the chance
    /// `keep(along / total)` (the share of the road this roadside is in force on).
    pub fn scatter(&self, seed: u64, total: f64, keep: &dyn Fn(f64) -> f64) -> Vec<Placed> {
        let mut out = Vec::new();
        for cell in &self.cells {
            let around: f64 = cell.items.iter().map(|i| i.gap).sum();
            if cell.items.is_empty() || around < 1.0 {
                continue;
            }
            let mean = around / cell.items.len() as f64;
            let mut rng = Rng::new(mix(&[seed, u64::from(cell.left), cell.band as u64]));
            // The first object comes after a part of a gap, so that the roads' starts are not all
            // alike.
            let mut at = -rng.unit() * mean;
            // The pairs of a band add to the stretch's length on average, so this ends: the bound is
            // for a stretch whose gaps are almost all nothing.
            for _ in 0..=(total / mean * 4.0) as usize + cell.items.len() {
                let item = &cell.items[rng.index(cell.items.len())];
                at += item.gap;
                if at > total {
                    break;
                }
                let kept = rng.unit() < keep((at / total).clamp(0.0, 1.0));
                let jitter = (rng.unit() - 0.5) * 2.0 * JITTER;
                if at < 0.0 || !kept {
                    continue;
                }
                out.push(Placed {
                    along: at,
                    left: cell.left,
                    offset: (item.offset + jitter).max(BAND_EDGES[0]),
                    marker: item.marker,
                    yaw_from_route: item.yaw_from_route,
                    behind_wall: item.behind_wall,
                });
            }
        }
        out.sort_by(|a, b| a.along.total_cmp(&b.along));
        out
    }
}

/// The kinds (object slots) that are start or finish furniture: each is given with where it
/// stands along a route `length` metres long (`kinds_at`: slot and metres from the route's start),
/// and one is furniture when it stands at least `FURNITURE_RATIO` times as thick within
/// `FURNITURE_REACH` of an end as along the rest, with at least `FURNITURE_LEAST` there.
pub fn furniture(kinds_at: &[(u8, f64)], length: f64) -> HashSet<u8> {
    let mut near: HashMap<u8, usize> = HashMap::new();
    let mut rest: HashMap<u8, usize> = HashMap::new();
    for &(kind, at) in kinds_at {
        let counts = if at < FURNITURE_REACH || length - at < FURNITURE_REACH {
            &mut near
        } else {
            &mut rest
        };
        *counts.entry(kind).or_insert(0) += 1;
    }
    let near_length = 2.0 * FURNITURE_REACH;
    let rest_length = (length - near_length).max(1.0);
    near.into_iter()
        .filter(|&(kind, n)| {
            let elsewhere = rest.get(&kind).copied().unwrap_or(0);
            n >= FURNITURE_LEAST
                && (n as f64 / near_length) >= FURNITURE_RATIO * (elsewhere as f64 / rest_length)
        })
        .map(|(kind, _)| kind)
        .collect()
}

/// A mix of numbers into one seed (splitmix64 steps).
pub fn mix(parts: &[u64]) -> u64 {
    let mut h = GAMMA;
    for &p in parts {
        h = splitmix(h ^ p.wrapping_mul(0xBF58_476D_1CE4_E5B9));
    }
    h
}

const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;

fn splitmix(state: u64) -> u64 {
    finalize(state.wrapping_add(GAMMA))
}

/// The scrambling step of splitmix64.
fn finalize(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A fixed pseudo-random sequence (splitmix64): the same on every machine.
pub(super) struct Rng(u64);

impl Rng {
    pub(super) fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(GAMMA);
        finalize(self.0)
    }

    /// A number from 0 up to (not including) 1.
    pub(super) fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A number below `n`.
    fn index(&mut self, n: usize) -> usize {
        ((self.unit() * n as f64) as usize).min(n - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(kind: u8, along: f64, left: f64) -> Seen {
        let mut marker = [0u8; FACE];
        marker[0] = 0xFF;
        marker[1] = kind;
        Seen {
            marker,
            along,
            left,
            yaw_from_route: 7,
        }
    }

    #[test]
    fn containers_machines_and_boards_are_furniture() {
        for kind in [65, 66, 38, 90, 98, 135, 138, 148, 150] {
            assert!(is_furniture_kind(kind), "{kind}");
        }
        // Trees, posts, houses, lamp posts and logs are roadside.
        for kind in [2, 3, 15, 99, 143, 152, 154, 82] {
            assert!(!is_furniture_kind(kind), "{kind}");
        }
    }

    #[test]
    fn the_crowds_and_people_are_spectators() {
        for kind in [90, 95, 96, 97, 98, 136, 142] {
            assert!(is_spectator_kind(kind), "{kind}");
        }
        for kind in [2, 5, 15, 89, 99, 143, 148, 153] {
            assert!(!is_spectator_kind(kind), "{kind}");
        }
    }

    fn model(points: &[[i32; 3]]) -> Vec<u8> {
        let mut file = vec![0u8; MODEL_POINTS_AT];
        file[MODEL_COUNT_AT..MODEL_COUNT_AT + 4]
            .copy_from_slice(&(points.len() as i32).to_le_bytes());
        for p in points {
            for v in p {
                file.extend_from_slice(&(v * super::super::course::UNIT).to_le_bytes());
            }
        }
        file
    }

    #[test]
    fn a_model_reaches_to_its_farthest_corner_from_the_middle_of_its_extent() {
        // A box 8 by 6 metres (x by z) off the origin, 5 metres high: the reach is its half
        // diagonal, whatever its height or where it stands in the file's own numbers.
        let file = model(&[[10, 0, 20], [18, 0, 20], [10, 5, 26], [18, 5, 26]]);
        assert!((model_reach(&file).unwrap() - 5.0).abs() < 1e-9);
        assert!(model_reach(&model(&[])).is_err());
        assert!(model_reach(&file[..file.len() - 4]).is_err());
        assert!(model_reach(&[0; 3]).is_err());
    }

    #[test]
    fn an_object_stands_beyond_its_reach_and_never_nearer_than_the_first_band() {
        assert_eq!(least_offset(0.2), BAND_EDGES[0]);
        assert!((least_offset(3.0) - (3.0 + ROAD_MARGIN)).abs() < 1e-9);
    }

    #[test]
    fn distances_fall_in_bands() {
        assert_eq!(band_of(0.5), None);
        assert_eq!(band_of(1.0), Some(0));
        assert_eq!(band_of(2.9), Some(0));
        assert_eq!(band_of(3.0), Some(1));
        assert_eq!(band_of(7.9), Some(1));
        assert_eq!(band_of(8.0), Some(2));
        assert_eq!(band_of(25.0), Some(3));
        assert_eq!(band_of(79.9), Some(4));
        assert_eq!(band_of(80.0), None);
    }

    #[test]
    fn a_stretch_is_sorted_by_side_band_and_gap() {
        let list = [
            seen(5, 10.0, 10.0),
            seen(5, 40.0, 10.5),
            seen(6, 25.0, -12.0),
            // On the verge and far off: left out. Outside the stretch: left out.
            seen(7, 30.0, 5.0),
            seen(7, 30.0, 200.0),
            seen(7, 600.0, 10.0),
            seen(8, 50.0, 10.0),
        ];
        let skip: HashSet<u8> = [8].into();
        let r = Roadside::measure(&list, 500.0, 6.0, Some(7.0), &skip);
        assert_eq!(r.count(), 3);
        let left = r.cells.iter().find(|c| c.left).unwrap();
        assert_eq!(left.band, 1);
        assert_eq!(left.items.len(), 2);
        assert_eq!(left.items[0].gap, 10.0);
        assert_eq!(left.items[1].gap, 30.0);
        assert!(left.items.iter().all(|i| i.behind_wall));
        let right = r.cells.iter().find(|c| !c.left).unwrap();
        assert_eq!((right.band, right.items[0].offset), (1, 6.0));
    }

    #[test]
    fn a_road_gets_the_stretchs_rate_and_kinds() {
        // A row of posts every 20 m on the left, beyond the road's edge by 2 m.
        let list: Vec<Seen> = (1..=50)
            .map(|i| seen(9, 20.0 * f64::from(i), 8.0))
            .collect();
        let r = Roadside::measure(&list, 1000.0, 6.0, None, &HashSet::new());
        let all = r.scatter(1, 2000.0, &|_| 1.0);
        assert!((95..=105).contains(&all.len()), "{}", all.len());
        assert!(all.iter().all(|p| p.left && p.marker[1] == 9));
        assert!(all.iter().all(|p| (1.6..=2.4).contains(&p.offset)));
        assert!(all.windows(2).all(|w| w[0].along <= w[1].along));
        // The same seed gives the same road and another seed another.
        assert_eq!(all, r.scatter(1, 2000.0, &|_| 1.0));
        assert_ne!(all, r.scatter(2, 2000.0, &|_| 1.0));
        // A share kept: half the road.
        let half = r.scatter(1, 2000.0, &|t| if t < 0.5 { 1.0 } else { 0.0 });
        assert!(half.iter().all(|p| p.along < 1000.0));
        assert!((45..=55).contains(&half.len()), "{}", half.len());
    }

    #[test]
    fn a_stretch_without_gaps_ends() {
        let list = vec![seen(9, 0.0, 8.0); 30];
        let r = Roadside::measure(&list, 1000.0, 6.0, None, &HashSet::new());
        assert!(r.scatter(3, 5000.0, &|_| 1.0).is_empty());
    }

    #[test]
    fn furniture_stands_thick_at_the_ends_only() {
        let mut list = Vec::new();
        // Kind 50: gantries at the start and finish. Kind 2: posts everywhere. Kind 3: a few near
        // the start, and as many along the rest.
        for k in 0..6 {
            list.push((50, 20.0 * f64::from(k)));
            list.push((50, 19_900.0 - 20.0 * f64::from(k)));
        }
        for k in 0..1000 {
            list.push((2, 20.0 * f64::from(k)));
        }
        for k in 0..30 {
            list.push((3, 100.0 + 600.0 * f64::from(k)));
        }
        let kinds = furniture(&list, 20_000.0);
        assert_eq!(kinds, [50].into());
    }

    #[test]
    fn a_generator_is_the_same_everywhere() {
        // Values worked out by hand from the splitmix64 definition.
        let mut rng = Rng::new(0);
        assert_eq!(rng.next(), 0xE220_A839_7B1D_CDAF);
        assert_eq!(rng.next(), 0x6E78_9E6A_A1B9_65F4);
        assert_eq!(mix(&[1, 2]), mix(&[1, 2]));
        assert_ne!(mix(&[1, 2]), mix(&[2, 1]));
    }
}
