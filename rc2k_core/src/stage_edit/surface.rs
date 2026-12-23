//! The height of the whole surface of a set of roads, as a function of the plan.
//!
//! Every place of the plan has one height: a road's own surface on the road, its sidewalk and its
//! verge (the road's profile along it, level across, as the road's cross-section lays it); the
//! surface of the road that comes first where roads that meet lie over one another, each giving
//! way to the other smoothly over the blend length beside it; and, on the ground, the height each
//! road's bank would give it, averaged with weights that are everything at the edge of the road
//! the bank hangs from and nothing where that road's ground ends. Two faces that share a corner
//! have the one height there, so there is no crack and no step at a junction.
//!
//! Roads are given first to last in their order of strength: where two roads that meet lie on one
//! place, the first one's surface is the place's. Heights are in metres above the stage's flat
//! ground. Fords are not part of the surface (a ford's dip is the builder's, laid over it).

use super::EditError;
use super::road_line::{Profile, V2, dist, side_of, sub};
use super::road_over;
use super::road_sections::Cross;

/// The steepest a bank may fall or rise from a verge to its ground's edge (rise over run): about 63
/// degrees.
const MOST_BANK: f64 = 2.0;
/// Of the way from the verge's height to the ground's edge's, the share a bank's middle has.
const BANK_MIDDLE: f64 = 0.35;
/// Two roads whose regions are this close or closer meet, in metres.
const TOUCH: f64 = 1.0e-9;
/// How far off an edge of a band (a verge's, a ground's end) a place still counts as on it, in metres.
const EDGE_HAIR: f64 = 1.0e-6;
/// The share of a ground's width that is left between two edges, below which the ground between
/// them gives way to the banks again.
const NEAR_ENDS: f64 = 0.2;
/// A ground weight below this counts as nothing.
const NO_WEIGHT: f64 = 1.0e-12;

/// A sidewalk beside the road: the kerb's height, how far out the kerb's face leans (the sidewalk's
/// top begins that far from the road's edge) and the sidewalk's width from the road's edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Walk {
    pub kerb: f64,
    pub run: f64,
    pub width: f64,
}

/// The measures of a cross-section, in metres from the middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    /// Half the road's width.
    pub half: f64,
    /// Each side's sidewalk (side 0 is the positive offsets, `road_line::side_of`'s way).
    pub walk: [Option<Walk>; 2],
    /// Where each side's verge ends and the ground begins.
    pub inner: [f64; 2],
    /// The width of each side's ground.
    pub ground: [f64; 2],
}

impl Section {
    /// The measures of a road's cross-section at a cut, with where each side's verge ends and the
    /// width of each side's ground.
    pub(super) fn of(cross: &Cross, inner: [f64; 2], ground: [f64; 2]) -> Section {
        let walk = |n: usize| {
            let side = &cross.sides[n];
            side.present.then(|| Walk {
                kerb: side.kerb,
                run: road_over::kerb_run(side.kerb, side.angle, side.width),
                width: side.width,
            })
        };
        Section {
            half: cross.half,
            walk: [walk(0), walk(1)],
            inner,
            ground,
        }
    }

    fn mixed(a: &Section, b: &Section, t: f64) -> Section {
        let lerp = |x: f64, y: f64| x + (y - x) * t;
        let walk = |n: usize| match (a.walk[n], b.walk[n]) {
            (Some(p), Some(q)) => Some(Walk {
                kerb: lerp(p.kerb, q.kerb),
                run: lerp(p.run, q.run),
                width: lerp(p.width, q.width),
            }),
            (p, _) => p,
        };
        Section {
            half: lerp(a.half, b.half),
            walk: [walk(0), walk(1)],
            inner: [lerp(a.inner[0], b.inner[0]), lerp(a.inner[1], b.inner[1])],
            ground: [
                lerp(a.ground[0], b.ground[0]),
                lerp(a.ground[1], b.ground[1]),
            ],
        }
    }

    /// The height above the road's level of the hard surface (road, kerb, sidewalk, verge) at
    /// `offset` from the middle on `side`; the shoulder's beyond the verge.
    fn hard_up(&self, side: usize, offset: f64) -> f64 {
        let Some(walk) = self.walk[side] else {
            return 0.0;
        };
        if offset <= self.half {
            0.0
        } else if offset < self.half + walk.run {
            walk.kerb * (offset - self.half) / walk.run
        } else {
            walk.kerb
        }
    }
}

/// A road of the surface.
#[derive(Clone, Debug)]
pub(super) struct SurfaceRoad {
    /// The middle of the road (two places or more).
    pub centre: Vec<V2>,
    /// The road's height along it (above the stage's flat ground when `flat` is taken off).
    pub profile: Profile,
    /// The stage's flat height, in the profile's own measure.
    pub flat: f64,
    /// The cross-section from the way along the road it is at, ascending; between two the measures
    /// ease straight.
    pub sections: Vec<(f64, Section)>,
    /// The metres beside a road it meets over which this road's surface gives way to it, at the
    /// road's start and at its end.
    pub blend: [f64; 2],
}

impl SurfaceRoad {
    /// The longer of the road's two blends: what it gives way over where no end is told apart.
    fn widest_blend(&self) -> f64 {
        self.blend[0].max(self.blend[1])
    }
}

/// A place of the plan seen from a road.
#[derive(Clone, Copy, Debug)]
struct Place {
    way: f64,
    /// The distance from the road's middle.
    offset: f64,
    side: usize,
    /// The way from the middle to the place, a unit vector (the side's own at the middle).
    out: V2,
    centre: V2,
}

#[derive(Clone, Debug)]
struct Laid {
    road: SurfaceRoad,
    along: Vec<f64>,
    /// Whether each end lies on another road (then no ground hangs beyond it).
    attached: [bool; 2],
}

impl Laid {
    fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    fn section(&self, way: f64) -> Section {
        let s = &self.road.sections;
        match s.partition_point(|(w, _)| *w <= way) {
            0 => s[0].1,
            n if n == s.len() => s[n - 1].1,
            n => {
                let (a, b) = (&s[n - 1], &s[n]);
                Section::mixed(&a.1, &b.1, (way - a.0) / (b.0 - a.0).max(1.0e-9))
            }
        }
    }

    fn level(&self, way: f64) -> f64 {
        self.road.profile.at(way) - self.road.flat
    }

    /// The place of the road's middle nearest to `p`: how far it is, the stretch of the middle it
    /// is on and its share of that stretch.
    fn nearest(&self, p: V2) -> (f64, usize, f64) {
        let mut best = (f64::INFINITY, 0usize, 0.0f64);
        for (k, pair) in self.road.centre.windows(2).enumerate() {
            let d = sub(pair[1], pair[0]);
            let l2 = d[0] * d[0] + d[1] * d[1];
            let t = if l2 == 0.0 {
                0.0
            } else {
                (((p[0] - pair[0][0]) * d[0] + (p[1] - pair[0][1]) * d[1]) / l2).clamp(0.0, 1.0)
            };
            let q = [pair[0][0] + d[0] * t, pair[0][1] + d[1] * t];
            let away = dist(p, q);
            if away < best.0 {
                best = (away, k, t);
            }
        }
        best
    }

    /// The road's level beside `p` with no cliff on the inside of a turn. There the nearest place
    /// of the middle leaps from the road before the turn to the road after it (a square corner's
    /// inside corner is as near to the middle a road's half width before the turn as after it), and
    /// on a climbing road the level would leap with it. A place on the inside of a turn has a
    /// nearest place of the middle on either side of it; between the two the level turns from the
    /// one's to the other's: by the place's share of the way round the turn (the ways along the
    /// middle from the turn's far point to either), and only where the two are about as near
    /// (`BEND_EASE`). So it is the mean of both where they are equally near, each side's own on
    /// its own road, and has no step between.
    fn eased_level(&self, p: V2) -> f64 {
        let centre = &self.road.centre;
        // Each stretch's nearest place: how far, and its share of the stretch.
        let near: Vec<(f64, f64)> = centre
            .windows(2)
            .map(|pair| {
                let d = sub(pair[1], pair[0]);
                let l2 = d[0] * d[0] + d[1] * d[1];
                let t = if l2 == 0.0 {
                    0.0
                } else {
                    (((p[0] - pair[0][0]) * d[0] + (p[1] - pair[0][1]) * d[1]) / l2).clamp(0.0, 1.0)
                };
                (dist(p, [pair[0][0] + d[0] * t, pair[0][1] + d[1] * t]), t)
            })
            .collect();
        // The places of the middle nearer than those just before and after them: (way, distance,
        // the stretch).
        let mut lows: Vec<(f64, f64, usize)> = Vec::new();
        for (k, &(away, t)) in near.iter().enumerate() {
            let low = if t <= 0.0 {
                // (A stretch's first point: once, as the stretch before it reaches it.)
                k == 0
            } else if t >= 1.0 {
                near.get(k + 1).is_none_or(|next| next.1 <= 0.0)
            } else {
                true
            };
            if low {
                let way = self.along[k] + (self.along[k + 1] - self.along[k]) * t;
                lows.push((way, away, k));
            }
        }
        let Some(own) = (0..lows.len()).min_by(|&a, &b| lows[a].1.total_cmp(&lows[b].1)) else {
            return self.level(0.0);
        };
        let (way, away, k) = lows[own];
        let base = self.level(way);
        let mut level = base;
        let others = [
            own.checked_sub(1),
            (own + 1 < lows.len()).then_some(own + 1),
        ];
        for other in others.into_iter().flatten() {
            let (other_way, other_away, other_k) = lows[other];
            // The turn between the two: the point of the middle between them farthest from `p`.
            let (first, last) = (k.min(other_k) + 1, k.max(other_k));
            let Some(turn) =
                (first..=last).max_by(|&a, &b| dist(p, centre[a]).total_cmp(&dist(p, centre[b])))
            else {
                continue;
            };
            let (far, by) = (
                (other_way - self.along[turn]).abs(),
                (way - self.along[turn]).abs(),
            );
            if far + by <= 0.0 || away + other_away <= 0.0 {
                continue;
            }
            let round = smooth(far / (far + by));
            let as_near = smooth((away / (away + other_away) - BEND_EASE) / (0.5 - BEND_EASE));
            level += (self.level(other_way) - base) * round * as_near;
        }
        level
    }

    fn place(&self, p: V2) -> Place {
        let (offset, k, t) = self.nearest(p);
        let (a, b) = (self.road.centre[k], self.road.centre[k + 1]);
        let seg = dist(a, b);
        let tangent = if seg == 0.0 {
            [1.0, 0.0]
        } else {
            [(b[0] - a[0]) / seg, (b[1] - a[1]) / seg]
        };
        let side_vec = side_of(tangent);
        let centre = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        let off = sub(p, centre);
        let positive = off[0] * side_vec[0] + off[1] * side_vec[1] >= 0.0;
        let out = if offset > 0.0 {
            [off[0] / offset, off[1] / offset]
        } else {
            side_vec
        };
        Place {
            way: self.along[k] + seg * t,
            offset,
            side: usize::from(!positive),
            out,
            centre,
        }
    }

    /// The height of the road's hard surface where `place` is (the shoulder's beyond the verge).
    fn hard_at(&self, place: &Place) -> f64 {
        let sec = self.section(place.way);
        let n = place.side;
        self.level(place.way) + sec.hard_up(n, place.offset.min(sec.inner[n]))
    }

    /// How far `place` is beyond the road's hard region (nothing on it).
    fn away(&self, place: &Place) -> f64 {
        let sec = self.section(place.way);
        (place.offset - sec.inner[place.side]).max(0.0)
    }
}

/// The surface of a set of roads.
#[derive(Clone, Debug)]
pub(super) struct Surface {
    roads: Vec<Laid>,
    /// Whether two roads meet (their hard regions touch).
    joined: Vec<Vec<bool>>,
}

/// Of the distances to the two places of a road's middle that a place on the inside of a turn has
/// on either side of it, the least share the nearer one's may be for the level to turn towards the
/// farther one's at all (`Laid::eased_level`); at half, equally near, it is the mean of both.
const BEND_EASE: f64 = 0.25;

/// How far within the end of a road's ground the ground's height at its end is read
/// (`Surface::beyond_ground`), in metres.
const RIM_STEP: f64 = 0.01;

/// Two levels this near one another are one, in metres: a tenth of a millimetre, well under what
/// a wheel or the eye finds (`Surface::edges_off_own`).
const SAME_LEVEL: f64 = 1.0e-4;

fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The least distance between the segments `a0 a1` and `b0 b1`.
fn segments_apart(a0: V2, a1: V2, b0: V2, b1: V2) -> f64 {
    let cross = |u: V2, v: V2| u[0] * v[1] - u[1] * v[0];
    let (r, s) = (sub(a1, a0), sub(b1, b0));
    let (den, qp) = (cross(r, s), sub(b0, a0));
    if den != 0.0 {
        let (t, u) = (cross(qp, s) / den, cross(qp, r) / den);
        if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
            return 0.0;
        }
    }
    let to = |p: V2, a: V2, b: V2| {
        let d = sub(b, a);
        let l2 = d[0] * d[0] + d[1] * d[1];
        let t = if l2 == 0.0 {
            0.0
        } else {
            (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l2).clamp(0.0, 1.0)
        };
        dist(p, [a[0] + d[0] * t, a[1] + d[1] * t])
    };
    to(a0, b0, b1)
        .min(to(a1, b0, b1))
        .min(to(b0, a0, a1))
        .min(to(b1, a0, a1))
}

impl Surface {
    /// The surface of `roads`, the strongest first.
    pub(super) fn new(roads: Vec<SurfaceRoad>) -> Result<Self, EditError> {
        let mut laid = Vec::with_capacity(roads.len());
        for (n, road) in roads.into_iter().enumerate() {
            if road.centre.len() < 2
                || road.sections.is_empty()
                || road.blend.iter().any(|&b| b <= 0.0)
            {
                return Err(EditError::new(format!(
                    "road {n} has no surface: it needs two places, a cross-section and a blend length over 0 m"
                )));
            }
            let mut along = vec![0.0];
            for pair in road.centre.windows(2) {
                along.push(along[along.len() - 1] + dist(pair[0], pair[1]));
            }
            laid.push(Laid {
                road,
                along,
                attached: [false; 2],
            });
        }
        let reach = |l: &Laid| {
            l.road
                .sections
                .iter()
                .flat_map(|(_, s)| s.inner)
                .fold(0.0, f64::max)
        };
        let n = laid.len();
        let mut joined = vec![vec![false; n]; n];
        for i in 0..n {
            for j in i + 1..n {
                let wide = reach(&laid[i]) + reach(&laid[j]);
                let close = laid[i].road.centre.windows(2).any(|a| {
                    laid[j]
                        .road
                        .centre
                        .windows(2)
                        .any(|b| segments_apart(a[0], a[1], b[0], b[1]) <= wide + TOUCH)
                });
                joined[i][j] = close;
                joined[j][i] = close;
            }
        }
        let mut surface = Self {
            roads: laid,
            joined,
        };
        for i in 0..n {
            for end in 0..2 {
                let at = surface.roads[i].road.centre[if end == 0 {
                    0
                } else {
                    surface.roads[i].road.centre.len() - 1
                }];
                surface.roads[i].attached[end] = (0..n).any(|j| {
                    j != i
                        && surface.joined[i][j]
                        && surface.roads[j].away(&surface.roads[j].place(at)) == 0.0
                });
            }
        }
        Ok(surface)
    }

    fn on(&self, places: &[Place]) -> Vec<usize> {
        (0..self.roads.len())
            .filter(|&i| self.roads[i].away(&places[i]) == 0.0)
            .collect()
    }

    /// The height of the roads' surface at `p`, a place on a road, a verge, or beside one (where it
    /// is the nearest road's, a rounded corner's fill).
    pub(super) fn hard_height(&self, p: V2) -> f64 {
        self.blended(p, true)
    }

    /// `hard_height` with no sidewalk's lift: the height of the roads' own level, as a rounded
    /// corner's bands are lifted from it by their own distance from the corner's arc. On the inside
    /// of a road's turn the level turns with the place (`Laid::eased_level`), with no cliff.
    pub(super) fn level_height(&self, p: V2) -> f64 {
        self.blended(p, false)
    }

    /// How far above its own level road `road` (in the order of strength) lays its sidewalk at `p`,
    /// on the side of its middle that `beside` is on: its kerb's height there, nothing where that
    /// side has no sidewalk.
    pub(super) fn walk_lift(&self, road: usize, beside: V2, p: V2) -> f64 {
        let laid = &self.roads[road];
        let side = laid.place(beside).side;
        laid.section(laid.place(p).way).walk[side].map_or(0.0, |w| w.kerb)
    }

    /// How far `p` is from the middle of road `road` (in the order of strength), in metres.
    pub(super) fn offset_on(&self, road: usize, p: V2) -> f64 {
        self.roads[road].place(p).offset
    }

    /// How far the roads' level at the end of the verge of road `road` (in the order of strength)
    /// lies above (or below) the road's own level at the place `at` of its middle, on each side
    /// (side 0 lies the way `across`, a unit vector, the other against it; the verges end `inner`
    /// metres from the middle). Nothing where the road is alone and runs on straight or in a
    /// bend; where another road's surface reaches the edge, how far that road has drawn it to its
    /// own, and on the inside of a sharp turn, how far the level has turned towards the road
    /// after the turn (`level_height`). A hair (`SAME_LEVEL`) is nothing.
    pub(super) fn edges_off_own(
        &self,
        road: usize,
        at: V2,
        across: V2,
        inner: [f64; 2],
    ) -> [f64; 2] {
        let laid = &self.roads[road];
        let own = laid.level(laid.place(at).way);
        std::array::from_fn(|side| {
            let out = if side == 0 { inner[0] } else { -inner[1] };
            let foot = [at[0] + across[0] * out, at[1] + across[1] * out];
            let off = self.level_height(foot) - own;
            if off.abs() <= SAME_LEVEL { 0.0 } else { off }
        })
    }

    /// The roads' heights at `p` blended as `hard_height` says, with each road's sidewalk lift
    /// (`lifted`) or without.
    fn blended(&self, p: V2, lifted: bool) -> f64 {
        let places: Vec<Place> = self.roads.iter().map(|r| r.place(p)).collect();
        let mut on = self.on(&places);
        if on.is_empty() {
            let near = (0..self.roads.len())
                .min_by(|&a, &b| {
                    self.roads[a]
                        .away(&places[a])
                        .total_cmp(&self.roads[b].away(&places[b]))
                })
                .unwrap_or(0);
            on.push(near);
        }
        let mut up: Option<f64> = None;
        for j in (0..self.roads.len()).rev() {
            let share = if on.contains(&j) {
                1.0
            } else if let Some(&i) = on.iter().find(|&&i| self.joined[i][j]) {
                smooth(1.0 - self.roads[j].away(&places[j]) / self.roads[i].road.widest_blend())
            } else {
                continue;
            };
            if share <= 0.0 {
                continue;
            }
            let own = if lifted {
                self.roads[j].hard_at(&places[j])
            } else {
                self.roads[j].eased_level(p)
            };
            up = Some(match up {
                None => own,
                Some(z) => z + (own - z) * share,
            });
        }
        up.unwrap_or(0.0)
    }

    /// The height of the ground at `p` (beyond every road's verge): the average of what each road
    /// whose ground reaches it proposes, as its own bank would lie, weighted all to that road's
    /// edge and none at the end of its ground; none where no road's ground reaches `p`.
    ///
    /// Where the grounds of two roads overlap, the ground between them is one embankment (or one
    /// cutting): on the straight line between a place of one verge's edge and the nearest place of
    /// the other's it is exactly the line from the one edge's height to the other's, and it gives
    /// way to the average of the banks over the blend length beside that line, so it never sags
    /// below the line between two raised verges nor rises above it between two sunk ones.
    pub(super) fn ground_at(&self, p: V2) -> Option<f64> {
        struct Reach {
            beyond: f64,
            wide: f64,
            edge: f64,
            foot: V2,
            /// How much of the road's ground counts here: less towards an end that is on another
            /// road.
            share: f64,
            blend: f64,
        }
        let mut reaches: Vec<Reach> = Vec::new();
        let (mut sum, mut weights) = (0.0, 0.0);
        let (mut plain, mut count) = (0.0, 0usize);
        for road in &self.roads {
            let place = road.place(p);
            let sec = road.section(place.way);
            let n = place.side;
            let wide = sec.ground[n];
            // (A place on a verge's edge, to a hair, is on the edge.)
            let beyond = (place.offset - sec.inner[n]).max(0.0);
            if wide <= 0.0 || place.offset - sec.inner[n] < -EDGE_HAIR || beyond > wide + EDGE_HAIR
            {
                continue;
            }
            let u = (beyond / wide).min(1.0);
            let foot = [
                place.centre[0] + place.out[0] * sec.inner[n],
                place.centre[1] + place.out[1] * sec.inner[n],
            ];
            let edge = self.hard_height(foot);
            let banked = bank(edge, u, wide);
            plain += banked;
            count += 1;
            let mut weight = if u <= 0.0 {
                f64::INFINITY
            } else {
                (1.0 - u) / u
            };
            // Where the road's end is on another road its ground counts less towards the end, so
            // that it ends without a step beside the other road's ground.
            let mut taper = 1.0;
            for (end, attached) in road.attached.iter().enumerate() {
                if *attached {
                    let way = if end == 0 {
                        place.way
                    } else {
                        road.length() - place.way
                    };
                    taper *= smooth(way / road.road.blend[end]);
                }
            }
            weight *= taper;
            if weight.is_infinite() {
                return Some(banked);
            }
            sum += banked * weight;
            weights += weight;
            reaches.push(Reach {
                beyond,
                wide,
                edge,
                foot,
                share: taper,
                blend: road.road.widest_blend(),
            });
        }
        let mut height = if weights > NO_WEIGHT {
            sum / weights
        } else if count > 0 {
            plain / count as f64
        } else {
            return None;
        };
        for (i, a) in reaches.iter().enumerate() {
            for b in &reaches[i + 1..] {
                let apart = dist(a.foot, b.foot);
                let room = 1.0 - apart / a.wide.min(b.wide);
                if room <= 0.0 {
                    continue;
                }
                // The two distances to the edges add up to the distance between the edges' places
                // only on the straight line between them.
                let excess = (a.beyond + b.beyond - apart).max(0.0);
                let reach = |r: &Reach| {
                    ((1.0 - r.beyond / r.wide) / (1.0 - apart / r.wide)).clamp(0.0, 1.0) * r.share
                };
                let share = smooth(1.0 - excess / a.blend.min(b.blend))
                    * smooth(room / NEAR_ENDS)
                    * reach(a)
                    * reach(b);
                let across = a.beyond + b.beyond;
                let line = if across > 0.0 {
                    (a.edge * b.beyond + b.edge * a.beyond) / across
                } else {
                    a.edge
                };
                height += share * (line - height);
            }
        }
        Some(height)
    }

    /// The height of a place that no road's ground reaches (`ground_at` has none): the roads'
    /// surface where the place is on a road; else the ground's where the ground of road `of`
    /// (in the order of strength; the nearest road when none is given) ends on the way to the
    /// place (a step, `RIM_STEP`, within it): a corner at the very end of a road's ground is a
    /// hair beyond it by the plan's grid, and the ground a square corner lays on its outside
    /// reaches further from the road's middle than its width. The flat ground where there is
    /// none there either.
    pub(super) fn beyond_ground(&self, p: V2, of: Option<usize>) -> f64 {
        let places: Vec<Place> = self.roads.iter().map(|r| r.place(p)).collect();
        if !self.on(&places).is_empty() {
            return self.hard_height(p);
        }
        let nearest = || {
            (0..self.roads.len()).min_by(|&a, &b| {
                self.roads[a]
                    .away(&places[a])
                    .total_cmp(&self.roads[b].away(&places[b]))
            })
        };
        let Some(road) = of.filter(|&r| r < self.roads.len()).or_else(nearest) else {
            return 0.0;
        };
        let out = places[road].out;
        // (As far in as the end of that road's ground there, and a step more.)
        let wide = self.roads[road].section(places[road].way).ground[places[road].side];
        let back = (self.roads[road].away(&places[road]) - wide).max(0.0) + RIM_STEP;
        self.ground_at([p[0] - out[0] * back, p[1] - out[1] * back])
            .unwrap_or(0.0)
    }

    /// The height of the surface at `p`: the roads' where one is, else the ground's.
    #[cfg(test)]
    pub(super) fn height(&self, p: V2) -> f64 {
        let places: Vec<Place> = self.roads.iter().map(|r| r.place(p)).collect();
        if self.on(&places).is_empty() {
            self.ground_at(p).unwrap_or(0.0)
        } else {
            self.hard_height(p)
        }
    }
}

/// The height of a bank that hangs from a verge at `edge` (above the flat ground) a share `u` of
/// the way (0 to 1) to the end of its ground `wide` metres wide: it falls towards the flat height,
/// by no more than `MOST_BANK` in 1, to `BANK_MIDDLE` of the fall at the middle of its width.
pub(super) fn bank(edge: f64, u: f64, wide: f64) -> f64 {
    let out = -edge.clamp(-MOST_BANK * wide, MOST_BANK * wide);
    let fall = if u <= 0.5 {
        BANK_MIDDLE * (u / 0.5)
    } else {
        BANK_MIDDLE + (1.0 - BANK_MIDDLE) * (u - 0.5) / 0.5
    };
    edge + out * fall
}

#[cfg(test)]
mod tests {
    use super::super::land_ease::{Here, LandCut};
    use super::super::look::Look;
    use super::super::new_stage::HEIGHT;
    use super::super::road_line::{CutLand, Road, cross_section};
    use super::super::road_sections::{Along, Sides, Sidewalks};
    use super::*;

    /// The blend length a road has unless its line says otherwise, in metres.
    const DEFAULT_BLEND: f64 = 8.0;

    const FLAT: f64 = HEIGHT as f64;
    const GROUND: f64 = 30.0;

    fn section(walk: bool) -> Section {
        Section {
            half: 4.0,
            walk: if walk {
                [
                    Some(Walk {
                        kerb: 0.15,
                        run: 0.15,
                        width: 2.0,
                    }),
                    None,
                ]
            } else {
                [None, None]
            },
            inner: [if walk { 7.0 } else { 5.0 }, 5.0],
            ground: [GROUND, GROUND],
        }
    }

    fn road(centre: &[V2], knots: &[(f64, f64)], section: Section) -> SurfaceRoad {
        SurfaceRoad {
            centre: centre.to_vec(),
            profile: Profile::new(knots.iter().map(|&(w, h)| (w, h + FLAT)).collect()),
            flat: FLAT,
            sections: vec![(0.0, section)],
            blend: [DEFAULT_BLEND; 2],
        }
    }

    /// A road straight from `a` to `b` at height `lift` all along.
    fn level(a: V2, b: V2, lift: f64) -> SurfaceRoad {
        let length = dist(a, b);
        road(&[a, b], &[(0.0, lift), (length, lift)], section(false))
    }

    /// The most the surface rises or falls over a metre, along lines across `-size .. size`.
    fn steepest(surface: &Surface, size: f64) -> (f64, V2) {
        let step = 0.005;
        let mut worst = (0.0, [0.0, 0.0]);
        let lines = (size / 0.9) as i32;
        for k in -lines..=lines {
            let fixed = f64::from(k) * 0.9 + 0.13;
            for vertical in [false, true] {
                let at = |x: f64| if vertical { [fixed, x] } else { [x, fixed] };
                let mut x = -size;
                let mut before = surface.height(at(x));
                while x < size {
                    x += step;
                    let h = surface.height(at(x));
                    let slope = (h - before).abs() / step;
                    if slope > worst.0 {
                        worst = (slope, at(x));
                    }
                    before = h;
                }
            }
        }
        worst
    }

    /// No cliff: a bank is at most 2 in 1, a blend over 8 m at most as steep as 1.5 of its fall.
    const MOST_SLOPE: f64 = 12.0;

    #[test]
    fn a_climbing_roads_level_has_no_cliff_on_the_inside_of_a_square_corner() {
        // A road climbing 8 in 100 that turns square: across the line that halves the turn's
        // inside, the nearest place of its middle leaps by twice the distance from the turn.
        let knots = [(0.0, 0.0), (120.0, 9.6)];
        // (Its legs have places of their own close to the turn, as a laid road's have.)
        let centre = [
            [-60.0, 0.0],
            [-1.0, 0.0],
            [0.0, 0.0],
            [0.0, -1.5],
            [0.0, -60.0],
        ];
        let surface = Surface::new(vec![road(&centre, &knots, section(false))]).unwrap();
        let step = 0.01;
        let mut steepest: f64 = 0.0;
        for k in 0..=120 {
            let fixed = -6.0 + f64::from(k) * 0.05;
            let mut before = surface.level_height([-6.0, fixed]);
            let mut x = -6.0;
            while x < 0.0 {
                x += step;
                let h = surface.level_height([x, fixed]);
                steepest = steepest.max((h - before).abs() / step);
                before = h;
            }
        }
        assert!(steepest < 0.5, "the level rises {steepest:.2} in 1");
        // On the line that halves the turn it is the mean of both legs' levels, and far enough
        // round to either side each leg's own.
        let at = |p: V2| surface.level_height(p);
        let own = |way: f64| surface.roads[0].level(way);
        assert!((at([-3.0, -3.0]) - (own(57.0) + own(63.0)) / 2.0).abs() < 1.0e-9);
        assert!((at([-5.0, -0.5]) - own(55.0)).abs() < 1.0e-9);
        assert!((at([-0.5, -5.0]) - own(65.0)).abs() < 1.0e-9);
        // Outside the turn, and on a straight road, nothing is changed.
        assert!((at([3.0, 3.0]) - own(60.0)).abs() < 1.0e-9);
        assert!((at([-20.0, 3.0]) - own(40.0)).abs() < 1.0e-9);
    }

    #[test]
    fn one_road_alone_is_the_cross_section_out_to_its_verges_exactly() {
        for (walk, ground) in [(false, GROUND), (true, GROUND), (true, 3.0), (false, 2.0)] {
            let sec = Section {
                ground: [ground, ground],
                ..section(walk)
            };
            let knots = [(0.0, 0.0), (100.0, 6.0), (200.0, -3.0)];
            let surface =
                Surface::new(vec![road(&[[0.0, 0.0], [200.0, 0.0]], &knots, sec)]).unwrap();
            let mut made = Road::default().first;
            made.sidewalks = Sidewalks {
                sides: if walk { Sides::Right } else { Sides::None },
                kerb: 150,
                kerb_angle: 100,
                width: 2000,
                look: Look::default(),
                kerb_look: None,
                left: None,
            };
            let along = Along::new(&Road::default(), &[(0.0, made)]);
            let profile = &surface.roads[0].road.profile;
            for s in [10.0, 55.5, 100.0, 147.0, 190.0] {
                let cross = along.at(s, s);
                let sec = Section {
                    walk: Section::of(&cross, sec.inner, sec.ground).walk,
                    ..sec
                };
                let surface = Surface::new(vec![SurfaceRoad {
                    sections: vec![(0.0, sec)],
                    ..surface.roads[0].road.clone()
                }])
                .unwrap();
                let level = profile.at(s) - FLAT;
                let layout = cross_section(
                    &cross,
                    Look::default(),
                    sec.inner,
                    sec.ground,
                    level,
                    None,
                    CutLand {
                        cut: LandCut::new(
                            [s, 0.0],
                            sec.inner,
                            [level; 2],
                            sec.ground,
                            Here::DEFAULT,
                        ),
                        faces: [2; 2],
                    },
                );
                // (The ground beyond the verges is the stage's land's, not the surface's.)
                let on_road = |d: f64| d >= -sec.inner[1] - 1.0e-9 && d <= sec.inner[0] + 1.0e-9;
                for pair in layout.points.windows(2) {
                    if !on_road(pair[0].0) || !on_road(pair[1].0) {
                        continue;
                    }
                    for k in 0..=6 {
                        let t = f64::from(k) / 6.0;
                        let (d, up) = (
                            pair[0].0 + (pair[1].0 - pair[0].0) * t,
                            pair[0].1 + (pair[1].1 - pair[0].1) * t,
                        );
                        let got = surface.height([s, d]);
                        assert!(
                            (got - up).abs() < 1.0e-9,
                            "walk {walk} ground {ground} way {s} offset {d}: {got} against {up}"
                        );
                    }
                }
            }
        }
    }

    fn jump_free(roads: Vec<SurfaceRoad>, what: &str, size: f64) {
        let (slope, at) = steepest(&Surface::new(roads).unwrap(), size);
        assert!(
            slope < MOST_SLOPE,
            "{what}: a slope of {slope:.1} at {at:?}"
        );
    }

    #[test]
    fn a_fork_has_no_step_at_any_angle_or_height() {
        for degrees in [5.0f64, 10.0, 20.0, 29.0] {
            for lift in [0.0, 8.0, 20.0, -8.0, -40.0] {
                let (sin, cos) = crate::math::portable::sin_cos(degrees.to_radians());
                let host = level([-150.0, 0.0], [150.0, 0.0], lift);
                // The side road runs on the host's level, then eases down to the flat ground.
                let length = 150.0;
                let arm = road(
                    &[[0.0, 0.0], [cos * length, sin * length]],
                    &[(0.0, lift), (30.0, lift), (length, lift * 0.5)],
                    section(false),
                );
                jump_free(vec![host, arm], &format!("fork {degrees} at {lift}"), 40.0);
            }
        }
    }

    #[test]
    fn a_crossroads_on_a_slope_a_crest_or_a_dip_has_no_step() {
        let shapes: [(&str, Vec<(f64, f64)>); 4] = [
            ("20 percent", vec![(0.0, -30.0), (300.0, 30.0)]),
            ("crest", vec![(0.0, 0.0), (150.0, 8.0), (300.0, 0.0)]),
            ("dip", vec![(0.0, 0.0), (150.0, -8.0), (300.0, 0.0)]),
            ("flat", vec![(0.0, 0.0), (300.0, 0.0)]),
        ];
        for (name, knots) in shapes {
            let host = road(&[[-150.0, 0.0], [150.0, 0.0]], &knots, section(false));
            let at = host.profile.at(150.0) - FLAT;
            let arm = |dir: f64| {
                road(
                    &[[0.0, 0.0], [0.0, dir * 150.0]],
                    &[(0.0, at), (150.0, at * 0.2)],
                    section(false),
                )
            };
            jump_free(vec![host.clone(), arm(1.0), arm(-1.0)], name, 40.0);
        }
    }

    #[test]
    fn the_stronger_road_is_not_moved_by_the_one_that_meets_it() {
        let host = level([-150.0, 0.0], [150.0, 0.0], 12.0);
        let arm = level([0.0, 0.0], [0.0, 150.0], 0.0);
        let alone = Surface::new(vec![host.clone()]).unwrap();
        let both = Surface::new(vec![host, arm]).unwrap();
        for x in [-30.0, -5.0, 0.0, 3.0, 25.0] {
            for y in [-4.0, -1.0, 0.0, 2.0, 4.9] {
                assert_eq!(both.height([x, y]), alone.height([x, y]));
            }
        }
        // The side road gives way to the host over its blend length, from the host's edge.
        assert_eq!(both.height([0.0, 5.0]), 12.0);
        assert!(both.height([0.0, 5.0 + DEFAULT_BLEND / 2.0]) < 12.0);
        assert!(both.height([0.0, 5.0 + DEFAULT_BLEND / 2.0]) > 0.0);
        assert_eq!(both.height([0.0, 5.0 + DEFAULT_BLEND]), 0.0);
    }

    #[test]
    fn the_host_gives_way_to_a_road_over_the_longer_of_that_roads_two_blends() {
        let with = |blend: [f64; 2]| {
            let mut arm = level([0.0, 0.0], [0.0, 150.0], 0.0);
            arm.blend = blend;
            Surface::new(vec![level([-150.0, 0.0], [150.0, 0.0], 12.0), arm]).unwrap()
        };
        // 10 m from the host's edge the host no longer shows through under a blend of 8 m, or
        // of 4 and 8 m, and still does under 20 m at either end.
        let at = |surface: &Surface| surface.height([0.0, 5.0 + 10.0]);
        assert_eq!(at(&with([8.0; 2])), 0.0);
        assert_eq!(at(&with([4.0, 8.0])), 0.0);
        assert!(at(&with([4.0, 20.0])) > 0.0);
        assert_eq!(at(&with([4.0, 20.0])), at(&with([20.0, 4.0])));
    }

    #[test]
    fn the_ground_of_a_road_ending_on_another_tapers_over_the_blend_of_that_end_only() {
        // The side road starts (its end 0) on the host; its other end is free.
        let ground = |blend: [f64; 2]| {
            let mut arm = level([0.0, 0.0], [0.0, 150.0], 0.0);
            arm.blend = blend;
            let surface =
                Surface::new(vec![level([-150.0, 0.0], [150.0, 0.0], 12.0), arm]).unwrap();
            [3.0, 6.0, 9.0].map(|way| surface.ground_at([12.0, 5.0 + way]).unwrap())
        };
        // The longer blend is the same in all three, so only the end's own taper differs.
        let both_long = ground([30.0, 30.0]);
        assert_ne!(ground([3.0, 30.0]), both_long);
        assert_eq!(ground([30.0, 3.0]), both_long);
    }

    #[test]
    fn two_roads_alongside_share_one_ground_that_meets_both_verges() {
        // The edges are 3 m apart (the verges end at 5 m).
        let (a, b) = (
            level([0.0, 0.0], [200.0, 0.0], 6.0),
            level([0.0, 13.0], [200.0, 13.0], 2.0),
        );
        let surface = Surface::new(vec![a, b]).unwrap();
        assert_eq!(surface.height([100.0, 5.0]), 6.0);
        assert_eq!(surface.height([100.0, 8.0]), 2.0);
        // The ground between them is the line from one verge to the other, never below it.
        for k in 0..=300 {
            let y = 5.0 + f64::from(k) * 0.01;
            let line = 6.0 + (2.0 - 6.0) * (y - 5.0) / 3.0;
            let h = surface.height([100.0, y]);
            assert!(h >= line - 1.0e-9, "{y}: {h} against {line}");
            assert!((h - line).abs() < 1.0e-9, "{y}: {h} against {line}");
        }
        jump_free(
            vec![
                level([0.0, 0.0], [200.0, 0.0], 6.0),
                level([0.0, 13.0], [200.0, 13.0], 2.0),
            ],
            "alongside",
            30.0,
        );
    }

    #[test]
    fn between_two_sunk_roads_the_ground_never_rises_above_the_line_between_their_verges() {
        let (a, b) = (
            level([0.0, 0.0], [200.0, 0.0], -6.0),
            level([0.0, 13.0], [200.0, 13.0], -2.0),
        );
        let surface = Surface::new(vec![a, b]).unwrap();
        for k in 0..=300 {
            let y = 5.0 + f64::from(k) * 0.01;
            let line = -6.0 + 4.0 * (y - 5.0) / 3.0;
            let h = surface.height([100.0, y]);
            assert!(h <= line + 1.0e-9, "{y}: {h} against {line}");
        }
    }

    #[test]
    fn the_ground_beyond_every_road_is_the_flat_ground() {
        let surface = Surface::new(vec![level([0.0, 0.0], [100.0, 0.0], 10.0)]).unwrap();
        assert_eq!(surface.height([50.0, 5.0 + GROUND + 1.0]), 0.0);
        assert!(surface.height([50.0, 5.0 + GROUND]).abs() < 1.0e-9);
        assert_eq!(surface.height([-200.0, 0.0]), 0.0);
    }

    #[test]
    fn a_road_without_places_or_a_section_is_refused() {
        let mut bad = level([0.0, 0.0], [10.0, 0.0], 0.0);
        bad.sections.clear();
        assert!(Surface::new(vec![bad]).is_err());
        let mut bad = level([0.0, 0.0], [10.0, 0.0], 0.0);
        bad.centre.truncate(1);
        assert!(Surface::new(vec![bad]).is_err());
    }
}
