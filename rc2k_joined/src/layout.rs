//! Where each stage of a rally stands in the one course: each later stage turned by whole quarter
//! turns and moved by whole cells so that its start lies a few kilometres from the earlier
//! stage's end, the road between them bends little, and nothing overlaps (the car finds the
//! ground under it by its place in the plan only, and what one stage draws would show through
//! another's: so no two stages' faces, nor a road and a stage's faces, may lie over each other).

use super::course::{CELL_UNITS, CourseImage, UNIT, cell_of, is_geometry, turn_units};
use super::cut;
use super::maths;
use super::profile::route;
use super::road::{CentrePoint, Place, centre_line, heading_gap};
use super::{BuildError, MIDDLE_CLEAR};
use rc2k_roadkit::cheap::{Map as HashMap, Set as HashSet};
use std::rc::Rc;

/// How far from the origin any point may lie, in metres: the points are 16.16 numbers, which end
/// at 32768.
pub const LIMIT: f64 = 30_000.0;
/// The cells of margin kept round a stage's ground (and a road's corridor).
const MARGIN: i32 = 2;
/// The distances between a stage's end and the next stage's start tried, in metres, in the order
/// of their preference among roads that bend alike: a road is at least `road::LEAST_LENGTH` long,
/// so the ends nearer than that are joined by a road that bends the more (an S, a U), and the
/// stage sits beside or behind the last.
const GAPS: [f64; 17] = [
    1000.0, 1050.0, 1100.0, 1200.0, 1300.0, 1500.0, 900.0, 800.0, 700.0, 600.0, 500.0, 450.0,
    400.0, 350.0, 300.0, 1800.0, 2200.0,
];
/// The gaps tried when the near ones lay nothing out: the near ones, then farther (a road is at
/// most 7 km, or the rally's roads would be longer than its stages).
const WIDE_GAPS: [f64; 27] = [
    1000.0, 1050.0, 1100.0, 1200.0, 1300.0, 1500.0, 900.0, 800.0, 700.0, 600.0, 500.0, 450.0,
    400.0, 350.0, 300.0, 1400.0, 1600.0, 1700.0, 1800.0, 1900.0, 2000.0, 2200.0, 2400.0, 2800.0,
    3200.0, 4400.0, 7000.0,
];
/// The metres short of a stage's cut reach (`cut::reach`) up to which a road may lie over the
/// ground of the stage it joins: the ground there is taken away.
const JOIN_SHORT: f64 = 100.0;
/// The metres between checks along a road.
const CHECK_STEP: f64 = 8.0;

/// What layout needs to know of a stage, in the stage's own place.
#[derive(Clone, Debug)]
pub struct Shape {
    /// The route's first checkpoint, in metres.
    pub start: (f64, f64),
    pub start_height: f64,
    /// The route's direction at its start (radians in the plan).
    pub start_heading: f64,
    pub end: (f64, f64),
    pub end_height: f64,
    pub end_heading: f64,
    /// The metres beyond its end and behind its start that the stage's ground is taken away
    /// where a road joins (`cut::reach`).
    pub end_reach: f64,
    pub start_reach: f64,
    /// The cells holding faces (ground and scenery).
    pub ground: HashSet<(i32, i32)>,
    /// The same without the faces a joined start's and a joined end's cut takes away
    /// (`cut::beyond`), by which ends are joined: indexed by `joined`.
    cut_ground: [HashSet<(i32, i32)>; 3],
    /// The cells the points lie in, the lowest and highest.
    pub low: (i32, i32),
    pub high: (i32, i32),
}

/// A stage's turn and move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub turns: u32,
    pub cells_x: i32,
    pub cells_z: i32,
    /// The height added, in whole units.
    pub up: i32,
}

impl Placement {
    pub const HOME: Placement = Placement {
        turns: 0,
        cells_x: 0,
        cells_z: 0,
        up: 0,
    };
}

/// Which ends of a stage a road joins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Joined {
    pub start: bool,
    pub end: bool,
}

impl Shape {
    /// The cells of the stage's ground as a layout counts them: all of them, or without what the
    /// roads that join the `joined` ends take away.
    fn ground_for(&self, joined: Option<Joined>) -> &HashSet<(i32, i32)> {
        match joined {
            Some(Joined {
                start: true,
                end: true,
            }) => &self.cut_ground[2],
            Some(Joined { start: true, .. }) => &self.cut_ground[0],
            Some(Joined { end: true, .. }) => &self.cut_ground[1],
            _ => &self.ground,
        }
    }

    /// The shape of a stage with the route `chain`. Refused: a route shorter than ten
    /// checkpoints.
    pub fn of(image: &CourseImage, chain: &[usize]) -> Result<Shape, BuildError> {
        if chain.len() < 10 {
            return Err(BuildError::new("a route of fewer than ten checkpoints"));
        }
        let points = route(image, chain);
        let (a, b) = (&points[0], &points[points.len() - 1]);
        let ahead = &points[8];
        let behind = &points[points.len() - 9];
        let (start_reach, end_reach) = (
            cut::reach(image, &points, a, ahead),
            cut::reach(image, &points, b, behind),
        );
        let mut start_cut = vec![false; image.faces.len()];
        cut::beyond(image, a, ahead, start_reach, &mut start_cut);
        let mut end_cut = vec![false; image.faces.len()];
        cut::beyond(image, b, behind, end_reach, &mut end_cut);
        let cells_of = |keep: &dyn Fn(usize) -> bool| {
            let mut cells = HashSet::default();
            for (n, face) in image.faces.iter().enumerate() {
                if is_geometry(face) && keep(n) {
                    for k in 0..4 {
                        let p = image.corner(face, k);
                        cells.insert(cell_of(p[0], p[2]));
                    }
                }
            }
            cells
        };
        let ground = cells_of(&|_| true);
        let cut_ground = [
            cells_of(&|n| !start_cut[n]),
            cells_of(&|n| !end_cut[n]),
            cells_of(&|n| !start_cut[n] && !end_cut[n]),
        ];
        let mut low = (i32::MAX, i32::MAX);
        let mut high = (i32::MIN, i32::MIN);
        for p in &image.points {
            let c = cell_of(p[0], p[2]);
            low = (low.0.min(c.0), low.1.min(c.1));
            high = (high.0.max(c.0), high.1.max(c.1));
        }
        Ok(Shape {
            start: a.place,
            start_height: a.height,
            start_heading: maths::atan2(ahead.place.1 - a.place.1, ahead.place.0 - a.place.0),
            end: b.place,
            end_height: b.height,
            end_heading: maths::atan2(b.place.1 - behind.place.1, b.place.0 - behind.place.0),
            end_reach,
            start_reach,
            ground,
            cut_ground,
            low,
            high,
        })
    }
}

/// A cell turned by `turns` quarter turns about the origin.
fn turn_cell(mut c: (i32, i32), turns: u32) -> (i32, i32) {
    for _ in 0..turns % 4 {
        c = (-c.1 - 1, c.0);
    }
    c
}

/// The cells of `set` turned and moved by a placement.
#[cfg(test)]
fn placed_cells(set: &HashSet<(i32, i32)>, p: &Placement) -> HashSet<(i32, i32)> {
    set.iter()
        .map(|&c| {
            let t = turn_cell(c, p.turns);
            (t.0 + p.cells_x, t.1 + p.cells_z)
        })
        .collect()
}

fn with_margin(set: &HashSet<(i32, i32)>, margin: i32) -> HashSet<(i32, i32)> {
    let mut out = HashSet::with_capacity_and_hasher(set.len() * 4, Default::default());
    for &(x, z) in set {
        for dx in -margin..=margin {
            for dz in -margin..=margin {
                out.insert((x + dx, z + dz));
            }
        }
    }
    out
}

/// A place of a shape's end turned and moved.
fn placed(p: (f64, f64), placement: &Placement) -> (f64, f64) {
    let (x, z) = turn_units(p.0, p.1, placement.turns);
    (
        x + f64::from(placement.cells_x * CELL_UNITS),
        z + f64::from(placement.cells_z * CELL_UNITS),
    )
}

/// The middle of a stage's cells as placed, in metres.
fn middle(shape: &Shape, placement: &Placement) -> (f64, f64) {
    let (x, z) = (
        f64::from(shape.low.0 + shape.high.0 + 1) * f64::from(CELL_UNITS) / 2.0,
        f64::from(shape.low.1 + shape.high.1 + 1) * f64::from(CELL_UNITS) / 2.0,
    );
    placed((x, z), placement)
}

/// A stage's ground cells turned by a number of quarter turns (not yet moved), and those cells
/// with their margin: what a search asks of a stage at every place it tries, worked out once (a
/// search tries thousands of places, and the sets are the same but for the move).
struct Turned {
    cells: Vec<(i32, i32)>,
    margined: HashSet<(i32, i32)>,
}

/// The turned grounds the searches of a layout have asked for: by stage, whether its ground is
/// counted without what the joins take away, and the turns.
#[derive(Default)]
struct Grounds {
    known: HashMap<(usize, bool, u32), Rc<Turned>>,
    /// The roads' lines already drawn, by their two ends (`Grounds::line`).
    lines: HashMap<[u64; 6], Option<Rc<Vec<CentrePoint>>>>,
}

impl Grounds {
    fn of(&mut self, shapes: &[Shape], search: &Search, i: usize, turns: u32) -> Rc<Turned> {
        let turned = self
            .known
            .entry((i, search.cut_aware, turns % 4))
            .or_insert_with(|| {
                let ground = shapes[i].ground_for(search.joined(i, shapes.len()));
                let cells: Vec<(i32, i32)> = ground.iter().map(|&c| turn_cell(c, turns)).collect();
                let margined = with_margin(&cells.iter().copied().collect(), MARGIN);
                Rc::new(Turned { cells, margined })
            });
        Rc::clone(turned)
    }

    /// The line of a road between two ends for the layout's checks (`centre_line`, a point
    /// every `CHECK_STEP` metres; none where no road can be drawn), drawn once for each pair of
    /// ends: the searches come back to the same places many times (each search and each of its
    /// shaken runs begins again from the first stage), and drawing the line is most of what a
    /// place tried costs.
    fn line(&mut self, from: Place, to: Place) -> Option<Rc<Vec<CentrePoint>>> {
        let key = [from.x, from.z, from.heading, to.x, to.z, to.heading].map(f64::to_bits);
        let line = self.lines.entry(key).or_insert_with(|| {
            let ends = [from, to].map(|p| Place { y: 0.0, ..p });
            centre_line(ends[0], ends[1], CHECK_STEP).ok().map(Rc::new)
        });
        line.clone()
    }
}

/// What a placed stage and its road have occupied.
#[derive(Default)]
struct Taken {
    /// Each placed stage's ground (its cells with their margin, turned) and the cells it is
    /// moved by.
    stages: Vec<(Rc<Turned>, (i32, i32))>,
    /// Where each placed stage's middle is, in metres.
    middles: Vec<(f64, f64)>,
    /// Each road's cells with their margin.
    roads: Vec<HashSet<(i32, i32)>>,
    /// How many of the stages' and roads' cells each cell is in (the union, for a quick look).
    occupied: HashMap<(i32, i32), u32>,
}

impl Taken {
    fn add(&mut self, cells: &HashSet<(i32, i32)>) {
        for &c in cells {
            *self.occupied.entry(c).or_default() += 1;
        }
    }

    fn remove(&mut self, cells: &HashSet<(i32, i32)>) {
        for c in cells {
            if let Some(n) = self.occupied.get_mut(c) {
                *n -= 1;
                if *n == 0 {
                    self.occupied.remove(c);
                }
            }
        }
    }

    /// Whether a cell is one of placed stage `n`'s, with its margin.
    fn in_stage(&self, n: usize, cell: (i32, i32)) -> bool {
        let (ground, by) = &self.stages[n];
        ground.margined.contains(&(cell.0 - by.0, cell.1 - by.1))
    }

    fn push_stage(&mut self, ground: Rc<Turned>, by: (i32, i32), middle: (f64, f64)) {
        for c in &ground.margined {
            *self.occupied.entry((c.0 + by.0, c.1 + by.1)).or_default() += 1;
        }
        self.stages.push((ground, by));
        self.middles.push(middle);
    }

    fn pop_stage(&mut self) {
        if let Some((ground, by)) = self.stages.pop() {
            for c in &ground.margined {
                let cell = (c.0 + by.0, c.1 + by.1);
                if let Some(n) = self.occupied.get_mut(&cell) {
                    *n -= 1;
                    if *n == 0 {
                        self.occupied.remove(&cell);
                    }
                }
            }
        }
        self.middles.pop();
    }

    fn push_road(&mut self, cells: HashSet<(i32, i32)>) {
        self.add(&cells);
        self.roads.push(cells);
    }

    fn pop_road(&mut self) {
        if let Some(cells) = self.roads.pop() {
            self.remove(&cells);
        }
    }
}

/// The directions tried for the line from a stage's end to the next stage's start, in degrees
/// from the end's own heading: every fifteen degrees, round to the way back.
const SWINGS: [f64; 25] = [
    0.0, 15.0, -15.0, 30.0, -30.0, 45.0, -45.0, 60.0, -60.0, 75.0, -75.0, 90.0, -90.0, 105.0,
    -105.0, 120.0, -120.0, 135.0, -135.0, 150.0, -150.0, 165.0, -165.0, 180.0, -180.0,
];
/// The degrees of turning (the line's direction off the end's heading, and the next start's
/// heading off the line) that rank two places alike.
const TURN_STEP: f64 = 15.0;
/// The most places tried in the last search.
const WIDE_BUDGET: usize = 100_000;

/// A shaken search sorts the candidates by their place in the plain order (0 to `SHAKE_RANGE`) plus
/// noise of 0 to `SHAKE_RANGE`, so a candidate moves up or down by about half the order's length.
const SHAKE_RANGE: f64 = 4.0;

/// A repeatable run of numbers from 0 to `SHAKE_RANGE` (splitmix64).
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64 * SHAKE_RANGE
    }
}

/// A place tried for a stage: the quarter turns, the direction off the last stage's end's
/// heading (degrees) and the distance from that end (metres) of its start.
type Candidate = (u32, f64, f64);

/// Which gaps a search tries.
#[derive(Clone, Copy)]
struct Search {
    /// Whether the stages' ground is counted without what the roads' joins take away.
    cut_aware: bool,
    gaps: &'static [f64],
    /// The longest road, in metres, this search takes.
    longest: f64,
    /// 0 for the plain order, else the run of the shaken order.
    shake: u64,
    budget: usize,
    /// How many shaken runs follow the plain one, each of a fifth of its places.
    shakes: u64,
}

impl Search {
    /// Which ends of stage `i` of `count` a road joins, if this search counts the ground without
    /// what the joins take away.
    fn joined(&self, i: usize, count: usize) -> Option<Joined> {
        self.cut_aware.then_some(Joined {
            start: i > 0,
            end: i + 1 < count,
        })
    }
}

/// The longest road, in metres, the first search takes: the floor and a little over.
const SHORT_ROAD: f64 = 1080.0;
/// The searches in turn: the shortest roads, longer ones, then any road and farther gaps.
const SEARCHES: [Search; 4] = [
    Search {
        cut_aware: true,
        gaps: &GAPS,
        longest: SHORT_ROAD,
        shake: 0,
        budget: 10_000,
        shakes: 2,
    },
    Search {
        cut_aware: true,
        gaps: &GAPS,
        longest: 1180.0,
        shake: 0,
        budget: 20_000,
        shakes: 3,
    },
    Search {
        cut_aware: true,
        gaps: &GAPS,
        longest: 1400.0,
        shake: 0,
        budget: 20_000,
        shakes: 3,
    },
    Search {
        cut_aware: true,
        gaps: &WIDE_GAPS,
        longest: f64::MAX,
        shake: 0,
        budget: WIDE_BUDGET,
        shakes: 6,
    },
];
/// The placements of `shapes` (the first stays where it is). A stage is tried at each of the four
/// turns and several gaps and directions from the last stage's end, the least bending road first;
/// a stage that finds no place sends the earlier one on to its next. The searches go from the
/// shortest roads to any, each with its shaken runs (the same places in another order) when the
/// plain one lays nothing out; the first layout found is taken. Refused: no layout found.
///
/// `copy_of` says for each join (join `n` joins stages `n` and `n + 1`) the first join of the
/// course that is the same join (`course_joins::first_of_each`): a join that occurs again is laid
/// as a copy of the first, its two stages moved by the same whole cells and up or down alike, with
/// no turn of their own that the first's two do not have, so that the road between them comes out
/// the same and what is said of the join (in metres from its ends, or at a place of the course
/// moved by `shifts_of`) holds at every place it occurs.
pub fn place_stages(shapes: &[Shape], copy_of: &[usize]) -> Result<Vec<Placement>, BuildError> {
    let mut grounds = Grounds::default();
    for level in SEARCHES {
        for shake in 0..=level.shakes {
            let search = Search {
                shake,
                budget: if shake == 0 {
                    level.budget
                } else {
                    level.budget / 5
                },
                ..level
            };
            let mut placements = vec![Placement::HOME];
            let mut taken = Taken::default();
            taken.push_stage(
                grounds.of(shapes, &search, 0, 0),
                (0, 0),
                middle(&shapes[0], &Placement::HOME),
            );
            let mut budget = search.budget;
            if place(
                1,
                Task {
                    shapes,
                    copy_of,
                    search: &search,
                },
                &mut grounds,
                &mut placements,
                &mut taken,
                &mut budget,
            ) {
                return Ok(placements);
            }
        }
    }
    Err(BuildError::new(
        "no layout of the stages leaves room for their roads and each other",
    ))
}

/// What a search lays out: the stages' shapes, which join each is a copy of, and its limits.
#[derive(Clone, Copy)]
struct Task<'a> {
    shapes: &'a [Shape],
    copy_of: &'a [usize],
    search: &'a Search,
}

/// Places stage `i` and the ones after it; whether all were placed.
fn place(
    i: usize,
    task: Task,
    grounds: &mut Grounds,
    placements: &mut Vec<Placement>,
    taken: &mut Taken,
    budget: &mut usize,
) -> bool {
    let Task {
        shapes,
        copy_of,
        search,
    } = task;
    if i == shapes.len() {
        return true;
    }
    let before = &shapes[i - 1];
    let before_placement = placements[i - 1];
    let a_end = placed(before.end, &before_placement);
    let a_heading =
        before.end_heading + f64::from(before_placement.turns) * std::f64::consts::FRAC_PI_2;
    let a_height = before.end_height + f64::from(before_placement.up);
    let shape = &shapes[i];
    // The turns, directions and gaps to try, the least bending road first: the line's direction
    // off the end's heading and the next start's heading off the line (in steps of `TURN_STEP`
    // degrees), then the gaps in their order, then the stage that lies farthest from the middle
    // of the stages placed so far (so that the rally spreads out and does not close in on
    // itself). A shaken search puts them in a different order (near ones still tending to come
    // first) so that a stuck layout is tried afresh.
    let count = taken.middles.len() as f64;
    let mass = taken
        .middles
        .iter()
        .fold((0.0, 0.0), |m, c| (m.0 + c.0 / count, m.1 + c.1 / count));
    let mut keyed: Vec<(f64, usize, f64, Candidate)> = Vec::new();
    for k in 0..4u32 {
        let b_heading = shape.start_heading + f64::from(k) * std::f64::consts::FRAC_PI_2;
        let rotated = turn_units(shape.start.0, shape.start.1, k);
        for &swing in &SWINGS {
            let direction = a_heading + swing.to_radians();
            let off_line = heading_gap(b_heading, direction).abs().to_degrees();
            let bend = ((swing.abs() + off_line) / TURN_STEP).round();
            for (rank, &gap) in search.gaps.iter().enumerate() {
                let target = (
                    a_end.0 + gap * maths::cos(direction),
                    a_end.1 + gap * maths::sin(direction),
                );
                let at = middle(
                    shape,
                    &Placement {
                        turns: k,
                        cells_x: ((target.0 - rotated.0) / f64::from(CELL_UNITS)).round() as i32,
                        cells_z: ((target.1 - rotated.1) / f64::from(CELL_UNITS)).round() as i32,
                        up: 0,
                    },
                );
                keyed.push((
                    bend,
                    rank,
                    -maths::hypot(at.0 - mass.0, at.1 - mass.1),
                    (k, swing, gap),
                ));
            }
        }
    }
    keyed.sort_by(|a, b| {
        a.0.total_cmp(&b.0)
            .then(a.1.cmp(&b.1))
            .then(a.2.total_cmp(&b.2))
    });
    let mut candidates: Vec<Candidate> = keyed.into_iter().map(|c| c.3).collect();
    if search.shake > 0 {
        let mut noise = Noise(search.shake.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ i as u64);
        let mut keyed: Vec<(f64, Candidate)> = candidates
            .iter()
            .enumerate()
            .map(|(rank, &c)| {
                (
                    rank as f64 / candidates.len() as f64 * SHAKE_RANGE + noise.next(),
                    c,
                )
            })
            .collect();
        keyed.sort_by(|a, b| a.0.total_cmp(&b.0));
        candidates = keyed.into_iter().map(|(_, c)| c).collect();
    }
    // A join that occurs again is the first one's copy: this stage's place follows from the last
    // stage's (which must have the turn the first's has), and a stage that the next join copies
    // from an earlier one takes the turn of that one's.
    let forced = match copy_of.get(i - 1) {
        Some(&first) if first != i - 1 => {
            let (here, was, then) = (placements[i - 1], placements[first], placements[first + 1]);
            if here.turns != was.turns {
                return false;
            }
            Some(Placement {
                turns: then.turns,
                cells_x: then.cells_x + here.cells_x - was.cells_x,
                cells_z: then.cells_z + here.cells_z - was.cells_z,
                up: then.up + here.up - was.up,
            })
        }
        _ => None,
    };
    match forced {
        Some(p) => candidates = vec![(p.turns, 0.0, 0.0)],
        None => {
            if let Some(&first) = copy_of.get(i).filter(|&&f| f != i) {
                let turns = placements[first].turns;
                candidates.retain(|c| c.0 == turns);
            }
        }
    }
    let mut turned_by: [Option<Rc<Turned>>; 4] = [None, None, None, None];
    for (k, swing, gap) in candidates {
        if *budget == 0 {
            return false;
        }
        *budget -= 1;
        let b_heading = shape.start_heading + f64::from(k) * std::f64::consts::FRAC_PI_2;
        let rotated_start = turn_units(shape.start.0, shape.start.1, k);
        let turned = Rc::clone(
            turned_by[(k % 4) as usize].get_or_insert_with(|| grounds.of(shapes, search, i, k)),
        );
        let direction = a_heading + swing.to_radians();
        let target = (
            a_end.0 + gap * maths::cos(direction),
            a_end.1 + gap * maths::sin(direction),
        );
        let placement = forced.unwrap_or(Placement {
            turns: k,
            cells_x: ((target.0 - rotated_start.0) / f64::from(CELL_UNITS)).round() as i32,
            cells_z: ((target.1 - rotated_start.1) / f64::from(CELL_UNITS)).round() as i32,
            up: (a_height - shape.start_height).round() as i32,
        });
        let Some(road) = fits(
            shape,
            &turned,
            &placement,
            taken,
            grounds,
            &Join {
                a_end,
                a_heading,
                a_height,
                b_heading,
                over_before: before.end_reach - JOIN_SHORT,
                over_after: shape.start_reach - JOIN_SHORT,
                longest: search.longest,
            },
            i,
        ) else {
            continue;
        };
        taken.push_stage(
            turned,
            (placement.cells_x, placement.cells_z),
            middle(shape, &placement),
        );
        taken.push_road(road);
        placements.push(placement);
        if place(i + 1, task, grounds, placements, taken, budget) {
            return true;
        }
        placements.pop();
        taken.pop_road();
        taken.pop_stage();
    }
    false
}

/// How far each join's two stages lie from the same join's first place, in metres (x, up, z): the
/// shift that carries a place of the first join's to the same place of the join at `n`
/// (`place_stages` gives the copies the turns of the first, so a shift is all there is to it). A
/// join that is the first of its kind has none.
pub fn shifts_of(placements: &[Placement], copy_of: &[usize]) -> Vec<[f64; 3]> {
    copy_of
        .iter()
        .enumerate()
        .map(|(n, &first)| {
            let (here, was) = (placements[n], placements[first]);
            [
                f64::from((here.cells_x - was.cells_x) * CELL_UNITS),
                f64::from(here.up - was.up),
                f64::from((here.cells_z - was.cells_z) * CELL_UNITS),
            ]
        })
        .collect()
}

/// Where a road leaves the previous stage and arrives at the next, and how far along it may lie
/// over the ground of each.
struct Join {
    a_end: (f64, f64),
    a_heading: f64,
    a_height: f64,
    b_heading: f64,
    /// The metres from the road's start up to which it may lie over the previous stage's ground.
    over_before: f64,
    /// The metres from the road's end back to which it may lie over the next stage's ground.
    over_after: f64,
    /// The longest road, in metres, the search takes.
    longest: f64,
}

/// The cells a road's corridor takes if `shape` placed as `placement` fits (the road leaves the
/// previous stage and arrives at the stage's start, as `join` says), else `None`. `turned` is the
/// shape's ground turned by the placement's turns (not yet moved).
fn fits(
    shape: &Shape,
    turned: &Turned,
    placement: &Placement,
    taken: &Taken,
    grounds: &mut Grounds,
    join: &Join,
    index: usize,
) -> Option<HashSet<(i32, i32)>> {
    // The stage within the limit.
    let corners = [
        (shape.low.0, shape.low.1),
        (shape.high.0 + 1, shape.high.1 + 1),
        (shape.low.0, shape.high.1 + 1),
        (shape.high.0 + 1, shape.low.1),
    ];
    for c in corners {
        let p = placed(
            (f64::from(c.0 * CELL_UNITS), f64::from(c.1 * CELL_UNITS)),
            placement,
        );
        if p.0.abs() > LIMIT || p.1.abs() > LIMIT {
            return None;
        }
    }
    // Ground over earlier ground or an earlier road.
    let moved = |&(x, z): &(i32, i32)| (x + placement.cells_x, z + placement.cells_z);
    if turned
        .cells
        .iter()
        .map(moved)
        .any(|c| taken.occupied.contains_key(&c))
    {
        return None;
    }
    let start = placed(shape.start, placement);
    // A road is no shorter than the straight way between its ends: no line need be drawn to
    // tell that one is too long.
    if maths::hypot(start.0 - join.a_end.0, start.1 - join.a_end.1) > join.longest {
        return None;
    }
    let line = grounds.line(
        Place {
            x: join.a_end.0,
            z: join.a_end.1,
            y: join.a_height,
            heading: join.a_heading,
        },
        Place {
            x: start.0,
            z: start.1,
            y: join.a_height,
            heading: join.b_heading,
        },
    )?;
    let total = line.last().map_or(0.0, |p| p.along);
    if total > join.longest {
        return None;
    }
    // Before the road's middle no part of the road may come within `MIDDLE_CLEAR` metres of the
    // next stage's start (its own faces would show there), after it of the previous stage's end.
    let apart = |p: &CentrePoint, at: (f64, f64)| maths::hypot(p.x - at.0, p.z - at.1);
    let start_at = (line[line.len() - 1].x, line[line.len() - 1].z);
    if line.iter().any(|p| {
        if p.along < total / 2.0 {
            apart(p, start_at) < MIDDLE_CLEAR
        } else {
            apart(p, join.a_end) < MIDDLE_CLEAR
        }
    }) {
        return None;
    }
    let mut road = HashSet::default();

    // The cells near the stage's own start the road may not lie over (but at its end).
    let mut near_start: Vec<(i32, i32)> = Vec::new();
    for p in line.iter() {
        let c = cell_of(
            (p.x * f64::from(UNIT)) as i32,
            (p.z * f64::from(UNIT)) as i32,
        );
        // The road may lie over the ground of the two stages it joins at their ends only.
        let on_before = p.along > join.over_before;
        let on_after = p.along < total - join.over_after;
        for dx in -1..=1 {
            for dz in -1..=1 {
                let cell = (c.0 + dx, c.1 + dz);
                if taken.occupied.contains_key(&cell)
                    && ((0..taken.stages.len())
                        .any(|n| taken.in_stage(n, cell) && !(n + 1 == index && !on_before))
                        || taken.roads.iter().any(|r| r.contains(&cell)))
                {
                    return None;
                }
                if on_after {
                    near_start.push(cell);
                }
                road.insert(cell);
            }
        }
    }
    // (The stage's own ground with its margin, moved: asked for by the cell moved back.)
    let own = |cell: &(i32, i32)| {
        turned
            .margined
            .contains(&(cell.0 - placement.cells_x, cell.1 - placement.cells_z))
    };
    if near_start.iter().any(own) {
        return None;
    }
    Some(with_margin(&road, MARGIN))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::tests::straight;

    /// A stage that is a straight route of `n` checkpoints from (x0, z0) along x.
    fn shape(n: usize, x0: i32, z0: i32) -> Shape {
        let image = straight(n, x0, z0);
        let chain = image.chain().unwrap();
        Shape::of(&image, &chain).unwrap()
    }

    #[test]
    fn a_stage_is_described_by_its_route_and_ground() {
        let s = shape(300, -1000, 40);
        assert!((s.start.0 + 1000.0).abs() < 1e-6 && (s.start.1 - 40.0).abs() < 1e-6);
        assert!(s.start_heading.abs() < 1e-6 && s.end_heading.abs() < 1e-6);
        assert!((s.end.0 - 1392.0).abs() < 1e-6);
        assert!(!s.ground.is_empty());
        // A route that is too short has no shape.
        let image = straight(5, 0, 0);
        assert!(Shape::of(&image, &image.chain().unwrap()).is_err());
    }

    #[test]
    fn a_cell_turns_as_its_points_do() {
        for turns in 0..4 {
            for (x, z) in [(5.0f64, 9.0f64), (-3.5, 70.2), (-100.9, -33.3)] {
                let cell = ((x / 32.0).floor() as i32, (z / 32.0).floor() as i32);
                let (tx, tz) = turn_units(x, z, turns);
                let expect = ((tx / 32.0).floor() as i32, (tz / 32.0).floor() as i32);
                assert_eq!(turn_cell(cell, turns), expect, "{turns} {x} {z}");
            }
        }
    }

    #[test]
    fn a_rally_of_straight_stages_is_laid_out_without_overlap() {
        // Six stages that all run along +x: each is placed after the last, none turned.
        let shapes: Vec<Shape> = (0..6).map(|_| shape(300, -1200, 0)).collect();
        let placements = place_stages(&shapes, &[0, 1, 2, 3, 4]).unwrap();
        assert_eq!(placements[0], Placement::HOME);
        let mut cells: Vec<HashSet<(i32, i32)>> = Vec::new();
        for (s, p) in shapes.iter().zip(&placements) {
            let mine = placed_cells(&s.ground, p);
            assert!(cells.iter().all(|c| c.is_disjoint(&mine)));
            cells.push(mine);
        }
        // Each start lies a road's length from the last end, along its direction.
        for w in 1..shapes.len() {
            let end = placed(shapes[w - 1].end, &placements[w - 1]);
            let start = placed(shapes[w].start, &placements[w]);
            let d = maths::hypot(start.0 - end.0, start.1 - end.1);
            assert!((1000.0..1600.0).contains(&d), "{d}");
        }
        // The whole is inside the limit.
        for p in &placements {
            assert!(placed((0.0, 0.0), p).0.abs() < LIMIT);
        }
    }

    #[test]
    fn stages_as_long_as_the_space_lie_back_beside_each_other() {
        // The second stage cannot follow the first along its way (they span the space), so a road
        // turns back and it runs the other way beside the first.
        let long = shape(5000, -20_000, 0);
        let placements = place_stages(&[long.clone(), long], &[0]).unwrap();
        assert_eq!(placements[1].turns, 2);
    }

    #[test]
    fn a_rally_that_cannot_fit_is_refused() {
        // Stages that fill the space in both directions leave no room for a road.
        let long = shape(5000, -20_000, 0);
        let wide = Shape {
            low: (long.low.0, -1000),
            high: (long.high.0, 1000),
            ground: (long.low.0..=long.high.0)
                .flat_map(|x| (-1000..=1000).step_by(4).map(move |z| (x, z)))
                .collect(),
            ..long.clone()
        };
        assert!(place_stages(&[wide.clone(), wide], &[0]).is_err());
    }

    #[test]
    fn a_join_that_occurs_again_is_laid_as_a_copy_of_the_first() {
        // Stage A, stage B, A again, B again: the join A -> B is the same at the third place, so
        // the second A -> B lies as the first does, moved by whole cells.
        let (a, b) = (shape(300, -1200, 0), shape(260, -1000, 40));
        let shapes = [a.clone(), b.clone(), a.clone(), b.clone()];
        let copy_of = [0, 1, 0];
        let placements = place_stages(&shapes, &copy_of).unwrap();
        assert_eq!(placements[2].turns, placements[0].turns);
        assert_eq!(placements[3].turns, placements[1].turns);
        let shift = |n: usize, m: usize| {
            (
                placements[n].cells_x - placements[m].cells_x,
                placements[n].cells_z - placements[m].cells_z,
                placements[n].up - placements[m].up,
            )
        };
        assert_eq!(shift(3, 1), shift(2, 0));
        let shifts = shifts_of(&placements, &copy_of);
        assert_eq!(shifts[0], [0.0; 3]);
        assert_eq!(shifts[1], [0.0; 3]);
        let (x, up, z) = shift(2, 0);
        assert_eq!(
            shifts[2],
            [
                f64::from(x * CELL_UNITS),
                f64::from(up),
                f64::from(z * CELL_UNITS)
            ]
        );
        // No two stages' ground overlaps (the copy is another place, not the same one).
        let cells: Vec<_> = shapes
            .iter()
            .zip(&placements)
            .map(|(s, p)| placed_cells(&s.ground, p))
            .collect();
        for (n, one) in cells.iter().enumerate() {
            assert!(cells[n + 1..].iter().all(|other| one.is_disjoint(other)));
        }
    }
}
