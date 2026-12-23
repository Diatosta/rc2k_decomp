//! A secondary road closed to cars where it ends on another road, as the game's stages close the
//! roads that leave their route: a Road Closed barrier across the road a few metres in from the
//! junction, read from the junction. The barrier is the road's own (`LinePoint::closed` on the end
//! point): it is made again from the road as it is at every Apply, so no line of its own has to be
//! kept in step with the road.
//!
//! The game's barrier (stage 26, Cringle, the model; the others are alike): a concrete bar 1.0 m
//! high and 0.57 m thick across the road, and on its far edge one Road Closed board 4 m long and
//! 1.5 m high, whatever the road's width (530 of the game's 538 boards stand alone); a loose row of
//! traffic cones (object kind `CONE`) a few metres in front of it on some stages. Here the bar runs
//! straight across and each end goes on to the wall that lines that side of the road (a fence, a
//! wall, a tree wall), or stops just past the road's edge where there is none. Its look is the
//! built-in wall look "Road closed" (`wall_preset`); the board is the wall's own (`wall_board`).

use super::EditError;
use super::image::{CourseImage, MARKER, PointUsers, UNIT, dword, is_drawn};
use super::lines::{self, Ground, Line, LinePoint, Made, Spec, Wall};
use super::lines_snap;
use super::look::{AddedFace, Look, OBJECT_GROUND, OBJECT_YAW};
use super::road_line::{Built, Road, RoadSide, TieRoad};
use super::road_network::PlaceOverride;
use super::wall_attach;
use super::wall_board::WallBoard;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// Millimetres in a metre.
const MM: f64 = 1000.0;

/// How far from the edge of the road it meets the barrier stands when the point does not say, in
/// millimetres: the game's barriers stand 6 to 28 m from the route's middle (half of them 14.5 m),
/// which on its roads is 8 to 10 m from the edge of the road met.
pub const DEFAULT_FROM_EDGE: i32 = 9000;
/// The distances from the met road's edge a barrier may be asked to stand at, in millimetres.
pub const FROM_EDGES: std::ops::RangeInclusive<i32> = 0..=100_000;
/// The block's height and thickness, in millimetres (the game's).
pub const BLOCK_HEIGHT: i32 = 1000;
pub const BLOCK_THICKNESS: i32 = 570;
/// The boards' height and length, in millimetres (the game's).
pub const BOARD_HEIGHT: i32 = 1500;
pub const BOARD_LENGTH: i32 = 4000;
/// How far past the road's edge (its sidewalk's, where it has one) the bar goes on where no wall
/// meets it, in metres.
pub const PAST_THE_EDGE: f64 = 0.3;
/// How far past the road's edge a wall line may stand for the bar to go on to it, in metres: past the
/// verge and the first stretch of ground a wall along a road stands on.
pub const WALL_REACH: f64 = 10.0;
/// The object kind of the game's traffic cone.
pub const CONE: u32 = 67;
/// How far in front of the block the cones stand, and how far apart, in metres (Cringle's).
const CONES_BEFORE: f64 = 4.0;
const CONE_SPACING: f64 = 2.8;
/// How far in from the road's edge the outer cones stand, in metres.
const CONES_IN: f64 = 0.6;
/// The step the barrier's place is looked for along the road with, in metres.
const STEP: f64 = 0.25;
/// How near an end of the road a junction's zone reaches for it to be that end's, in metres.
const AT_END: f64 = 0.5;

/// Why a closed end on the main road is refused.
pub const ON_MAIN_ROAD: &str =
    "the main road cannot be closed to cars: the route and the rivals run along it";

/// A road's end closed to cars: how far from the edge of the road met the barrier stands (none is
/// `DEFAULT_FROM_EDGE`), in millimetres, and whether traffic cones stand in front of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Closed {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_edge: Option<i32>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub cones: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl Closed {
    /// The distance from the met road's edge, in metres.
    pub fn from_edge_metres(&self) -> f64 {
        f64::from(self.from_edge.unwrap_or(DEFAULT_FROM_EDGE)) / MM
    }
}

/// Why `line`'s closed ends cannot be made, if they cannot: only a secondary road's end that is
/// attached to another road may be closed.
pub fn problem(line: &Line, road: &Road) -> Option<String> {
    let ends = closed_ends(line);
    if ends.is_empty() {
        return None;
    }
    if road.main {
        return Some(format!("{}: {ON_MAIN_ROAD}", line.label()));
    }
    for k in ends {
        let p = &line.points[k];
        if p.attach.is_none() {
            return Some(format!(
                "{}: its {} point is closed to cars but does not end on another road",
                line.label(),
                end_name(line, k)
            ));
        }
        if let Some(d) = p.closed.and_then(|c| c.from_edge)
            && !FROM_EDGES.contains(&d)
        {
            return Some(format!(
                "{}: a barrier stands {} to {} m from the road it meets",
                line.label(),
                FROM_EDGES.start() / 1000,
                FROM_EDGES.end() / 1000
            ));
        }
    }
    None
}

/// Whether point `k` of road line `line` offers the switch "Closed to cars": an end that meets
/// another road, or one closed already (so that it can be opened again).
pub fn offered(line: &Line, k: usize) -> bool {
    let end = k == 0 || k + 1 == line.points.len();
    line.points
        .get(k)
        .is_some_and(|p| end && (p.attach.is_some() || p.closed.is_some()))
}

/// Point `k` of road line `line` closed to cars as `closed` says (`None` opens it). Refused, with
/// nothing changed, on the main road.
pub fn set(line: &mut Line, k: usize, closed: Option<Closed>) -> Result<(), EditError> {
    if closed.is_some() && matches!(line.spec, Spec::Road(r) if r.main) {
        return Err(EditError::new(ON_MAIN_ROAD));
    }
    let Some(point) = line.points.get_mut(k) else {
        return Err(EditError::new("the line has no such point"));
    };
    point.closed = closed;
    Ok(())
}

/// The ends of `line` (point numbers) that are closed to cars.
pub fn closed_ends(line: &Line) -> Vec<usize> {
    let last = line.points.len().saturating_sub(1);
    let mut out = Vec::new();
    for k in [0, last] {
        if line.points.get(k).is_some_and(|p| p.closed.is_some()) && !out.contains(&k) {
            out.push(k);
        }
    }
    out
}

fn end_name(line: &Line, k: usize) -> &'static str {
    if k == 0 && line.points.len() > 1 {
        "first"
    } else {
        "last"
    }
}

/// A barrier worked out on the plan, in metres: the bar's two ends across the road (walked so that
/// the junction is on the right: the board's front faces it), the way along the road it stands at,
/// how far along it the board's middle stands (over the road's middle), the cones' places, where it
/// stands and what is told.
#[derive(Clone, Debug, PartialEq)]
pub struct Barrier {
    pub ends: [[f64; 2]; 2],
    pub way: f64,
    pub board_at: f64,
    pub cones: Vec<[f64; 2]>,
    /// How far the barrier's line stands beyond the met road's built width, in metres.
    pub from_edge: f64,
    /// The wall lines the bar's ends go on to (their labels).
    pub met: Vec<String>,
    pub notes: Vec<String>,
}

/// A wall line's way on the plan, as the faces a bar may meet: each run of its posts as the wall is
/// built (metres, `lines::wall_ways`), and how far to the left of its way (as walked) each of its
/// upright faces stands, in metres: one for a thin wall, a block's two sides for a thick one.
#[derive(Clone, Debug, PartialEq)]
pub struct WallPath {
    pub label: String,
    pub runs: Vec<Vec<[f64; 2]>>,
    pub faces: Vec<f64>,
}

impl WallPath {
    /// The way of wall line `line` (`wall` its settings) along `runs`, its posts as it is built.
    pub fn of(line: &Line, wall: &Wall, runs: Vec<Vec<[f64; 2]>>) -> Self {
        let t = f64::from(wall.thickness) / MM;
        let faces = if wall.thickness <= 0 {
            vec![0.0]
        } else {
            match wall.stands {
                super::thick_wall::Stands::Centred => vec![-t / 2.0, t / 2.0],
                super::thick_wall::Stands::Left => vec![0.0, t],
                super::thick_wall::Stands::Right => vec![-t, 0.0],
            }
        };
        Self {
            label: line.label(),
            runs,
            faces,
        }
    }

    /// How far from `from` along the unit way `out` the ray first meets one of the wall's faces,
    /// within `reach` metres.
    fn meets(&self, from: [f64; 2], out: [f64; 2], reach: f64) -> Option<f64> {
        let mut best: Option<f64> = None;
        for run in &self.runs {
            for pair in run.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let d = [b[0] - a[0], b[1] - a[1]];
                let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
                if len <= 0.0 {
                    continue;
                }
                // Left of the way walked: (-d1, d0).
                let left = [-d[1] / len, d[0] / len];
                for &off in &self.faces {
                    let (p, q) = (add(a, left, off), add(b, left, off));
                    if let Some(t) = ray_meets(from, out, p, q)
                        && t <= reach
                        && best.is_none_or(|b| t < b)
                    {
                        best = Some(t);
                    }
                }
            }
        }
        best
    }
}

fn add(a: [f64; 2], b: [f64; 2], t: f64) -> [f64; 2] {
    [a[0] + b[0] * t, a[1] + b[1] * t]
}

/// How far along the ray from `from` the way `out` (a unit) the segment `p`..`q` is met, if it is
/// (at 0 or beyond).
fn ray_meets(from: [f64; 2], out: [f64; 2], p: [f64; 2], q: [f64; 2]) -> Option<f64> {
    let e = [q[0] - p[0], q[1] - p[1]];
    let den = out[0] * e[1] - out[1] * e[0];
    if den.abs() < 1.0e-12 {
        return None;
    }
    let w = [p[0] - from[0], p[1] - from[1]];
    let t = (w[0] * e[1] - w[1] * e[0]) / den;
    let u = (w[0] * out[1] - w[1] * out[0]) / den;
    (t >= 0.0 && (0.0..=1.0).contains(&u)).then_some(t)
}

/// The barrier of `road` closed at its last end (`at_last`) or its first, where it meets `met`:
/// across the road at `closed`'s distance beyond the met road's built width (measured along the
/// road's middle), but never nearer than the junction's own pieces reach on this road. Each end of
/// the bar goes on from the road's edge (its sidewalk's) to the nearest face of a wall of `walls`
/// within `WALL_REACH`, and stops at it; where none stands there, `PAST_THE_EDGE` past the edge. A
/// bar shorter than the board is made as long as the board at its free ends. `kerb` is the radius
/// of the kerbs at the road's mouth, in metres. Refused when the road is too short to hold it there.
pub fn barrier(
    road: &TieRoad,
    met: &TieRoad,
    at_last: bool,
    closed: &Closed,
    kerb: f64,
    walls: &[WallPath],
    cuts: &dyn Fn(f64) -> Vec<f64>,
) -> Result<Barrier, EditError> {
    let length = road.length();
    // A way `d` metres in from the end.
    let way = |d: f64| if at_last { length - d } else { d };
    let beyond = |d: f64| met.nearest_built(road.centre(way(d))).2;
    let wanted = closed.from_edge_metres();
    let mut notes = Vec::new();
    // In from the end until the middle is as far beyond the met road as asked.
    let mut d = 0.0;
    while beyond(d) < wanted {
        d += STEP;
        if d >= length {
            return Err(EditError::new(format!(
                "the road is too short to close {wanted:.1} m from the road it meets"
            )));
        }
    }
    // Refined between the last two steps.
    let (mut lo, mut hi) = ((d - STEP).max(0.0), d);
    for _ in 0..30 {
        let mid = (lo + hi) / 2.0;
        if beyond(mid) < wanted {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    d = hi;
    // Not in the junction: beyond the zone this end's junction lays its pieces in on this road,
    // and beyond the kerbs that round the junction's corners, with half the block.
    let reach = f64::from(BLOCK_THICKNESS) / MM / 2.0;
    let zone = road
        .cut_zones()
        .into_iter()
        .filter(|z| z.2)
        .filter_map(|(from, to, _)| {
            if at_last {
                (to >= length - AT_END).then_some(length - from)
            } else {
                (from <= AT_END).then_some(to)
            }
        })
        .fold(0.0f64, f64::max);
    let mut least = zone + reach;
    // The kerbs: the middle as far beyond the met road as their radius, and half the block.
    while least < length && beyond(least) < kerb + reach {
        least += STEP;
    }
    if least >= length {
        return Err(EditError::new(
            "the road is too short to close beyond its junction".to_owned(),
        ));
    }
    if d < least {
        notes.push(format!(
            "the barrier stands {:.1} m from the road it meets: nearer, it would stand in the junction",
            beyond(least)
        ));
        d = least;
    }
    // The bar's face towards the junction stands on the cut across the road nearest that place
    // (not in the junction), so that the car meets the bar at an edge the road's faces already
    // have (`lay`): nothing of the road is cut for it.
    let front = |d: f64| d - reach;
    let in_from_end = |w: f64| if at_last { length - w } else { w };
    let Some(cut) = cuts(way(d))
        .into_iter()
        .map(in_from_end)
        .filter(|&c| c >= front(least) - 1.0e-6 && c + 2.0 * reach < length)
        .min_by(|a, b| (a - front(d)).abs().total_cmp(&(b - front(d)).abs()))
    else {
        return Err(EditError::new(
            "the road has no cut right across it near the barrier's place for the bar to stand on"
                .to_owned(),
        ));
    };
    d = cut + reach;
    let s = way(d);
    let centre = road.centre(s);
    let along = road.direction(s);
    // Towards the junction.
    let to_junction = if at_last {
        along
    } else {
        [-along[0], -along[1]]
    };
    // Each end: from the road's edge out, to a wall's face or just past the edge. The free ends are
    // told apart for a bar shorter than the board.
    let end_of = |side: RoadSide| -> ([f64; 2], bool, Vec<String>) {
        let edge = road.place(side, s, 0.0);
        let out = unit([edge[0] - centre[0], edge[1] - centre[1]]);
        // Along the bar's middle and its two long edges: where the wall runs at a slant or bends
        // there, the bar goes on until neither of its corners falls short of the wall's face.
        let mut reached: Option<f64> = None;
        let mut labels = Vec::new();
        for off in [-reach, 0.0, reach] {
            let from = add(edge, [-out[1], out[0]], off);
            let nearest = walls
                .iter()
                .filter_map(|w| w.meets(from, out, WALL_REACH).map(|t| (t, &w.label)))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((t, label)) = nearest {
                reached = Some(reached.map_or(t, |r: f64| r.max(t)));
                labels.push(label.clone());
            }
        }
        match reached {
            Some(t) => (add(edge, out, t), false, labels),
            None => (add(edge, out, PAST_THE_EDGE), true, labels),
        }
    };
    let (mut left, left_free, left_walls) = end_of(RoadSide::Left);
    let (mut right, right_free, right_walls) = end_of(RoadSide::Right);
    // Both ends may go on to one wall line (one tied along both sides of the road).
    let mut met: Vec<String> = Vec::new();
    for label in left_walls.into_iter().chain(right_walls) {
        if !met.contains(&label) {
            met.push(label);
        }
    }
    for wall in &met {
        notes.push(format!("the barrier goes on to {wall}"));
    }
    // A bar at least as long as the board, made longer at its free ends.
    let across = unit([right[0] - left[0], right[1] - left[1]]);
    let span = dist(left, right);
    let board = f64::from(BOARD_LENGTH) / MM;
    if span < board {
        let short = board - span;
        match (left_free, right_free) {
            (true, true) => {
                left = add(left, across, -short / 2.0);
                right = add(right, across, short / 2.0);
            }
            (true, false) => left = add(left, across, -short),
            (false, true) => right = add(right, across, short),
            (false, false) => {}
        }
    }
    // Walked so that the junction is on its right: (w1, -w0) points at it.
    let (start, finish) = if across[1] * to_junction[0] - across[0] * to_junction[1] > 0.0 {
        (left, right)
    } else {
        (right, left)
    };
    let board_at = dist(start, centre);
    // The cones: a row across the road's surface in front of the block.
    let mut cones = Vec::new();
    if closed.cones {
        let half = road.half_width(s) - CONES_IN;
        let count = ((2.0 * half / CONE_SPACING).floor() as usize + 1).max(2);
        let front = add(centre, to_junction, CONES_BEFORE);
        for n in 0..count {
            let t = -half + 2.0 * half * n as f64 / (count - 1) as f64;
            cones.push(add(front, across, t));
        }
    }
    Ok(Barrier {
        ends: [start, finish],
        way: s,
        board_at,
        cones,
        from_edge: beyond(d),
        met,
        notes,
    })
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
}

fn unit(v: [f64; 2]) -> [f64; 2] {
    let l = (v[0] * v[0] + v[1] * v[1]).sqrt();
    if l > 0.0 {
        [v[0] / l, v[1] / l]
    } else {
        [0.0, 0.0]
    }
}

/// What a closed road's barrier is made of on a stage: the wall (the look "Road closed" with the
/// stage's textures), the record of a cone with its slot in the stage's table (none when no barrier
/// asks for cones), and the stage's wall lines, which the bar's ends go on to.
#[derive(Clone, Debug, PartialEq)]
pub struct ClosedKit {
    pub wall: Wall,
    pub cone: Option<super::image::FaceBytes>,
    pub walls: Vec<Line>,
}

/// Whether any of `roads` has a closed end.
pub fn any_closed<'a>(roads: impl IntoIterator<Item = &'a Line>) -> bool {
    roads.into_iter().any(|l| !closed_ends(l).is_empty())
}

/// Whether any closed end of `roads` asks for cones.
pub fn wants_cones<'a>(roads: impl IntoIterator<Item = &'a Line>) -> bool {
    roads.into_iter().any(|l| {
        closed_ends(l)
            .iter()
            .any(|&k| l.points[k].closed.is_some_and(|c| c.cones))
    })
}

/// The barriers of the closed ends of `roads` laid on `built` (the stage the roads built): each a
/// bar of `kit`'s look across its road (`barrier`, `lay`), its ends on the walls of `kit` as they are
/// built on this stage, with its cones. The car meets the bar at the road's own edges under its front
/// (they get the wall bits); no face is cut. What is to be told. Refused with the road named.
pub fn place(
    built: &mut Built,
    roads: &[(&Line, Road)],
    told: &[PlaceOverride],
    kit: &ClosedKit,
) -> Result<Vec<String>, EditError> {
    if !any_closed(roads.iter().map(|r| r.0)) {
        return Ok(Vec::new());
    }
    for (line, road) in roads {
        if let Some(why) = problem(line, road) {
            return Err(EditError::new(why));
        }
    }
    let worked = super::road_line::tie_roads(roads, told)?;
    let mut told_back = Vec::new();
    let walls = wall_paths(&kit.walls, roads, &worked, &built.image, &mut told_back);
    for (k, (line, _)) in roads.iter().enumerate() {
        for end in closed_ends(line) {
            let point = &line.points[end];
            let (Some(attach), Some(closed)) = (point.attach, point.closed) else {
                continue;
            };
            let name = format!(
                "{}'s barrier at its {} point",
                line.label(),
                end_name(line, end)
            );
            let Some(m) = roads.iter().position(|(l, _)| l.id == attach.road) else {
                return Err(EditError::new(format!(
                    "{name}: the road it ends on is not laid"
                )));
            };
            let at_last = end + 1 == line.points.len() && line.points.len() > 1;
            let kerb = f64::from(
                point
                    .corner
                    .unwrap_or(super::road_line::DEFAULT_KERB_RADIUS),
            ) / MM;
            let road = &worked[k];
            let image = &built.image;
            let users = image.point_users();
            let cuts = |at: f64| cuts_near(road, image, &users, at);
            let barrier = barrier(road, &worked[m], at_last, &closed, kerb, &walls, &cuts)
                .map_err(|e| EditError::new(format!("{name}: {}", e.0)))?;
            told_back.extend(barrier.notes.iter().map(|n| format!("{name}: {n}")));
            lay(built, road, &barrier, kit, line.id, &name)?;
        }
    }
    Ok(told_back)
}

/// How far apart, in metres, the places a bar may stand at are tried for the walls it may meet.
const MAY_STAND_STEP: f64 = 1.0;

/// The closed roads among `roads` (each road line as last applied, with its road worked out) whose
/// barrier may end at the wall `wall` as it is built now (`wall_path`): one of the bar's ends would go
/// on to it with the bar standing anywhere within `CUTS_AROUND` of where it is asked (it stands on the
/// road's nearest cut across it). A barrier is laid with its road, so such a road is to be applied
/// again for its bar to fit the wall. Their labels. A road whose barrier cannot be worked out is
/// passed over: its own Apply refuses it with the reason.
pub fn barriers_meeting(wall: &WallPath, roads: &[(&Line, &TieRoad)]) -> Vec<String> {
    let label = wall.label.clone();
    let walls = std::slice::from_ref(wall);
    let steps = (CUTS_AROUND / MAY_STAND_STEP).round() as i32;
    let mut out = Vec::new();
    for (line, road) in roads {
        let meets = closed_ends(line).into_iter().any(|end| {
            let point = &line.points[end];
            let (Some(attach), Some(closed)) = (point.attach, point.closed) else {
                return false;
            };
            let Some((_, met)) = roads.iter().find(|(l, _)| l.id == attach.road) else {
                return false;
            };
            let at_last = end + 1 == line.points.len() && line.points.len() > 1;
            let kerb = f64::from(
                point
                    .corner
                    .unwrap_or(super::road_line::DEFAULT_KERB_RADIUS),
            ) / MM;
            (-steps..=steps).any(|k| {
                let off = f64::from(k) * MAY_STAND_STEP;
                barrier(road, met, at_last, &closed, kerb, walls, &|w| vec![w + off])
                    .is_ok_and(|b| b.met.contains(&label))
            })
        });
        if meets {
            out.push(line.label());
        }
    }
    out
}

/// The way of wall line `line` as it is built on `image` (`cuttable` the faces it may cut, as its
/// build is given them), the faces a bar may meet: a line tied to a road (`road_of` gives a road
/// line's worked road) laid along the road as it is now, round the corners of its mates among `lines`
/// (`lines_tie::retie`); a line that snaps taken to the ground's corners. None for a line that is not
/// a wall, or tied to a road not given; refused where the wall cannot be laid now (its tie cannot be
/// made, or it cannot follow the ground).
pub fn wall_path<'a>(
    line: &Line,
    lines: &[Line],
    road_of: impl Fn(u32) -> Option<&'a TieRoad>,
    image: &CourseImage,
    cuttable: &dyn Fn(u32) -> bool,
) -> Result<Option<WallPath>, EditError> {
    let Spec::Wall(wall) = line.spec else {
        return Ok(None);
    };
    let laid = match &line.tie {
        None => line.clone(),
        Some(tie) => {
            let Some(road) = road_of(tie.road) else {
                return Ok(None);
            };
            let mates = super::lines_tie::mates(lines, line);
            let tied = super::lines_tie::retie(tie, road, &line.label(), &mates)?;
            Line {
                points: tied.points,
                ..line.clone()
            }
        }
    };
    let ways = lines::wall_ways(&laid, &wall, image, cuttable)?;
    Ok(Some(WallPath::of(line, &wall, ways)))
}

/// The ways of the wall lines of `walls` as they are built on `image` with `roads` (`worked`, their
/// ways; `wall_path`). A wall that cannot be laid now is passed over (its own Apply refuses it), and
/// told.
fn wall_paths(
    walls: &[Line],
    roads: &[(&Line, Road)],
    worked: &[TieRoad],
    image: &CourseImage,
    told: &mut Vec<String>,
) -> Vec<WallPath> {
    let road_of = |id: u32| {
        roads
            .iter()
            .position(|(l, _)| l.id == id)
            .map(|k| &worked[k])
    };
    // The stage is new: each drawn face of it but the tops of blocks may be cut by a wall built on
    // it again (`line_tool::cuttable`).
    let tops = lines::block_tops(image);
    let cuttable = |f: u32| !tops.contains(&f) && image.faces.get(f as usize).is_some_and(is_drawn);
    // A wall attached to a tied one's end goes with it as the tie lays it on the roads as they are now.
    let mut laid = walls.to_vec();
    if wall_attach::any(walls) {
        for line in &mut laid {
            let Some((tie, road)) = line.tie.and_then(|tie| Some((tie, road_of(tie.road)?))) else {
                continue;
            };
            // (One that cannot be laid is told of below.)
            let mates = super::lines_tie::mates(walls, line);
            if let Ok(tied) = super::lines_tie::retie(&tie, road, &line.label(), &mates) {
                line.points = tied.points;
            }
        }
        wall_attach::follow_gaps(walls, &mut laid);
        wall_attach::resolve(&mut laid, &|l, k| {
            wall_attach::laid_place(l, k, image, &cuttable)
        });
    }
    let mut out = Vec::new();
    for line in &laid {
        match wall_path(line, walls, road_of, image, &cuttable) {
            Ok(Some(path)) => out.push(path),
            Ok(None) => {}
            Err(why) => told.push(format!(
                "no barrier goes on to {}: it cannot be laid ({})",
                line.label(),
                why.0
            )),
        }
    }
    out
}

/// How far, in metres, around the way a barrier is asked at the road's cuts across it are looked for.
const CUTS_AROUND: f64 = 25.0;
/// How near, in metres, a corner of the ground is to the road's edge for it to be on the road.
const ON_THE_ROAD: f64 = 0.02;
/// Corners whose ways along the road are this near, in metres, are on one cut across it.
const ONE_CUT: f64 = 0.05;
/// How much, in metres, of the road's width a cut's edges may leave out and still stop a car.
const CUT_GAP: f64 = 0.02;
/// How far in from the road's surface edge, in metres, its height is taken for the bar's lean.
const SURFACE_IN: f64 = 0.1;

/// The ways along `road`, within `CUTS_AROUND` of the way `at`, where the ground faces of `image`
/// have edges right across it, from edge to edge (what a car can be stopped at without cutting a
/// face: `lines_snap`), ascending.
fn cuts_near(road: &TieRoad, image: &CourseImage, users: &PointUsers, at: f64) -> Vec<f64> {
    let middle = road.centre(at);
    let mut seen = HashSet::new();
    let mut ways: Vec<f64> = Vec::new();
    for face in &image.faces {
        if !lines_snap::is_ground(image, face) {
            continue;
        }
        for p in image.corner_numbers(face) {
            if !seen.insert(p) {
                continue;
            }
            let place = lines_snap::place(image, p);
            if dist(place, middle) > CUTS_AROUND {
                continue;
            }
            let (way, _, beyond) = road.nearest(place);
            if beyond <= ON_THE_ROAD {
                ways.push(way);
            }
        }
    }
    ways.sort_by(f64::total_cmp);
    let mut cuts: Vec<Vec<f64>> = Vec::new();
    for way in ways {
        match cuts.last_mut() {
            Some(cut) if way - cut[cut.len() - 1] < ONE_CUT => cut.push(way),
            _ => cuts.push(vec![way]),
        }
    }
    cuts.iter()
        .map(|cut| cut.iter().sum::<f64>() / cut.len() as f64)
        .filter(|&way| {
            let across = [
                road.place(RoadSide::Left, way, 0.0),
                road.place(RoadSide::Right, way, 0.0),
            ];
            let edges = lines_snap::snap(&across, image, users, &|_| true).edges;
            let covered: f64 = edges.iter().map(|e| dist(e.from, e.to)).sum();
            covered >= dist(across[0], across[1]) - CUT_GAP
        })
        .collect()
}

/// The heights of a bar's feet at `ends` across `road` at the way `s`: on the straight line the
/// road's surface leans along across it there (its heights just in from its two edges), so the bar
/// stands its own height over the road and leans as the road does.
fn feet(
    road: &TieRoad,
    s: f64,
    ends: [[f64; 2]; 2],
    ground: &Ground,
) -> Result<[f64; 2], EditError> {
    let centre = road.centre(s);
    let left = road.place(RoadSide::Left, s, 0.0);
    let across = unit([left[0] - centre[0], left[1] - centre[1]]);
    let half = road.half_width(s);
    let inner = (half - SURFACE_IN).max(half / 2.0);
    let height = |offset: f64| -> Result<f64, EditError> {
        let at = add(centre, across, offset);
        ground.at(at[0], at[1]).map(|g| g.0).ok_or_else(|| {
            EditError::new(format!(
                "no road under the barrier at {:.2}, {:.2}",
                at[0], at[1]
            ))
        })
    };
    let (high, low) = (height(inner)?, height(-inner)?);
    let lean = (high - low) / (2.0 * inner);
    let middle = (high + low) / 2.0;
    let offset = |p: [f64; 2]| (p[0] - centre[0]) * across[0] + (p[1] - centre[1]) * across[1];
    Ok(ends.map(|p| middle + lean * offset(p)))
}

/// `barrier` built as a wall of `kit` with its board over the road's middle and laid on `built`
/// across `road`, with its cones. The bar is not solid: its face towards the junction stands on a cut
/// across the road (`cuts_near`), and the ground faces on the two sides of that cut's edges get the
/// wall bits, so a car meets the bar there and no face is cut or laid again. Refused, with the
/// barrier named, when the bar cannot be built or cones are asked for and `kit` has none.
fn lay(
    built: &mut Built,
    road: &TieRoad,
    barrier: &Barrier,
    kit: &ClosedKit,
    id: u32,
    name: &str,
) -> Result<(), EditError> {
    let named = |e: EditError| EditError::new(format!("{name}: {}", e.0));
    let ground = drawn_ground(&built.image);
    let feet = feet(road, barrier.way, barrier.ends, &ground).map_err(named)?;
    // The bar's face towards the junction: the junction is on the right of the way the bar runs.
    let [start, finish] = barrier.ends;
    let along = unit([finish[0] - start[0], finish[1] - start[1]]);
    let right = [along[1], -along[0]];
    let half = f64::from(BLOCK_THICKNESS) / MM / 2.0;
    let front = [add(start, right, half), add(finish, right, half)];
    let users = built.image.point_users();
    let snapped = lines_snap::snap(&front, &built.image, &users, &|_| true);
    for (face, bits) in snapped.bits() {
        let bytes = &mut built.image.faces[face as usize];
        let mut look = Look::of(bytes);
        look.switches |= bits;
        look.put(bytes);
    }
    // The barrier stands where it is worked out: it never goes to the ground's corners.
    let wall = Wall {
        snap: false,
        solid: false,
        board: kit.wall.board.map(|b| WallBoard {
            at: Some((barrier.board_at * MM).round() as i32),
            ..b
        }),
        ..kit.wall
    };
    lay_piece(built, &barrier.ends, feet, wall, id, name)?;
    if barrier.cones.is_empty() {
        return Ok(());
    }
    let Some(record) = kit.cone else {
        return Err(EditError::new(format!(
            "{name}: cones are asked for but the stage has no cone to stand"
        )));
    };
    let ground = drawn_ground(&built.image);
    let mut cones = Vec::new();
    for at in &barrier.cones {
        let Some((height, face)) = ground.at(at[0], at[1]) else {
            return Err(EditError::new(format!(
                "{name}: a cone has no ground under it at ({:.1}, {:.1})",
                at[0], at[1]
            )));
        };
        cones.push(([fixed(at[0]), fixed(height), fixed(at[1])], face));
    }
    let image = &mut built.image;
    for (point, face) in cones {
        let mut record = record;
        record[4..8].copy_from_slice(&(image.points.len() as u32).to_le_bytes());
        record[OBJECT_YAW] = 0;
        record[OBJECT_GROUND..OBJECT_GROUND + 4].copy_from_slice(&face.to_le_bytes());
        image.points.push(point);
        image.faces.push(record);
    }
    Ok(())
}

/// The ground of `image` a barrier stands on: all its drawn faces.
fn drawn_ground(image: &CourseImage) -> Ground {
    Ground::new(image, |f| {
        image
            .faces
            .get(f as usize)
            .is_some_and(super::image::is_drawn)
    })
}

/// A barrier's bar, a wall `wall` from `ends[0]` to `ends[1]` (metres) with its feet at the heights
/// `feet`, built on `built` and laid on it.
fn lay_piece(
    built: &mut Built,
    ends: &[[f64; 2]; 2],
    feet: [f64; 2],
    wall: Wall,
    id: u32,
    name: &str,
) -> Result<(), EditError> {
    let mut line = Line::new(id, Spec::Wall(wall));
    line.points = ends
        .iter()
        .zip(feet)
        .map(|(p, foot)| LinePoint {
            smooth: false,
            height: Some((foot * MM).round() as i32),
            ..LinePoint::new((p[0] * MM).round() as i32, (p[1] * MM).round() as i32)
        })
        .collect();
    let image = &built.image;
    let ground = drawn_ground(image);
    let named: HashSet<u32> = image
        .faces
        .iter()
        .filter(|b| b[0] == MARKER)
        .map(|b| dword(b, OBJECT_GROUND))
        .collect();
    let all = |f: u32| {
        image
            .faces
            .get(f as usize)
            .is_some_and(super::image::is_drawn)
    };
    let wall_name = line.label();
    let made = lines::build_wall(&line, &wall, &ground, image, &all, &named).map_err(|e| {
        EditError::new(format!(
            "{name}: {}",
            e.0.strip_prefix(&format!("{wall_name}: ")).unwrap_or(&e.0)
        ))
    })?;
    splice(built, made);
    Ok(())
}

fn fixed(metres: f64) -> i32 {
    (metres * f64::from(UNIT)).round() as i32
}

/// What a wall built on `built`'s course made, laid on it: its points and faces added, the faces it
/// cut taken away (the course's links and the faces' bands follow their new numbers).
fn splice(built: &mut Built, made: Made) {
    let image: &mut CourseImage = &mut built.image;
    image.points.extend_from_slice(&made.points);
    image
        .faces
        .extend(made.faces.iter().map(AddedFace::to_bytes));
    if made.replaces.is_empty() {
        return;
    }
    let gone: HashSet<u32> = made.replaces.iter().copied().collect();
    let map = image.retain_faces(|n, _| !gone.contains(&(n as u32)));
    built.bands = std::mem::take(&mut built.bands)
        .into_iter()
        .enumerate()
        .filter(|(n, _)| map.get(*n).is_some_and(Option::is_some))
        .map(|(_, b)| b)
        .collect();
}
