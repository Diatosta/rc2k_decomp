//! Roads that pass near each other without meeting. Each road is laid as a strip of its own (the
//! road, its verges, the ground beside them); where two roads that do not join come near, the strips
//! would lie on each other. Their ground and verges meet along the line halfway between the two
//! roads' outer edges (a verge is cut back to it where the verges themselves would overlap, and the
//! ground there is none), the road surfaces keep what they cover, and two roads whose surfaces
//! would touch are refused, with where. Where roads join (a junction) the junction's own rules
//! hold, near it.

use super::EditError;
use super::land_ease::LandCut;
use super::road_junction::Plan;
use super::road_line::{
    Centre, CutWarnings, Prep, Squares, V2, cuts, dist, land_cut, segment_nearest, side_of, sub,
};
use super::road_sections::Cross;
use super::road_work::RoadWork;
use super::trouble::{Cause, Warning};

/// How far a junction's ground is taken to reach along its roads, in metres: two roads that join
/// are left to the junction near it.
const JUNCTION_REACH: f64 = 90.0;
/// The least between the edges of the road surfaces (with their sidewalks) of two roads that do not
/// join, in metres.
const LEAST_BETWEEN: f64 = 0.25;
/// How many times the stretch between a road and the other's ground is halved to find where they meet.
const BISECTIONS: usize = 18;
/// How fast the room each side of a road may grow along it, in metres of room to the metre along.
const TAPER: f64 = 3.0;

/// Where the cuts across a road are and what each is, ready for the roads beside it to be laid.
#[derive(Debug)]
pub(super) struct Footprint {
    pub label: String,
    pub length: f64,
    pub along: Vec<f64>,
    pub cross: Vec<Cross>,
    /// Where each side's verge ends at each cut.
    pub inner: Vec<[f64; 2]>,
    pub places: Vec<V2>,
    pub ways: Vec<V2>,
    /// How far out each side's road, kerb and sidewalk end at each cut.
    pub edge: Vec<[f64; 2]>,
    /// Whether the cut is where a junction lays the ground.
    pub by_junction: Vec<bool>,
    /// On a stage whose land follows its roads: the land of each cut (its verges' edges as the
    /// section lays them; each side's ground is as wide as the land's ease at least).
    pub land: Vec<LandCut>,
    squares: Squares,
    centre: Centre,
    /// The most any cut's verge and ground reach out.
    reach: f64,
}

impl Footprint {
    /// The footprint of the road `prep` laid from the way `from` to the way `to` along it.
    pub fn new(
        prep: &Prep,
        plan: &Plan,
        from: f64,
        to: f64,
        step: f64,
        work: &RoadWork,
    ) -> Result<Self, EditError> {
        let along = cuts(prep, plan, from, to, step, work)?;
        let n = along.len();
        let cross: Vec<Cross> = (0..n)
            .map(|i| {
                let mut c = prep.sections.at(along[i], stretch_middle(&along, i));
                let fade = plan.factors(along[i]);
                for (side, f) in c.sides.iter_mut().zip(fade) {
                    side.kerb *= f;
                    side.width *= f;
                }
                c
            })
            .collect();
        let edge: Vec<[f64; 2]> = cross
            .iter()
            .map(|c| {
                std::array::from_fn(|side| {
                    c.half
                        + if c.sides[side].present {
                            c.sides[side].width
                        } else {
                            0.0
                        }
                })
            })
            .collect();
        let inner: Vec<[f64; 2]> = cross
            .iter()
            .zip(&edge)
            .map(|(c, e)| [e[0] + c.verge_width, e[1] + c.verge_width])
            .collect();
        let places: Vec<V2> = along.iter().map(|&s| prep.centre.at(s)).collect();
        let mut ways: Vec<V2> = along.iter().map(|&s| prep.centre.tangent(s)).collect();
        // Where the land follows the road, the ground is laid as far as the land eases at least.
        let land: Vec<LandCut> = match &prep.land {
            Some(land) => (0..n)
                .map(|i| land_cut(prep, land, along[i], places[i], inner[i], &cross[i]))
                .collect(),
            None => Vec::new(),
        };
        let mut cross = cross;
        for (c, cut) in cross.iter_mut().zip(&land) {
            for side in 0..2 {
                c.ground[side] = c.ground[side].max(cut.ease[side]);
            }
        }
        if plan.split_corners {
            // A square corner is cut twice, once facing along each leg.
            for m in &prep.centre.mitres {
                let at: Vec<usize> = (0..n)
                    .filter(|&i| (along[i] - m.way).abs() < 1.0e-9)
                    .collect();
                if let [first, second] = at[..] {
                    ways[first] = m.tin;
                    ways[second] = m.tout;
                }
            }
        }
        let by_junction: Vec<bool> = (0..n)
            .map(|i| {
                let s = along[i];
                plan.hub_at(s).is_some()
                    || plan.zone_of_cut(&along, i).is_some()
                    || plan
                        .mouths
                        .iter()
                        .any(|&(way, half)| (s - way).abs() <= half + JUNCTION_REACH)
            })
            .collect();
        let reach = cross
            .iter()
            .zip(&inner)
            .map(|(c, w)| (w[0] + c.ground[0]).max(w[1] + c.ground[1]))
            .fold(0.0, f64::max);
        let squares = Squares::new(&places);
        Ok(Self {
            label: prep.label.clone(),
            length: prep.length,
            along,
            cross,
            inner,
            places,
            ways,
            edge,
            by_junction,
            land,
            squares,
            centre: prep.centre.clone(),
            reach,
        })
    }
}

impl Footprint {
    /// The numbers of the stretches between cuts whose middle is within `reach` of `p`, in order.
    pub fn stretches_near(&self, p: V2, reach: f64) -> Vec<usize> {
        let mut found: Vec<usize> = self.squares.near(p, reach).collect();
        found.sort_unstable();
        found
    }

    /// How far the verge's and the ground's far edges reach from the middle, at most.
    pub fn reach(&self) -> f64 {
        self.reach
    }
}

/// The middle of the stretch cut `i` is in (as `road_line` has it).
use super::road_line::stretch_middle;

/// The footprints of a stage's roads and which of them join.
#[derive(Debug)]
pub(super) struct Rivals {
    pub feet: Vec<Footprint>,
    /// `joined[a][b]`: the roads `a` and `b` meet at a junction.
    pub joined: Vec<Vec<bool>>,
}

/// How much room another road leaves a cut: the most the ground may reach out from the centre line,
/// and how far the other road's centre line is.
pub(super) type Cap = Option<(f64, f64)>;

impl Rivals {
    /// The room the roads that do not meet road `me` leave each side of each of its cuts: the line
    /// halfway between the edges of the two roads. Where two road surfaces would touch, the ground
    /// between them is none and a warning with the place goes to `told`.
    pub fn caps(
        &self,
        me: usize,
        work: &RoadWork,
        told: &mut CutWarnings,
    ) -> Result<Vec<[Cap; 2]>, EditError> {
        let mine = &self.feet[me];
        let n = mine.along.len();
        let mut caps: Vec<[Cap; 2]> = vec![[None; 2]; n];
        for (j, other) in self.feet.iter().enumerate() {
            if j == me {
                continue;
            }
            let joined = self.joined[me][j];
            let range = mine.reach + other.reach;
            for i in 0..n {
                work.along(i, n)?;
                if mine.by_junction[i] && joined {
                    continue;
                }
                let a = side_of(mine.ways[i]);
                // The parts of the other road near enough to share ground with this cut's.
                let parts: Vec<usize> = other
                    .squares
                    .near(mine.places[i], 2.0 * range + 8.0)
                    .filter(|&k| !(joined && (other.by_junction[k] || other.by_junction[k + 1])))
                    .filter(|&k| {
                        let there =
                            segment_nearest(mine.places[i], other.places[k], other.places[k + 1]);
                        dist(mine.places[i], there) <= range
                    })
                    .collect();
                if parts.is_empty() {
                    continue;
                }
                // The room between the edge of the other road and a place at `o` from the centre line
                // of this one, beside it: how much more than the place's distance from this road's
                // edge it is from the other's (nothing or less where the ground meets).
                let nearest = |o: f64, side: usize| -> (f64, usize) {
                    let sign = if side == 0 { 1.0 } else { -1.0 };
                    let at = [
                        mine.places[i][0] + a[0] * o * sign,
                        mine.places[i][1] + a[1] * o * sign,
                    ];
                    let mut best = (f64::INFINITY, parts[0]);
                    for &k in &parts {
                        let (p, q) = (other.places[k], other.places[k + 1]);
                        let there = segment_nearest(at, p, q);
                        let length = dist(p, q);
                        let t = if length > 0.0 {
                            dist(p, there) / length
                        } else {
                            0.0
                        };
                        let ak = side_of(other.ways[k]);
                        let off = sub(at, there);
                        let facing = usize::from(off[0] * ak[0] + off[1] * ak[1] < 0.0);
                        let theirs =
                            other.edge[k][facing] * (1.0 - t) + other.edge[k + 1][facing] * t;
                        let between = dist(at, there) - theirs;
                        if between < best.0 {
                            best = (between, k);
                        }
                    }
                    best
                };
                for side in 0..2 {
                    let here = mine.edge[i][side];
                    let far = mine.inner[i][side] + mine.cross[i].ground[side];
                    // The place the ground and the verge of the two roads meet: as far from this
                    // road's edge as from the other's.
                    let gap = |o: f64| nearest(o, side).0 - (o - here);
                    let (start, k) = nearest(here, side);
                    if start < LEAST_BETWEEN {
                        let spot = mine.centre.spot(mine.along[i]);
                        told.at(("touches", side), i, || {
                                Warning::new(
                                    spot,
                                    format!(
                                        "{} comes within {:.1} m of {}, {} and {:.0} m along the other: two roads that do not meet need their road surfaces and sidewalks at least {LEAST_BETWEEN} m apart, so their faces overlap there (draw them further apart, or join them)",
                                        mine.label,
                                        start + 2.0 * here,
                                        other.label,
                                        spot.say(),
                                        other.along[k].clamp(0.0, other.length),
                                    ),
                                )
                                .because(Cause::RoadsTooNear)
                        });
                    }
                    if gap(far) > 0.0 {
                        continue;
                    }
                    let (mut low, mut high) = (here, far);
                    for _ in 0..BISECTIONS {
                        let middle = (low + high) / 2.0;
                        if gap(middle) > 0.0 {
                            low = middle;
                        } else {
                            high = middle;
                        }
                    }
                    let cap = (low + high) / 2.0;
                    if caps[i][side].is_none_or(|(least, _)| cap < least) {
                        caps[i][side] = Some((cap, 2.0 * cap));
                    }
                }
            }
        }
        // The room grows no faster along the road than it is cut: the ground's edge slants away from
        // the other road at a steep slant (a face is at most 30 m across), so where the
        // other road ends the ground widens again over a stretch and not at once.
        for side in 0..2 {
            for order in [(0..n).collect::<Vec<_>>(), (0..n).rev().collect::<Vec<_>>()] {
                let mut before: Option<(f64, f64)> = None;
                for i in order {
                    let here = mine.along[i];
                    if let Some((way, cap)) = before {
                        let allowed = cap + (here - way).abs() * TAPER;
                        if caps[i][side].is_none_or(|(c, _)| allowed < c)
                            && allowed < mine.inner[i][side] + mine.cross[i].ground[side]
                        {
                            caps[i][side] = Some((allowed, 2.0 * allowed));
                        }
                    }
                    before = caps[i][side].map(|(c, _)| (here, c));
                }
            }
        }
        Ok(caps)
    }
}
