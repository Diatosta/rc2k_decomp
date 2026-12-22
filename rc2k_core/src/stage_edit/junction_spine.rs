//! A road as it runs through a junction: its middle and the line across it at places along it,
//! straight on before the first place and after the last (a *spine*).
//!
//! A junction's arms are laid along their roads' spines, not along straight lines: an arm's edge
//! is the line a fixed way out across the road, from place to place (between two places the
//! middle and the line across move evenly, so an edge runs straight from one place's corner of it
//! to the next's, as the road's own faces have it). A spine of one place is a straight road.

use super::road_line::V2;

/// Two places nearer than this along a spine, in metres, are one.
const SAME_PLACE: f64 = 1.0e-9;
/// How far outside its two ends a place may be found on a stretch between two places, as a share
/// of the stretch (a place on the line between two stretches belongs to both).
const ON_STRETCH: f64 = 1.0e-9;
/// Lines whose directions are nearer than this (as the cross product of unit vectors) run together.
const PARALLEL: f64 = 1.0e-12;

fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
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

fn unit(a: V2) -> Option<V2> {
    let length = dot(a, a).sqrt();
    (length > SAME_PLACE).then(|| scale(a, 1.0 / length))
}

/// A road as a spine: places in the order they lie along it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Spine {
    /// How far along each place is, its middle, and the line across the road there (towards the
    /// side whose offsets are positive; as long as an offset of 1 is far).
    places: Vec<(f64, V2, V2)>,
    /// The way the road runs on before its first place and after its last (unit).
    head: V2,
    tail: V2,
}

/// A piece of a line a fixed way out across a spine: from `p` to `q` as the way along goes from
/// `from` to `to`, and on without end before `p` (`open_start`) or after `q` (`open_end`).
#[derive(Clone, Copy, Debug)]
struct Piece {
    p: V2,
    q: V2,
    from: f64,
    to: f64,
    open_start: bool,
    open_end: bool,
}

impl Piece {
    /// Whether the share `t` of the way from `p` to `q` lies on the piece.
    fn holds(&self, t: f64) -> bool {
        (self.open_start || t >= -ON_STRETCH) && (self.open_end || t <= 1.0 + ON_STRETCH)
    }
}

impl Spine {
    /// The spine through `places` (how far along, middle, line across; in the order they lie
    /// along the road), running on straight in `head` before the first and in `tail` after the
    /// last. Two places at one way along are the later of them. None without a place.
    pub(super) fn new(places: Vec<(f64, V2, V2)>, head: V2, tail: V2) -> Option<Self> {
        let mut kept: Vec<(f64, V2, V2)> = Vec::with_capacity(places.len());
        for place in places {
            match kept.last_mut() {
                Some(last) if place.0 - last.0 <= SAME_PLACE => *last = place,
                _ => kept.push(place),
            }
        }
        let head = unit(head)?;
        let tail = unit(tail)?;
        (!kept.is_empty()).then_some(Self {
            places: kept,
            head,
            tail,
        })
    }

    /// A straight road through `middle` at the way along 0, running in `way`, its line across
    /// `across`.
    #[cfg(test)]
    pub(super) fn straight(middle: V2, way: V2, across: V2) -> Option<Self> {
        Self::new(vec![(0.0, middle, across)], way, way)
    }

    /// How far along the first and the last places are.
    fn span(&self) -> (f64, f64) {
        (self.places[0].0, self.places[self.places.len() - 1].0)
    }

    /// The middle and the line across the road `s` along it.
    fn middle_across(&self, s: f64) -> (V2, V2) {
        let first = self.places[0];
        if s <= first.0 {
            return (add(first.1, scale(self.head, s - first.0)), first.2);
        }
        let last = self.places[self.places.len() - 1];
        if s >= last.0 {
            return (add(last.1, scale(self.tail, s - last.0)), last.2);
        }
        let i = self.places.partition_point(|p| p.0 <= s).max(1);
        let (a, b) = (self.places[i - 1], self.places[i]);
        let t = (s - a.0) / (b.0 - a.0);
        (
            add(a.1, scale(sub(b.1, a.1), t)),
            add(a.2, scale(sub(b.2, a.2), t)),
        )
    }

    /// The place `out` across the road (along its line across) `s` along it.
    pub(super) fn at(&self, s: f64, out: f64) -> V2 {
        let (middle, across) = self.middle_across(s);
        add(middle, scale(across, out))
    }

    /// The way the road runs `s` along it (unit; at a place, the way after it).
    pub(super) fn way(&self, s: f64) -> V2 {
        let (first, last) = self.span();
        if s < first {
            return self.head;
        }
        if s >= last {
            return self.tail;
        }
        let i = self.places.partition_point(|p| p.0 <= s).max(1);
        unit(sub(self.places[i].1, self.places[i - 1].1)).unwrap_or(self.tail)
    }

    /// The square to the road `s` along it, towards its positive offsets (unit).
    pub(super) fn square(&self, s: f64) -> V2 {
        let way = self.way(s);
        let (_, across) = self.middle_across(s);
        let square = [way[1], -way[0]];
        if dot(square, across) < 0.0 {
            scale(square, -1.0)
        } else {
            square
        }
    }

    /// The pieces of the line `out` across the road.
    fn pieces(&self, out: f64) -> Vec<Piece> {
        let corner = |&(s, middle, across): &(f64, V2, V2)| (s, add(middle, scale(across, out)));
        let corners: Vec<(f64, V2)> = self.places.iter().map(corner).collect();
        let (first, last) = (corners[0], corners[corners.len() - 1]);
        let mut out = Vec::with_capacity(corners.len() + 1);
        out.push(Piece {
            p: sub(first.1, self.head),
            q: first.1,
            from: first.0 - 1.0,
            to: first.0,
            open_start: true,
            open_end: false,
        });
        for pair in corners.windows(2) {
            out.push(Piece {
                p: pair[0].1,
                q: pair[1].1,
                from: pair[0].0,
                to: pair[1].0,
                open_start: false,
                open_end: false,
            });
        }
        out.push(Piece {
            p: last.1,
            q: add(last.1, self.tail),
            from: last.0,
            to: last.0 + 1.0,
            open_start: false,
            open_end: true,
        });
        out
    }

    /// Where the line `out` across this road and the line `other_out` across `other` cross, as
    /// how far along each (in the order along this road; a crossing at a place of either is told
    /// once).
    pub(super) fn crossings(&self, out: f64, other: &Spine, other_out: f64) -> Vec<(f64, f64)> {
        let mine = self.pieces(out);
        let theirs = other.pieces(other_out);
        let mut found: Vec<(f64, f64)> = Vec::new();
        for a in &mine {
            let d = sub(a.q, a.p);
            for b in &theirs {
                let e = sub(b.q, b.p);
                let denom = cross(d, e);
                if denom.abs() <= PARALLEL * dot(d, d).sqrt() * dot(e, e).sqrt() {
                    continue;
                }
                let g = sub(b.p, a.p);
                let (t, u) = (cross(g, e) / denom, cross(g, d) / denom);
                if a.holds(t) && b.holds(u) {
                    found.push((a.from + (a.to - a.from) * t, b.from + (b.to - b.from) * u));
                }
            }
        }
        found.sort_by(|x, y| x.0.total_cmp(&y.0));
        found.dedup_by(|x, y| (x.0 - y.0).abs() <= SAME_PLACE && (x.1 - y.1).abs() <= SAME_PLACE);
        found
    }

    /// How far along the road and how far out across it the place `p` is: of the stretches
    /// between places (and the straight runs before the first and after the last) it may lie
    /// across, the one it is the least far out on.
    pub(super) fn locate(&self, p: V2) -> (f64, f64) {
        let mut best: Option<(f64, f64)> = None;
        let mut keep = |s: f64, out: f64| {
            if best.is_none_or(|(_, o)| out.abs() < o.abs()) {
                best = Some((s, out));
            }
        };
        // The straight runs: a place along and a way out, from the end place.
        let straight = |end: (f64, V2, V2), way: V2| -> Option<(f64, f64)> {
            let g = sub(p, end.1);
            let det = cross(way, end.2);
            (det.abs() > PARALLEL).then(|| (end.0 + cross(g, end.2) / det, cross(way, g) / det))
        };
        let first = self.places[0];
        let last = self.places[self.places.len() - 1];
        if let Some((s, out)) = straight(first, self.head)
            && s <= first.0 + ON_STRETCH
        {
            keep(s, out);
        }
        if let Some((s, out)) = straight(last, self.tail)
            && s >= last.0 - ON_STRETCH
        {
            keep(s, out);
        }
        for pair in self.places.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            // p = middle(t) + across(t) out, both moving evenly with t: the line across at t
            // passes through p where cross(p - middle(t), across(t)) is 0, a quadratic in t.
            let g = sub(p, a.1);
            let dm = sub(b.1, a.1);
            let da = sub(b.2, a.2);
            let c0 = cross(g, a.2);
            let c1 = cross(g, da) - cross(dm, a.2);
            let c2 = -cross(dm, da);
            let roots: Vec<f64> = if c2.abs() <= PARALLEL * (c1.abs() + c0.abs()).max(1.0) {
                if c1.abs() <= PARALLEL {
                    Vec::new()
                } else {
                    vec![-c0 / c1]
                }
            } else {
                let disc = c1 * c1 - 4.0 * c2 * c0;
                if disc < 0.0 {
                    Vec::new()
                } else {
                    let root = disc.sqrt();
                    // (The stabler of the two forms for each root.)
                    let q = -0.5 * (c1 + c1.signum() * root);
                    let mut both = vec![q / c2];
                    if q.abs() > 0.0 {
                        both.push(c0 / q);
                    }
                    both
                }
            };
            for t in roots {
                if !(-ON_STRETCH..=1.0 + ON_STRETCH).contains(&t) {
                    continue;
                }
                let across = add(a.2, scale(da, t));
                let length2 = dot(across, across);
                if length2 <= SAME_PLACE {
                    continue;
                }
                let out = dot(sub(g, scale(dm, t)), across) / length2;
                keep(a.0 + (b.0 - a.0) * t, out);
            }
        }
        // (A place the straight runs and the stretches all miss, behind a turn, is nearest the
        // end place it lies beyond.)
        best.unwrap_or_else(|| {
            let g = sub(p, first.1);
            (first.0 + dot(g, self.head), cross(self.head, g))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: V2, b: V2) -> bool {
        (a[0] - b[0]).abs() < 1.0e-9 && (a[1] - b[1]).abs() < 1.0e-9
    }

    /// A road east along x from (0, 0), turning towards +z round a quarter circle of 10 m from
    /// x = 20, places every metre; the line across towards -z (to its right).
    fn bend() -> Spine {
        let mut places = Vec::new();
        for i in 0..=20 {
            places.push((f64::from(i), [f64::from(i), 0.0], [0.0, -1.0]));
        }
        let quarter = std::f64::consts::FRAC_PI_2 * 10.0;
        for i in 1..=15 {
            let a = f64::from(i) / 15.0 * std::f64::consts::FRAC_PI_2;
            let (sin, cos) = (crate::math::portable::sin(a), crate::math::portable::cos(a));
            places.push((
                20.0 + quarter * f64::from(i) / 15.0,
                [20.0 + 10.0 * sin, 10.0 - 10.0 * cos],
                [sin, -cos],
            ));
        }
        Spine::new(places, [1.0, 0.0], [0.0, 1.0]).unwrap()
    }

    #[test]
    fn a_straight_spine_is_a_straight_road_either_way_along() {
        let s = Spine::straight([5.0, 1.0], [1.0, 0.0], [0.0, -1.0]).unwrap();
        assert!(close(s.at(3.0, 2.0), [8.0, -1.0]));
        assert!(close(s.at(-4.0, -1.0), [1.0, 2.0]));
        let (along, out) = s.locate([1.0, 2.0]);
        assert!((along + 4.0).abs() < 1e-12 && (out + 1.0).abs() < 1e-12);
        assert_eq!(s.way(-10.0), [1.0, 0.0]);
        assert_eq!(s.square(3.0), [0.0, -1.0]);
    }

    #[test]
    fn a_place_is_found_where_it_lies_along_a_bend_and_across_it() {
        let s = bend();
        for along in [-3.0, 0.5, 12.25, 20.0, 24.0, 31.0, 40.0] {
            for out in [-4.0, 0.0, 3.0] {
                let p = s.at(along, out);
                let (a, o) = s.locate(p);
                assert!(
                    (a - along).abs() < 1e-6 && (o - out).abs() < 1e-6,
                    "{along} {out}: {a} {o}"
                );
            }
        }
    }

    #[test]
    fn lines_across_two_roads_cross_where_their_corners_lie() {
        // Two straight roads from (0, 0), east and north-east: their edges 4 m out cross where a
        // straight-line formula has them.
        let east = Spine::straight([0.0, 0.0], [1.0, 0.0], [0.0, -1.0]).unwrap();
        let a = 45f64.to_radians();
        let (sin, cos) = (crate::math::portable::sin(a), crate::math::portable::cos(a));
        let north_east = Spine::straight([0.0, 0.0], [cos, sin], [sin, -cos]).unwrap();
        // The east road's left edge (out -4) and the other's right edge (out 4).
        let found = east.crossings(-4.0, &north_east, 4.0);
        assert_eq!(found.len(), 1);
        let want = (4.0 + 4.0 * cos) / sin;
        assert!((found[0].0 - want).abs() < 1e-9 && (found[0].1 - want).abs() < 1e-9);
        // On a bend the crossing is where the bend's edge meets the other road.
        let s = bend();
        let up = Spine::straight([26.0, -50.0], [0.0, 1.0], [1.0, 0.0]).unwrap();
        let found = s.crossings(0.0, &up, 0.0);
        assert_eq!(found.len(), 1, "{found:?}");
        let p = s.at(found[0].0, 0.0);
        assert!((p[0] - 26.0).abs() < 1e-9, "{p:?}");
    }
}
