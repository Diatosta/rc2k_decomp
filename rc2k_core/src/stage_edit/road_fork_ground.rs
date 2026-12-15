//! The ground beside the roads of forks, lowered or lifted onto the one surface the roads make
//! (`surface`): a fork is laid by claims, which cut the host's ground away under the side road's
//! verge and keep for the pieces the height the host's own bank gave them, a step beside the verge
//! when the host is far from the stage's flat ground. The corners that only ground faces use are
//! put on the surface's ground instead, which hangs from every road's edge near it.

use super::EditError;
use super::gaps;
use super::image::{CourseImage, is_drawn};
use super::image::{Point, UNIT};
use super::new_stage::HEIGHT;
use super::road_junction::{Fork, HubPlan, Resolved, warned};
use super::road_line::{Band, Prep, V2, fixed_point};
use super::road_rivals::Footprint;
use super::surface::{DEFAULT_BLEND, Section, Surface, SurfaceRoad};
use super::trouble::Warning;
use std::collections::{HashMap, HashSet};

/// Two cuts of a road this close along it are one place of its middle, in metres.
const SAME_CUT: f64 = 0.01;

/// A corner of a face this close to the edge of a face is on it, in metres.
const ON_EDGE: f64 = 0.02;
/// The side of a square of the index of edges, in metres.
const SQUARE: f64 = 8.0;
/// How many times the corners that lie on edges are worked out again, for those that lie on the
/// edge of a face whose own corner lies on an edge.
const PASSES: usize = 4;

/// An edge of a face: its two corners.
type Edge = [u32; 2];

/// The squares of the index (`SQUARE` metres on a side) each edge of the faces passes.
fn edges_by_square(points: &[Point], faces: &[[u32; 4]]) -> HashMap<(i32, i32), Vec<Edge>> {
    let mut squares: HashMap<(i32, i32), Vec<Edge>> = HashMap::new();
    for corners in faces {
        // (A quad's corners run 0, 1, 3, 2 round its outline; a triangle repeats its last.)
        let ring = [corners[0], corners[1], corners[3], corners[2]];
        for k in 0..4 {
            let (a, b) = (ring[k], ring[(k + 1) % 4]);
            if a == b {
                continue;
            }
            let (pa, pb) = (plan(points[a as usize]), plan(points[b as usize]));
            for x in square(pa[0].min(pb[0]))..=square(pa[0].max(pb[0])) {
                for z in square(pa[1].min(pb[1]))..=square(pa[1].max(pb[1])) {
                    squares.entry((x, z)).or_default().push([a, b]);
                }
            }
        }
    }
    squares
}

fn square(v: f64) -> i32 {
    (v / SQUARE).floor() as i32
}

/// The place of a point on the plan, in metres.
fn plan(p: Point) -> [f64; 2] {
    let unit = f64::from(UNIT);
    [f64::from(p[0]) / unit, f64::from(p[2]) / unit]
}

/// The edge `id` lies on (not at an end of it) and how far along it, if it lies on one.
fn edge_under(
    squares: &HashMap<(i32, i32), Vec<Edge>>,
    points: &[Point],
    id: u32,
) -> Option<(Edge, f64)> {
    let p = plan(points[id as usize]);
    squares
        .get(&(square(p[0]), square(p[1])))?
        .iter()
        .find_map(|&[a, b]| {
            if a == id || b == id {
                return None;
            }
            let (pa, pb) = (plan(points[a as usize]), plan(points[b as usize]));
            let d = [pb[0] - pa[0], pb[1] - pa[1]];
            let length2 = d[0] * d[0] + d[1] * d[1];
            if length2 == 0.0 {
                return None;
            }
            let t = ((p[0] - pa[0]) * d[0] + (p[1] - pa[1]) * d[1]) / length2;
            let q = [pa[0] + d[0] * t - p[0], pa[1] + d[1] * t - p[1]];
            ((0.0..=1.0).contains(&t) && q[0] * q[0] + q[1] * q[1] <= ON_EDGE * ON_EDGE)
                .then_some(([a, b], t))
        })
}

/// The surface of the roads the forks are between (the road numbers are the roads', in order).
fn surface_of(roads: &[usize], preps: &[Prep], feet: &[Footprint]) -> Result<Surface, EditError> {
    let made = roads
        .iter()
        .map(|&k| {
            let foot = &feet[k];
            let mut centre = Vec::new();
            let mut sections: Vec<(f64, Section)> = Vec::new();
            let mut last = f64::NEG_INFINITY;
            // The surface counts the ways from the first place of the middle: it begins at the
            // road's start (the main road's cuts begin before it, with its run-up).
            let start = foot.along.partition_point(|&w| w < -SAME_CUT);
            if foot.along.get(start).is_some_and(|&w| w > SAME_CUT) {
                centre.push(preps[k].centre.at(0.0));
                sections.push((
                    0.0,
                    Section::of(
                        &foot.cross[start],
                        foot.inner[start],
                        foot.cross[start].ground,
                    ),
                ));
                last = 0.0;
            }
            for i in start..foot.along.len() {
                if foot.along[i] - last < SAME_CUT {
                    continue;
                }
                last = foot.along[i];
                centre.push(foot.places[i]);
                sections.push((
                    foot.along[i],
                    Section::of(&foot.cross[i], foot.inner[i], foot.cross[i].ground),
                ));
            }
            SurfaceRoad {
                centre,
                profile: preps[k].profile.clone(),
                flat: f64::from(HEIGHT),
                sections,
                blend: DEFAULT_BLEND,
            }
        })
        .collect();
    Surface::new(made)
}

/// Puts the corners that only ground faces have, near a road of a fork or a hub, on the surface of
/// the roads that the forks and hubs are between: the ground between two roads that meet is one
/// bank, not two that each climb to the flat ground and make a ridge between them.
pub(super) fn lay_on_surface(
    resolved: &mut Resolved,
    forks: &[Fork],
    hubs: &[HubPlan],
    preps: &[Prep],
    feet: &[Footprint],
) -> Result<(), EditError> {
    #[cfg(test)]
    let hubs: &[HubPlan] = if tests::NO_HUBS.with(std::cell::Cell::get) {
        &[]
    } else {
        hubs
    };
    let fork_roads: HashSet<usize> = forks.iter().flat_map(|f| [f.host, f.arm]).collect();
    let mut roads: Vec<usize> = fork_roads
        .iter()
        .copied()
        .chain(
            hubs.iter()
                .flat_map(|h| h.refs.iter().map(|&(road, _)| road)),
        )
        .collect();
    if roads.is_empty() {
        return Ok(());
    }
    roads.sort_unstable();
    roads.dedup();
    let surface = surface_of(&roads, preps, feet)?;
    let hard: HashSet<u32> = resolved
        .faces
        .iter()
        .filter(|f| f.band != Band::Ground)
        .flat_map(|f| f.corners)
        .collect();
    // The ground the surface is laid under: all of a fork's roads' (the claims cut it everywhere
    // near), and at a hub the ground within its reach (the roads' own strips go on as their
    // cross-sections made them beyond: the surface knows one height at a place, so under a bridge
    // or beside a road that passes over another it would be wrong).
    let reaches: Vec<(V2, f64)> = hubs
        .iter()
        .map(|h| {
            let far = h.hub.zones.iter().map(|z| z.far).fold(0.0, f64::max);
            (h.hub.centre, far + HUB_GROUND_REACH)
        })
        .collect();
    // How much of the surface a corner takes: all of it near a hub, easing to none over
    // `HUB_GROUND_EASE` metres at the edge of the reach, so that two corners a hair apart on either
    // side of it do not stand at different heights (a crack).
    let share = |id: u32| {
        let at = plan(resolved.points[id as usize]);
        reaches
            .iter()
            .map(|&(c, reach)| {
                let d = ((at[0] - c[0]).powi(2) + (at[1] - c[1]).powi(2)).sqrt();
                ease((reach - d) / HUB_GROUND_EASE)
            })
            .fold(0.0, f64::max)
    };
    let mut shares: HashMap<u32, f64> = HashMap::new();
    let mut of_forks: HashSet<u32> = HashSet::new();
    for (face, source) in resolved.faces.iter().zip(&resolved.sources) {
        if face.band != Band::Ground {
            continue;
        }
        let of_fork = fork_roads.contains(&source.0);
        for id in face.corners {
            shares
                .entry(id)
                .or_insert_with(|| if of_fork { 1.0 } else { share(id) });
            if of_fork {
                of_forks.insert(id);
                shares.insert(id, 1.0);
            }
        }
    }
    let ground: HashSet<u32> = shares
        .iter()
        .filter(|&(_, &w)| w > 0.0)
        .map(|(&id, _)| id)
        .collect();
    // A corner that lies on the edge of another face (and is not one of its corners) is on that
    // edge afterwards too, so that the two faces have no gap between them; every other corner
    // that only ground faces have is on the surface.
    let all: Vec<[u32; 4]> = resolved.faces.iter().map(|f| f.corners).collect();
    let squares = edges_by_square(&resolved.points, &all);
    let mut lay: Vec<u32> = ground.difference(&hard).copied().collect();
    lay.sort_unstable();
    // (Where each corner is, to find the ground corners that lie at the same place as one moved.)
    let place_key = |p: Point| (p[0].div_euclid(PLACE_STEP), p[2].div_euclid(PLACE_STEP));
    let mut twins: HashMap<(i32, i32), Vec<u32>> = HashMap::new();
    for face in resolved.faces.iter().filter(|f| f.band == Band::Ground) {
        for id in face.corners {
            if !hard.contains(&id) {
                let ids = twins
                    .entry(place_key(resolved.points[id as usize]))
                    .or_default();
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
    }
    let original = resolved.points.clone();
    // The ground corners that lie on the edge of a face (T-junctions), which the edge's ends keep
    // them on, and the corners that cannot move (the roads', verges') that lie on a ground edge.
    let mut ground_ids: Vec<u32> = twins.values().flatten().copied().collect();
    ground_ids.sort_unstable();
    let under: HashMap<u32, (Edge, f64)> = ground_ids
        .iter()
        .filter_map(|&id| Some((id, edge_under(&squares, &original, id)?)))
        .collect();
    let mut tees: Vec<(u32, Edge, f64)> = Vec::new();
    let mut hard_ids: Vec<u32> = hard.iter().copied().collect();
    hard_ids.sort_unstable();
    for id in hard_ids {
        if let Some((edge, t)) = edge_under(&squares, &original, id) {
            // (Only those that lie on the edge in the plain build: a crack there is not ours.)
            if on_line(&original, id, edge, t) {
                tees.push((id, edge, t));
            }
        }
    }
    let mut hard_at: HashMap<(i32, i32), u32> = HashMap::new();
    for &h in &hard {
        hard_at.entry(place_key(original[h as usize])).or_insert(h);
    }
    let lay_all = lay;
    // The rim of the ground (a hub's: a fork's ground hangs from its roads' edges all the way out),
    // an edge only one face has with no face beyond it, stays at the flat
    // height it has: beyond it is the sky, and a lowered rim would show it. (An edge with a face
    // beyond it is a weld, which the corners on it follow.)
    let mut excluded: HashSet<u32> = HashSet::new();
    for id in rim_corners(&original, &all, place_key)
        .into_iter()
        .filter(|id| !of_forks.contains(id))
    {
        for &twin in twins
            .get(&place_key(original[id as usize]))
            .into_iter()
            .flatten()
        {
            excluded.insert(twin);
        }
        excluded.insert(id);
    }
    // (A flat corner right beside the rim's is part of it: the rim's short sides are.)
    let rim: Vec<Point> = excluded.iter().map(|&id| original[id as usize]).collect();
    for &id in &ground_ids {
        let at = original[id as usize];
        if at[1] == HEIGHT * UNIT
            && !of_forks.contains(&id)
            && rim.iter().any(|r| {
                let (dx, dz) = (f64::from(r[0] - at[0]), f64::from(r[2] - at[2]));
                dx * dx + dz * dz <= (RIM_BESIDE * f64::from(UNIT)).powi(2)
            })
        {
            excluded.insert(id);
            for &twin in twins.get(&place_key(at)).into_iter().flatten() {
                excluded.insert(twin);
            }
        }
    }
    // (What stays at the rim stays: no edge's ends move it either.)
    let rim_frozen = excluded.clone();
    for _ in 0..MOST_REPAIRS {
        resolved.points.clone_from(&original);
        let lay: Vec<u32> = lay_all
            .iter()
            .copied()
            .filter(|id| !excluded.contains(id))
            .collect();
        let laid: HashSet<u32> = lay.iter().copied().collect();
        let mut on_edges: Vec<(u32, Edge, f64)> = Vec::new();
        // A ground corner that was not moved but lies on the edge of a face is kept on that edge
        // when the edge's ends move (T-junctions at the edge of the reach, or beside another road).
        for &id in &ground_ids {
            if !laid.contains(&id)
                && !rim_frozen.contains(&id)
                && let Some(&(edge, t)) = under.get(&id)
            {
                on_edges.push((id, edge, t));
            }
        }
        for &id in &lay {
            if let Some(&(edge, t)) = under.get(&id) {
                on_edges.push((id, edge, t));
            } else {
                let at = plan(original[id as usize]);
                if let Some(up) = surface.ground_at(at) {
                    let was =
                        f64::from(original[id as usize][1]) / f64::from(UNIT) - f64::from(HEIGHT);
                    resolved.points[id as usize] = fixed_point(at, was + shares[&id] * (up - was));
                }
            }
        }
        for _ in 0..PASSES {
            for &(id, [a, b], t) in &on_edges {
                let (ya, yb) = (
                    f64::from(resolved.points[a as usize][1]),
                    f64::from(resolved.points[b as usize][1]),
                );
                resolved.points[id as usize][1] = (ya + (yb - ya) * t).round() as i32;
            }
        }
        // A corner of another face at the place of one that moved (a face laid beyond the reach,
        // or by another road, has its own corner there) moves with it, or a crack opens between
        // them.
        for &id in &lay {
            let up = resolved.points[id as usize][1];
            let key = place_key(original[id as usize]);
            for &twin in twins.get(&key).into_iter().flatten() {
                if twin != id && !excluded.contains(&twin) {
                    resolved.points[twin as usize][1] = up;
                }
            }
        }
        // A ground corner at the place of a corner of the roads takes its height.
        for &id in ground_ids.iter().filter(|id| !excluded.contains(id)) {
            if let Some(&h) = hard_at.get(&place_key(original[id as usize])) {
                resolved.points[id as usize][1] = original[h as usize][1];
            }
        }
        // Where a road's corner lies on a ground edge whose ends moved off the line it was on, the
        // ends stay where they were: the ground has no way to meet the road there.
        let mut again = false;
        for &(h, [a, b], t) in &tees {
            if on_line(&resolved.points, h, [a, b], t) {
                continue;
            }
            for end in [a, b] {
                again |= excluded.insert(end);
            }
        }
        if !again {
            break;
        }
    }
    Ok(())
}

/// How far beyond an edge a face is looked for to tell the rim of the ground from a weld, in
/// metres.
const RIM_LOOK: f64 = 0.75;

/// How far from a corner of the rim a flat corner is still the rim's, in metres.
const RIM_BESIDE: f64 = 0.5;

/// The corners at the stage's flat height of the edges that only one face has (two edges are one
/// when their ends are at the same places, whatever the faces' own corner numbers) and that no
/// face lies beyond.
fn rim_corners(
    points: &[Point],
    faces: &[[u32; 4]],
    key: impl Fn(Point) -> (i32, i32),
) -> Vec<u32> {
    type Ends = ((i32, i32), (i32, i32));
    let rings: Vec<[V2; 4]> = faces
        .iter()
        .map(|c| [c[0], c[1], c[3], c[2]].map(|id| plan(points[id as usize])))
        .collect();
    let mut count: HashMap<Ends, (u32, usize, [u32; 2])> = HashMap::new();
    for (n, corners) in faces.iter().enumerate() {
        let ring = [corners[0], corners[1], corners[3], corners[2]];
        for k in 0..4 {
            let (a, b) = (ring[k], ring[(k + 1) % 4]);
            let (ka, kb) = (key(points[a as usize]), key(points[b as usize]));
            if ka == kb {
                continue;
            }
            let ends = if ka < kb { (ka, kb) } else { (kb, ka) };
            let entry = count.entry(ends).or_insert((0, n, [a, b]));
            entry.0 += 1;
        }
    }
    let mut rim = Vec::new();
    for (n, own, [a, b]) in count.into_values() {
        let (pa, pb) = (plan(points[a as usize]), plan(points[b as usize]));
        if n != 1
            || points[a as usize][1] != HEIGHT * UNIT
            || points[b as usize][1] != HEIGHT * UNIT
        {
            continue;
        }
        let (dx, dz) = (pb[0] - pa[0], pb[1] - pa[1]);
        let length = (dx * dx + dz * dz).sqrt();
        if length < f64::EPSILON {
            continue;
        }
        let mid = [(pa[0] + pb[0]) / 2.0, (pa[1] + pb[1]) / 2.0];
        let normal = [-dz / length, dx / length];
        let centre = rings[own]
            .iter()
            .fold([0.0, 0.0], |c, p| [c[0] + p[0] / 4.0, c[1] + p[1] / 4.0]);
        let side = if (centre[0] - mid[0]) * normal[0] + (centre[1] - mid[1]) * normal[1] > 0.0 {
            -RIM_LOOK
        } else {
            RIM_LOOK
        };
        let probe = [mid[0] + normal[0] * side, mid[1] + normal[1] * side];
        if !rings.iter().any(|ring| covers(ring, probe)) {
            rim.extend([a, b]);
        }
    }
    rim
}

/// Whether the outline `ring` (a face's corners in order, a triangle repeating one) covers `at`
/// in plan.
fn covers(ring: &[V2; 4], at: V2) -> bool {
    let mut inside = false;
    for k in 0..4 {
        let (p, q) = (ring[k], ring[(k + 1) % 4]);
        if (p[1] > at[1]) != (q[1] > at[1])
            && at[0] < (q[0] - p[0]) * (at[1] - p[1]) / (q[1] - p[1]) + p[0]
        {
            inside = !inside;
        }
    }
    inside
}

/// Whether the corner `id`, `t` of the way along the edge, is on the edge (to a hair) in height too.
fn on_line(points: &[Point], id: u32, [a, b]: Edge, t: f64) -> bool {
    let (ya, yb) = (
        f64::from(points[a as usize][1]),
        f64::from(points[b as usize][1]),
    );
    (f64::from(points[id as usize][1]) - (ya + (yb - ya) * t)).abs() <= ON_LINE * f64::from(UNIT)
}

/// How far a corner may be off the line of the edge it lies on, in metres.
const ON_LINE: f64 = 0.03;

/// How many times the corners put back to where they were are looked for again.
const MOST_REPAIRS: usize = 8;

/// The size of a cell the corners at one place are found in, in the course's units (a thousandth
/// of a metre).
const PLACE_STEP: i32 = UNIT / 1000;

/// Over how many metres inside the reach of a hub the ground eases from the surface to the
/// roads' own cross-sections.
const HUB_GROUND_EASE: f64 = 3.0;

/// A smooth rise from 0 to 1 as `t` goes from 0 to 1.
fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far beyond a hub's far mouths its ground is looked after, in metres: the ground's own
/// width and the corner's slant.
const HUB_GROUND_REACH: f64 = 10.0;

/// How far from where a fork leaves its road the gaps are looked for, in metres: the gore's
/// ground and the side road's verge are within it (past it the side road's own free end is).
const GAP_REACH: f64 = 30.0;

/// A warning for each fork the built course has a gap at (where the sky may show), with the
/// number of gaps and the place of the first, found by the gap finder of the Gaps view.
pub(super) fn gap_warnings(image: &CourseImage, forks: &[Fork], preps: &[Prep]) -> Vec<Warning> {
    let drawn: Vec<u32> = (0..image.faces.len() as u32)
        .filter(|&n| is_drawn(&image.faces[n as usize]))
        .collect();
    forks
        .iter()
        .filter_map(|fork| {
            let (host, arm) = (&preps[fork.host], &preps[fork.arm]);
            let way = fork.way_host.clamp(0.0, host.length);
            let at = host.centre.at(way);
            let found = gaps::gaps(image, (at[0], at[1]), GAP_REACH, &drawn);
            let first = found.first()?;
            Some(warned(
                host,
                way,
                format!(
                    "{} forks off {}: the ground beside the fork has {} gap{} where the sky may show, the first at x {:.0} m, z {:.0} m (the Gaps view shows them); mend it by hand, or make the side road leave at a different angle",
                    arm.label,
                    host.label,
                    found.len(),
                    if found.len() == 1 { "" } else { "s" },
                    first.from[0],
                    first.from[2],
                ),
            ))
        })
        .collect()
}

#[cfg(test)]
pub(super) mod tests {
    use std::cell::Cell;

    thread_local! {
        /// Set by a test to lay the build as if hubs had no surface of their own.
        pub(in crate::stage_edit) static NO_HUBS: Cell<bool> = const { Cell::new(false) };
    }
}
