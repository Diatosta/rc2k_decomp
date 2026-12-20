//! The rounded corners of the patch junctions, as geometry of the plan (in metres).
//!
//! Where two roads leave a junction side by side, their edges meet at a corner point `V` and run
//! away from it along two directions (the *legs*), the corner between them being less than a
//! straight angle. The corner is rounded by an arc of the kerb radius about a centre `C` that is
//! that far from both edges; the road surface between the edges and the arc (the *fill*) is laid
//! as road, and every band beyond the road's edge (a kerb, a sidewalk, a verge) goes round the arc
//! by its own distance from the edge. A narrow corner (a fork's gore) ends in a rounded nose: its
//! arc reaches no further along the edges than `MOST_NOSE_REACH`, and it is never sharper than
//! `LEAST_NOSE`, so no sliver of anything is left between two road edges that run almost together.
//!
//! The fill is laid in two halves, one beside each leg, meeting along the bisector (a narrow
//! corner's in one piece, so that no face has a corner of less than half its angle). A band's
//! pieces lie between the lines from `C` through the arc's vertices.
//!
//! A place of a corner is told along each leg's picture by `Corner::along`: how far round the arc
//! from that leg's tangent point (`T`), and how deep in from the arc. The road's (or the band's)
//! picture runs round the arc as the road's edge does, so it is neither squeezed nor mirrored.

#[cfg(test)]
use super::road_line::dist;
use super::road_line::{V2, sub};
use crate::math::portable;

/// A corner wider than a straight angle less this, in radians, is no corner.
const STRAIGHT: f64 = 0.05;
/// How far a chord of an arc may lie from the circle, in metres.
const SAG: f64 = 0.15;
/// The most chords an arc has.
const MOST_CHORDS: usize = 16;
/// The shortest a chord of an arc is cut to, in metres.
pub(super) const LEAST_CHORD: f64 = 0.3;
/// An arc that cuts off less of the sharp corner than this, in metres, is not laid (the corner
/// stays sharp: the fill would be a sliver).
const LEAST_ARC_CUT: f64 = 0.12;
/// The furthest a rounded corner reaches along an edge from the corner point, in metres: a narrow
/// corner's radius is made smaller so that its nose ends no further than this.
pub(super) const MOST_NOSE_REACH: f64 = 12.0;
/// The least radius of a narrow corner's nose, in metres: the two roads' edges are this far apart
/// twice over where the nose begins, so no thinner strip is left between them.
pub(super) const LEAST_NOSE: f64 = 0.2;
/// A corner narrower than this, in radians, is a fork's gore: it has a nose even where its kerb
/// radius is none.
const NARROW: f64 = 0.7;
/// The furthest a wide corner's arc is drawn out along the edges for it to cut off enough, in
/// kerb radii.
const WIDE_REACH: f64 = 2.0;
/// A band whose arc's radius would be less than this, in metres, ends at the arc's centre.
const LEAST_BAND_RADIUS: f64 = 0.5;
/// A rounded corner.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Corner {
    /// The corner point, where the two edges meet.
    pub v: V2,
    /// The directions the two edges run away from the corner point (unit).
    pub legs: [V2; 2],
    /// The arc's centre and radius.
    pub centre: V2,
    pub radius: f64,
    /// The arc's vertices from the first leg's tangent point to the second's, and the angle of each
    /// from the first (radians, 0 to `sweep`).
    pub arc: Vec<V2>,
    pub angles: Vec<f64>,
    /// How far the arc turns, in radians (a straight angle less the corner's).
    pub sweep: f64,
    /// The number of the arc's vertex at its middle (on the bisector).
    pub middle: usize,
    /// Which way the arc turns from the first leg to the second (+1 counter-clockwise in x, z).
    turn: f64,
    /// From the centre to the first tangent point (the radius long): the arc is this turned.
    start: V2,
    /// Whether the arc is fitted to edges that bend (its tangent points are where it touches
    /// them, not on straight legs from the corner point).
    pub fitted: bool,
    /// The way into the bands (away from the road) at each tangent point, where it is not towards
    /// the centre: the road's own cut there, so that the bands round the arc meet the road's own.
    across: [Option<V2>; 2],
}

/// A piece of a corner: its outline (either way round) and the leg along whose picture it is laid
/// (none: a narrow corner's fill, laid along the road that comes first).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Piece {
    pub ring: Vec<V2>,
    pub leg: Option<usize>,
}

fn add(a: V2, b: V2) -> V2 {
    [a[0] + b[0], a[1] + b[1]]
}

fn scale(a: V2, k: f64) -> V2 {
    [a[0] * k, a[1] * k]
}

fn dot(a: V2, b: V2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross(a: V2, b: V2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn length(a: V2) -> f64 {
    dot(a, a).sqrt()
}

/// `a` turned by `angle` radians counter-clockwise.
fn turned(a: V2, angle: f64) -> V2 {
    let (s, c) = portable::sin_cos(angle);
    [a[0] * c - a[1] * s, a[0] * s + a[1] * c]
}

/// The angle between two unit directions, in radians (0 to a straight angle).
fn between(a: V2, b: V2) -> f64 {
    portable::atan2(cross(a, b).abs(), dot(a, b))
}

impl Corner {
    /// The corner at `v` between the edges running along the unit directions `legs`, rounded by
    /// `radius` metres, the edges running at least `room` metres from `v` before anything else
    /// stops them; `kerbed` where a leg has a kerb (a sidewalk) on the corner's side. None where
    /// there is no corner to round (a straight or wider angle, or an arc that would cut off a sliver
    /// only).
    pub(super) fn new(
        v: V2,
        legs: [V2; 2],
        radius: f64,
        room: [f64; 2],
        kerbed: bool,
    ) -> Option<Corner> {
        let opening = between(legs[0], legs[1]);
        if !(1.0e-6..std::f64::consts::PI - STRAIGHT).contains(&opening) {
            return None;
        }
        let tan_half = portable::tan(opening / 2.0);
        let sin_half = portable::sin(opening / 2.0);
        let sweep = std::f64::consts::PI - opening;
        let cut_of = |r: f64| r * (1.0 / portable::cos(sweep / 2.0) - 1.0);
        let mut r = radius.max(0.0);
        if opening < NARROW {
            r = r.max(LEAST_NOSE);
        }
        if kerbed && r > 0.0 && opening > std::f64::consts::FRAC_PI_2 {
            // A wide corner with a kerb round it: its arc reaches along the edges at least as far
            // as a square corner's of the radius would, and cuts off at least the least an arc
            // may, else the corner is rounded by a hair and the legs' kerbs cross one another by
            // the corner point.
            r = r.max(radius * tan_half);
            if cut_of(r) < LEAST_ARC_CUT {
                // (No further along the edges than `WIDE_REACH` radii: a longer arc would run past
                // the legs' tiles.)
                r = (LEAST_ARC_CUT / (1.0 / portable::cos(sweep / 2.0) - 1.0))
                    .min(WIDE_REACH * radius * tan_half);
            }
        }
        // No further along either edge than the nose may reach and the edges run.
        let reach = MOST_NOSE_REACH.min(room[0]).min(room[1]);
        r = r.min(reach * tan_half);
        if r <= 0.0 || cut_of(r) < LEAST_ARC_CUT {
            return None;
        }
        let bisector = {
            let b = add(legs[0], legs[1]);
            scale(b, 1.0 / length(b))
        };
        let centre = add(v, scale(bisector, r / sin_half));
        let first = add(v, scale(legs[0], r / tan_half));
        let from = sub(first, centre);
        // The arc turns from the first leg's tangent point towards the corner point.
        let turn = if cross(from, sub(v, centre)) >= 0.0 {
            1.0
        } else {
            -1.0
        };
        let mut chords = 2;
        while chords < MOST_CHORDS
            && r * (1.0 - portable::cos(sweep / (2 * chords) as f64)) > SAG
            && 2.0 * r * portable::sin(sweep / (2 * (chords + 2)) as f64) >= LEAST_CHORD
        {
            chords += 2;
        }
        let angles: Vec<f64> = (0..=chords)
            .map(|k| sweep * k as f64 / chords as f64)
            .collect();
        let mut corner = Corner {
            v,
            legs,
            centre,
            radius: r,
            arc: Vec::new(),
            angles,
            sweep,
            middle: chords / 2,
            turn,
            start: sub(first, centre),
            fitted: false,
            across: [None; 2],
        };
        corner.arc = corner.angles.iter().map(|&a| corner.on_arc(a)).collect();
        corner.arc[0] = first;
        let last = corner.arc.len() - 1;
        corner.arc[last] = add(v, scale(legs[1], r / tan_half));
        Some(corner)
    }

    /// The place on the arc at `angle` radians from the first tangent point.
    fn on_arc(&self, angle: f64) -> V2 {
        add(self.centre, turned(self.start, self.turn * angle))
    }

    /// The corner at `v` rounded by the arc of `radius` about `centre` that touches the two edges
    /// at `tangents` (edges that bend: the arc is fitted to them, not to straight legs), the edges
    /// running on from there along `legs`. None where the arc turns by no more than a straight
    /// angle's corner would or by a straight angle or more.
    pub(super) fn fitted(
        v: V2,
        legs: [V2; 2],
        centre: V2,
        radius: f64,
        tangents: [V2; 2],
    ) -> Option<Corner> {
        let (a, b) = (sub(tangents[0], centre), sub(tangents[1], centre));
        let sweep = between(a, b);
        if !(STRAIGHT..std::f64::consts::PI - 1.0e-6).contains(&sweep) || radius <= 0.0 {
            return None;
        }
        let turn = if cross(a, b) >= 0.0 { 1.0 } else { -1.0 };
        let mut chords = 2;
        while chords < MOST_CHORDS
            && radius * (1.0 - portable::cos(sweep / (2 * chords) as f64)) > SAG
            && 2.0 * radius * portable::sin(sweep / (2 * (chords + 2)) as f64) >= LEAST_CHORD
        {
            chords += 2;
        }
        let angles: Vec<f64> = (0..=chords)
            .map(|k| sweep * k as f64 / chords as f64)
            .collect();
        let mut corner = Corner {
            v,
            legs,
            centre,
            radius,
            arc: Vec::new(),
            angles,
            sweep,
            middle: chords / 2,
            turn,
            start: scale(a, radius / length(a)),
            fitted: true,
            across: [None; 2],
        };
        corner.arc = corner.angles.iter().map(|&a| corner.on_arc(a)).collect();
        let last = corner.arc.len() - 1;
        corner.arc[0] = tangents[0];
        corner.arc[last] = tangents[1];
        Some(corner)
    }

    /// How far the arc's tangent points are from the corner point, in metres.
    pub(super) fn reach(&self) -> f64 {
        self.radius / portable::tan((std::f64::consts::PI - self.sweep) / 2.0)
    }

    /// The tangent point of leg `leg`.
    pub(super) fn tangent(&self, leg: usize) -> V2 {
        if leg == 0 {
            self.arc[0]
        } else {
            self.arc[self.arc.len() - 1]
        }
    }

    /// The arc made to end at `ends` (each a place on its leg's edge as laid, near the tangent
    /// point): a road's edge that bends a little, or a corner of its faces near the tangent point,
    /// is met there.
    pub(super) fn end_at(&mut self, ends: [V2; 2]) {
        let last = self.arc.len() - 1;
        self.arc[0] = ends[0];
        self.arc[last] = ends[1];
    }

    /// The bands leave the arc's ends along `ways` (unit, away from the road), the roads' own cuts
    /// there, not towards the centre.
    pub(super) fn bands_across(&mut self, ways: [V2; 2]) {
        self.across = ways.map(Some);
    }

    /// The direction from the corner's centre to leg `leg`'s tangent point: square to the leg's
    /// edge, into its road.
    pub(super) fn inward(&self, leg: usize) -> V2 {
        scale(sub(self.tangent(leg), self.centre), 1.0 / self.radius)
    }

    /// The outlines of the fill between the roads' edges and the arc, each with the leg whose
    /// picture it shows: a fan of pieces from the corner point, one to each chord of the arc, each
    /// along the leg whose half of the arc its chord is in. A narrow corner's fill is one piece,
    /// shown along the first leg, as its fan's pieces would have corners at the corner point
    /// thinner than a face may have. The edges from the corner point to the tangent points are
    /// left to the caller to follow the roads' laid edges: the piece at each tangent point ends at
    /// the corner point (after the arc's first vertices, or before its last), the caller adding
    /// the edge's corners between them.
    pub(super) fn fill(&self) -> Vec<Piece> {
        if self.is_narrow() {
            let mut ring = self.arc.clone();
            ring.push(self.v);
            return vec![Piece { ring, leg: None }];
        }
        (0..self.arc.len() - 1)
            .map(|k| Piece {
                ring: vec![self.arc[k], self.arc[k + 1], self.v],
                leg: Some(usize::from(k >= self.middle)),
            })
            .collect()
    }

    /// Vertices added to the arc at the lengths `lengths` (metres round it) from leg `leg`'s
    /// tangent point, within that leg's half: the pieces are cut there (where a picture's row
    /// ends). A length within `LEAST_CHORD` of a vertex moves that vertex there instead, unless
    /// it is a tangent point or the middle, which stay.
    pub(super) fn split(&mut self, leg: usize, lengths: &[f64]) {
        let half = self.sweep / 2.0;
        let least = LEAST_CHORD / self.radius;
        for &l in lengths {
            let along = l / self.radius;
            if !(least..=half - least).contains(&along) {
                continue;
            }
            let angle = if leg == 0 { along } else { self.sweep - along };
            let last = self.angles.len() - 1;
            let movable = |i: usize| i != 0 && i != last && i != self.middle;
            let near = (0..self.angles.len())
                .filter(|&i| (self.angles[i] - angle).abs() < least)
                .min_by(|&a, &b| {
                    (self.angles[a] - angle)
                        .abs()
                        .total_cmp(&(self.angles[b] - angle).abs())
                });
            match near {
                Some(i) if movable(i) => self.angles[i] = angle,
                Some(_) => {}
                None => {
                    let k = self.angles.partition_point(|&a| a < angle);
                    self.angles.insert(k, angle);
                    if k <= self.middle {
                        self.middle += 1;
                    }
                }
            }
        }
        let ends = [self.arc[0], self.arc[self.arc.len() - 1]];
        self.arc = self.angles.iter().map(|&a| self.on_arc(a)).collect();
        self.end_at(ends);
    }

    /// Whether the corner is a fork's gore (narrower than `NARROW`).
    pub(super) fn is_narrow(&self) -> bool {
        std::f64::consts::PI - self.sweep < NARROW
    }

    /// The pieces of a band that goes round the arc from `from` to `to` metres beyond the road's
    /// edge (at the first leg's tangent point the first of each pair, at the second's the second,
    /// eased between them round the arc). Where the band's far line would have a radius under
    /// `LEAST_BAND_RADIUS` it ends at the arc's centre; a band the arc leaves no room for has no
    /// pieces.
    pub(super) fn band_pieces(&self, from: [f64; 2], to: [f64; 2]) -> Vec<Piece> {
        let last = self.arc.len() - 1;
        let at = |k: usize, offsets: [f64; 2]| -> V2 {
            let share = self.angles[k] / self.sweep;
            let o = offsets[0] + (offsets[1] - offsets[0]) * share;
            if self.radius - o < LEAST_BAND_RADIUS {
                return self.centre;
            }
            let towards = sub(self.centre, self.arc[k]);
            let way = match k {
                0 => self.across[0],
                k if k == last => self.across[1],
                _ => None,
            }
            .unwrap_or_else(|| scale(towards, 1.0 / length(towards)));
            add(self.arc[k], scale(way, o))
        };
        let mut out = Vec::new();
        for k in 0..self.arc.len() - 1 {
            let (n0, n1) = (at(k, from), at(k + 1, from));
            if n0 == self.centre && n1 == self.centre {
                continue;
            }
            let (f0, f1) = (at(k, to), at(k + 1, to));
            let mut ring = vec![n0, n1, f1, f0];
            ring.dedup();
            if ring.len() > 1 && ring[0] == ring[ring.len() - 1] {
                ring.pop();
            }
            if ring.len() < 3 {
                continue;
            }
            out.push(Piece {
                ring,
                leg: Some(usize::from(k >= self.middle)),
            });
        }
        out
    }

    /// Where `p` lies along leg `leg`'s picture: how far round the arc from the leg's tangent
    /// point (metres, none before it), and how far from the arc towards the corner point (into the
    /// road; negative: beyond the edge, into the bands).
    pub(super) fn along(&self, leg: usize, p: V2) -> (f64, f64) {
        let from = sub(self.tangent(leg), self.centre);
        let to = sub(p, self.centre);
        let sense = if leg == 0 { self.turn } else { -self.turn };
        let angle = portable::atan2(sense * cross(from, to), dot(from, to));
        (self.radius * angle.max(0.0), length(to) - self.radius)
    }

    /// The place that `p` stands for on leg `leg`'s road as if the arc were that road's straight
    /// edge: from the tangent point along the edge towards the corner point by how far round the
    /// arc `p` is, and as far in from the edge (or out beyond it) as `p` is from the arc. Depths
    /// into the road are taken no further than `most_in`.
    pub(super) fn unrolled(&self, leg: usize, p: V2, most_in: f64) -> V2 {
        let (round, depth) = self.along(leg, p);
        let depth = depth.min(most_in);
        let back = scale(self.legs[leg], -1.0);
        add(
            add(self.tangent(leg), scale(back, round)),
            scale(self.inward(leg), depth),
        )
    }

    /// The place that `p` stands for on leg `leg`'s road as if the arc's chord from `from` to
    /// `to` were that road's straight edge: the chord's ends where they are unrolled to, and `p`
    /// as far along the chord and as far off it (towards the corner point: into the road) as it
    /// lies, no further in than `most_in`. A piece between the chord and the corner point is
    /// neither squeezed nor sheared so, and the edge of the road's picture lies along the chord.
    pub(super) fn by_chord(&self, leg: usize, (from, to): (V2, V2), p: V2, most_in: f64) -> V2 {
        let (a, b) = (
            self.unrolled(leg, from, most_in),
            self.unrolled(leg, to, most_in),
        );
        let chord = sub(to, from);
        let long = length(chord);
        if long <= 0.0 {
            return a;
        }
        let way = scale(chord, 1.0 / long);
        let g = sub(p, from);
        let side = if cross(way, sub(self.v, from)) < 0.0 {
            -1.0
        } else {
            1.0
        };
        let off = (side * cross(way, g)).min(most_in);
        add(
            add(a, scale(sub(b, a), dot(g, way) / long)),
            scale(self.inward(leg), off),
        )
    }

    /// The place of leg `leg`'s road beside the middle of the arc's chord from `from` to `to`,
    /// as `by_chord` tells places, `inside` metres in from the road's edge.
    pub(super) fn beside_chord(&self, leg: usize, (from, to): (V2, V2), inside: f64) -> V2 {
        let middle = scale(add(from, to), 0.5);
        add(
            self.by_chord(leg, (from, to), middle, 0.0),
            scale(self.inward(leg), inside),
        )
    }

    /// The share of the way round the arc from the first leg to the second that `p` is at (0 to 1).
    pub(super) fn share(&self, p: V2) -> f64 {
        (self.along(0, p).0 / (self.radius * self.sweep)).clamp(0.0, 1.0)
    }

    /// The length of the arc from leg `leg`'s tangent point to its middle, in metres.
    #[cfg(test)]
    fn half_length(&self) -> f64 {
        self.radius * self.sweep / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shoelace(ring: &[V2]) -> f64 {
        let n = ring.len();
        (0..n)
            .map(|k| cross(ring[k], ring[(k + 1) % n]))
            .sum::<f64>()
            / 2.0
    }

    fn unit_at(degrees: f64) -> V2 {
        let (s, c) = portable::sin_cos(degrees.to_radians());
        [c, s]
    }

    #[test]
    fn a_fitted_corner_has_the_arc_it_is_given_between_its_tangent_points() {
        // The square corner's arc, given as fitted: the same arc, and marked fitted.
        let c = Corner::fitted(
            [0.0, 0.0],
            [[1.0, 0.0], [0.0, 1.0]],
            [3.0, 3.0],
            3.0,
            [[3.0, 0.0], [0.0, 3.0]],
        )
        .unwrap();
        assert!(c.fitted);
        assert_eq!(c.tangent(0), [3.0, 0.0]);
        assert_eq!(c.tangent(1), [0.0, 3.0]);
        for p in &c.arc {
            assert!((dist(*p, c.centre) - 3.0).abs() < 1.0e-9);
        }
        assert_eq!(c.arc.len() % 2, 1);
        // Tangent points opposite each other about the centre make no corner.
        assert!(
            Corner::fitted(
                [0.0, 0.0],
                [[1.0, 0.0], [-1.0, 0.0]],
                [0.0, 3.0],
                3.0,
                [[3.0, 3.0], [-3.0, 3.0]],
            )
            .is_none()
        );
    }

    #[test]
    fn a_square_corner_is_rounded_by_its_radius_and_its_fill_is_the_area_the_arc_cuts_off() {
        let c = Corner::new([0.0, 0.0], [[1.0, 0.0], [0.0, 1.0]], 3.0, [50.0; 2], false).unwrap();
        assert!((c.centre[0] - 3.0).abs() < 1.0e-9 && (c.centre[1] - 3.0).abs() < 1.0e-9);
        assert!((dist(c.tangent(0), [3.0, 0.0])) < 1.0e-9);
        assert!((dist(c.tangent(1), [0.0, 3.0])) < 1.0e-9);
        for p in &c.arc {
            assert!((dist(*p, c.centre) - 3.0).abs() < 1.0e-9);
        }
        // An even number of chords, the middle on the bisector, none sagging more than allowed.
        assert_eq!(c.arc.len() % 2, 1);
        let m = c.arc[c.middle];
        assert!((m[0] - m[1]).abs() < 1.0e-9);
        // The fan covers the fill: the square's corner less a quarter disc, 9 - 9 pi / 4.
        let pieces = c.fill();
        assert_eq!(pieces.len(), c.arc.len() - 1);
        let area: f64 = pieces.iter().map(|p| shoelace(&p.ring).abs()).sum();
        let fill = 9.0 - 9.0 * std::f64::consts::PI / 4.0;
        // (The chords lie inside the circle: the fill is a little more than the curved one.)
        assert!(area > fill && area < fill + 0.3, "{area} against {fill}");
        assert!(pieces.iter().all(|p| p.ring.contains(&c.v)));
        // A split puts a vertex where a picture's row ends, on the circle; the middle stays.
        let mut split = c.clone();
        split.split(0, &[0.7]);
        split.split(1, &[0.7]);
        let hit = |leg: usize| {
            split
                .arc
                .iter()
                .any(|&p| (split.along(leg, p).0 - 0.7).abs() < 1.0e-9)
        };
        assert!(hit(0) && hit(1));
        let m = split.arc[split.middle];
        assert!((m[0] - m[1]).abs() < 1.0e-9);
    }

    #[test]
    fn a_wide_corner_with_a_kerb_is_rounded_along_the_edges_at_least_by_its_radius() {
        // 147 degrees: by the kerb radius alone the arc would reach 0.9 m and cut off 13 cm.
        let legs = [unit_at(0.0), unit_at(147.0)];
        let plain = Corner::new([0.0, 0.0], legs, 3.0, [100.0; 2], false).unwrap();
        assert!(plain.reach() < 1.0);
        let kerbed = Corner::new([0.0, 0.0], legs, 3.0, [100.0; 2], true).unwrap();
        assert!((kerbed.reach() - 3.0).abs() < 1.0e-9, "{}", kerbed.reach());
        // 174 degrees: no arc of the radius cuts off enough; one drawn out (no further than twice
        // the radius along the edges) to cut off just enough is laid.
        let legs = [unit_at(0.0), unit_at(174.0)];
        assert!(Corner::new([0.0, 0.0], legs, 3.0, [100.0; 2], false).is_none());
        let kerbed = Corner::new([0.0, 0.0], legs, 3.0, [100.0; 2], true).unwrap();
        assert!(
            kerbed.reach() > 3.0 && kerbed.reach() <= 2.0 * 3.0 + 1.0e-9,
            "{}",
            kerbed.reach()
        );
        let cut = kerbed.radius * (1.0 / portable::cos(kerbed.sweep / 2.0) - 1.0);
        assert!((cut - LEAST_ARC_CUT).abs() < 1.0e-9, "{cut}");
        // No kerb radius: sharp, kerb or not.
        assert!(Corner::new([0.0, 0.0], legs, 0.0, [100.0; 2], true).is_none());
    }

    #[test]
    fn a_narrow_fork_ends_in_a_nose_no_further_than_its_reach_and_no_thinner_than_its_least() {
        for degrees in [3.0, 5.0, 10.0, 20.0, 29.0] {
            let legs = [unit_at(0.0), unit_at(degrees)];
            let c = Corner::new([0.0, 0.0], legs, 3.0, [100.0; 2], false).unwrap();
            assert!(c.reach() <= MOST_NOSE_REACH + 1.0e-9, "{degrees}");
            assert!(c.radius >= LEAST_NOSE - 1.0e-9 || c.reach() >= MOST_NOSE_REACH - 1.0e-9);
            // A fork's fill is one piece: its corner at the corner point has the whole angle.
            if degrees < 29.0 {
                assert_eq!(c.fill().len(), 1);
            }
            // Sharp corners of a fork still get a nose: a kerb radius of none.
            let sharp = Corner::new([0.0, 0.0], legs, 0.0, [100.0; 2], false).unwrap();
            assert!((sharp.radius - LEAST_NOSE).abs() < 1.0e-9, "{degrees}");
        }
        // A right angle with no kerb radius stays sharp; so does a straight angle with any.
        assert!(Corner::new([0.0, 0.0], [[1.0, 0.0], [0.0, 1.0]], 0.0, [50.0; 2], false).is_none());
        assert!(
            Corner::new([0.0, 0.0], [[1.0, 0.0], [-1.0, 0.0]], 3.0, [50.0; 2], false).is_none()
        );
        // The room along the edges keeps the arc short.
        let c = Corner::new(
            [0.0, 0.0],
            [[1.0, 0.0], [0.0, 1.0]],
            3.0,
            [2.0, 50.0],
            false,
        )
        .unwrap();
        assert!((c.reach() - 2.0).abs() < 1.0e-9);
    }

    #[test]
    fn a_band_goes_round_the_arc_by_its_own_distance_and_ends_at_the_centre_when_too_wide() {
        let c = Corner::new([0.0, 0.0], [[1.0, 0.0], [0.0, 1.0]], 3.0, [50.0; 2], false).unwrap();
        let verge = c.band_pieces([0.0, 0.0], [1.0, 1.0]);
        let area: f64 = verge.iter().map(|p| shoelace(&p.ring).abs()).sum();
        let ring = std::f64::consts::PI / 4.0 * (9.0 - 4.0);
        assert!((area - ring).abs() < 0.2, "{area} against {ring}");
        // A band wider than the radius is a fan from the centre.
        let wide = c.band_pieces([0.0, 0.0], [5.0, 5.0]);
        assert!(wide.iter().all(|p| p.ring.contains(&c.centre)));
        // Its first half lies along the first leg.
        assert_eq!(verge[0].leg, Some(0));
        assert_eq!(verge[verge.len() - 1].leg, Some(1));
    }

    #[test]
    fn a_place_of_the_corner_is_told_round_the_arc_and_in_from_it() {
        let c = Corner::new([0.0, 0.0], [[1.0, 0.0], [0.0, 1.0]], 3.0, [50.0; 2], false).unwrap();
        // The tangent point is the start; the corner point is the deepest.
        let (round, depth) = c.along(0, c.tangent(0));
        assert!(round.abs() < 1.0e-9 && depth.abs() < 1.0e-9);
        let (round, depth) = c.along(0, c.arc[c.middle]);
        assert!((round - c.half_length()).abs() < 1.0e-9 && depth.abs() < 1.0e-9);
        let (_, depth) = c.along(1, c.v);
        assert!((depth - (3.0 * 2f64.sqrt() - 3.0)).abs() < 1.0e-9);
        // Unrolled, a place on the arc is on the leg's straight edge, as far from the tangent point
        // as it is round the arc; one beyond the arc (into the band) is beyond the edge.
        let q = c.unrolled(0, c.arc[c.middle], 10.0);
        assert!((q[1]).abs() < 1.0e-9 && (q[0] - (3.0 - c.half_length())).abs() < 1.0e-9);
        let q = c.unrolled(0, add(c.tangent(0), [0.0, 0.5]), 10.0);
        assert!((q[1] - 0.5).abs() < 1.0e-9 && (q[0] - 3.0).abs() < 1.0e-9);
    }
    #[test]
    fn a_piece_laid_by_its_chord_keeps_its_shape_with_the_chord_on_the_roads_edge() {
        let c = Corner::new([0.0, 0.0], [[1.0, 0.0], [0.0, 1.0]], 3.0, [50.0; 2], false).unwrap();
        for leg in 0..2 {
            let ks = if leg == 0 {
                0..c.middle
            } else {
                c.middle..c.arc.len() - 1
            };
            for k in ks {
                let chord = (c.arc[k], c.arc[k + 1]);
                let at = |p: V2| c.by_chord(leg, chord, p, 10.0);
                let (a, b, v) = (at(chord.0), at(chord.1), at(c.v));
                // The chord's ends are where the arc's vertices are unrolled to, on the edge.
                assert!(dist(a, c.unrolled(leg, chord.0, 10.0)) < 1.0e-9);
                assert!(dist(b, c.unrolled(leg, chord.1, 10.0)) < 1.0e-9);
                // The corner point is as far off the edge, into the road, as it is off the chord,
                // and the piece is as large as it lies (but for the chord's length against the
                // arc's).
                let off = dot(sub(v, c.tangent(leg)), c.inward(leg));
                let way = scale(sub(chord.1, chord.0), 1.0 / dist(chord.0, chord.1));
                let height = cross(way, sub(c.v, chord.0)).abs();
                assert!((off - height).abs() < 1.0e-9, "{off} against {height}");
                let lies = shoelace(&[chord.0, chord.1, c.v]).abs();
                let shown = shoelace(&[a, b, v]).abs();
                assert!((shown / lies - 1.0).abs() < 0.02, "{shown} against {lies}");
            }
        }
        // No further in than the most.
        let v = c.by_chord(0, (c.arc[0], c.arc[1]), c.v, 0.25);
        assert!((dot(sub(v, c.tangent(0)), c.inward(0)) - 0.25).abs() < 1.0e-9);
    }
}
