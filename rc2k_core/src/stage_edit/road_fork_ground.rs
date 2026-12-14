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
        for k in 0..4 {
            let (a, b) = (corners[k], corners[(k + 1) % 4]);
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
            for i in 0..foot.along.len() {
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
    let near_hub = |id: u32| {
        let at = plan(resolved.points[id as usize]);
        reaches
            .iter()
            .any(|&(c, reach)| (at[0] - c[0]).powi(2) + (at[1] - c[1]).powi(2) <= reach * reach)
    };
    let ground: HashSet<u32> = resolved
        .faces
        .iter()
        .zip(&resolved.sources)
        .filter(|(f, _)| f.band == Band::Ground)
        .flat_map(|(f, source)| {
            let of_fork = fork_roads.contains(&source.0);
            f.corners
                .into_iter()
                .filter(|&id| of_fork || near_hub(id))
                .collect::<Vec<_>>()
        })
        .collect();
    // A corner that lies on the edge of another face (and is not one of its corners) is on that
    // edge afterwards too, so that the two faces have no gap between them; every other corner
    // that only ground faces have is on the surface.
    let all: Vec<[u32; 4]> = resolved.faces.iter().map(|f| f.corners).collect();
    let squares = edges_by_square(&resolved.points, &all);
    let mut lay: Vec<u32> = ground.difference(&hard).copied().collect();
    lay.sort_unstable();
    let mut on_edges: Vec<(u32, Edge, f64)> = Vec::new();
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
    let moved = lay.clone();
    for id in lay {
        if let Some((edge, t)) = edge_under(&squares, &resolved.points, id) {
            on_edges.push((id, edge, t));
        } else {
            let at = plan(resolved.points[id as usize]);
            if let Some(up) = surface.ground_at(at) {
                resolved.points[id as usize] = fixed_point(at, up);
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
    // A corner of another face at the place of one that moved (a face laid beyond the reach, or
    // by another road, has its own corner there) moves with it, or a crack opens between them.
    for id in moved {
        let up = resolved.points[id as usize][1];
        // (The twins were found at the places before anything moved: plan places do not change.)
        let key = place_key(resolved.points[id as usize]);
        for &twin in twins.get(&key).into_iter().flatten() {
            if twin != id {
                resolved.points[twin as usize][1] = up;
            }
        }
    }
    Ok(())
}

/// The size of a cell the corners at one place are found in, in the course's units (a thousandth
/// of a metre).
const PLACE_STEP: i32 = UNIT / 1000;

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
