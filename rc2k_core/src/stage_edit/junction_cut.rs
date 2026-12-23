//! Cutting the faces of a junction's middle piece where the picture they show asks for it.
//!
//! A place made on an edge of one face is a corner of every face that has the edge, so the piece
//! stays one sheet whatever its faces are cut by.

use std::collections::BTreeMap;

use super::junction_piece::{At, Face, Piece, What};
use super::junction_strips::Shows;
use super::road_line::{V2, dist};

/// How near one another two places made on one edge are one place, in metres.
const SAME_PLACE: f64 = 0.02;
/// How often the part of an edge where a line crosses it is halved to find the place.
const CROSSING_STEPS: usize = 24;
/// Twice the area under which three corners lie on one line, in square metres.
const ON_A_LINE: f64 = 1.0e-3;

/// An edge of the piece as it was before it was cut: its corners, the lower number first.
pub(super) type Edge = (usize, usize);

/// A face of a piece that is being cut.
#[derive(Clone, Debug)]
pub(super) struct Outline {
    /// Its corners round it.
    pub ring: Vec<At>,
    pub what: What,
    pub shows: Shows,
    /// Whether it is a face of the piece as it was.
    whole: bool,
}

impl Outline {
    pub fn new(ring: Vec<At>, what: What, shows: Shows) -> Self {
        Self {
            ring,
            what,
            shows,
            whole: false,
        }
    }
}

/// A piece whose faces are being cut.
pub(super) struct Cutter {
    piece: Piece,
    pub faces: Vec<Outline>,
    /// The places made on each edge, with how far along it from its first corner each is.
    made: BTreeMap<Edge, Vec<(f64, usize)>>,
    /// The edge each place was made on, and how far along it.
    on: BTreeMap<usize, (Edge, f64)>,
    /// The edges no place is made on: the roads outside the piece have them as they are.
    fixed: Vec<Edge>,
}

fn ordered(a: usize, b: usize) -> Edge {
    (a.min(b), a.max(b))
}

/// Twice the area of the triangle `a`, `b`, `c`, signed by the way round it.
fn area(a: V2, b: V2, c: V2) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])
}

/// Where between 0 and 1 `off` changes its sign (it does between the two; not evenly along a road
/// that bends).
fn crossing(off: impl Fn(f64) -> f64) -> f64 {
    let at_start = off(0.0);
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..CROSSING_STEPS {
        let middle = (low + high) / 2.0;
        if (off(middle) < 0.0) == (at_start < 0.0) {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low + high) / 2.0
}

impl Cutter {
    /// `piece` before any cut; no place is made on the edges between the corners at `fixed`.
    pub fn new(piece: &Piece, fixed: &[[V2; 2]]) -> Self {
        let mut piece = piece.clone();
        let faces = std::mem::take(&mut piece.faces)
            .iter()
            .map(|face| {
                let [a, b, d, c] = face.at;
                let ring = if face.is_triangle() {
                    vec![a, b, d]
                } else {
                    vec![a, b, c, d]
                };
                Outline {
                    ring,
                    what: face.what,
                    shows: Shows::Road,
                    whole: true,
                }
            })
            .collect();
        let number = |p: V2| piece.points.iter().position(|&q| dist(q, p) < SAME_PLACE);
        let fixed = fixed
            .iter()
            .filter_map(|&[a, b]| Some(ordered(number(a)?, number(b)?)))
            .collect();
        Self {
            piece,
            faces,
            made: BTreeMap::new(),
            on: BTreeMap::new(),
            fixed,
        }
    }

    /// Whether a face reaches a mouth of the piece.
    pub fn at_mouth(&self, face: &Outline) -> bool {
        face.ring
            .iter()
            .any(|c| self.piece.mouth.contains_key(&c.point))
    }

    pub fn place(&self, point: usize) -> V2 {
        self.piece.points[point]
    }

    /// The uncut edge the part of an edge between `a` and `b` is of, with how far along it the two
    /// are.
    fn edge_of(&self, a: usize, b: usize) -> (Edge, f64, f64) {
        let along = |edge: Edge, p: usize| {
            if p == edge.0 {
                Some(0.0)
            } else if p == edge.1 {
                Some(1.0)
            } else {
                self.on.get(&p).filter(|on| on.0 == edge).map(|on| on.1)
            }
        };
        [a, b]
            .iter()
            .filter_map(|p| self.on.get(p))
            .find_map(|&(edge, _)| Some((edge, along(edge, a)?, along(edge, b)?)))
            .unwrap_or_else(|| {
                let edge = ordered(a, b);
                if edge.0 == a {
                    (edge, 0.0, 1.0)
                } else {
                    (edge, 1.0, 0.0)
                }
            })
    }

    /// The corner `t` of the way from `a` to `b`.
    pub fn between(&mut self, a: At, b: At, t: f64) -> At {
        let (edge, from, to) = self.edge_of(a.point, b.point);
        let along = from + (to - from) * t;
        let (p, q) = (self.place(edge.0), self.place(edge.1));
        let near = SAME_PLACE / dist(p, q).max(SAME_PLACE);
        let made = self.made.entry(edge).or_default();
        let point = match made.iter().find(|m| (m.0 - along).abs() <= near) {
            Some(&(_, point)) => point,
            None => {
                let point = self.piece.points.len();
                self.piece
                    .points
                    .push([p[0] + (q[0] - p[0]) * along, p[1] + (q[1] - p[1]) * along]);
                self.piece.lifts.push(None);
                made.push((along, point));
                self.on.insert(point, (edge, along));
                // (A place on the line across a mouth is in the mouth.)
                let mouth = &mut self.piece.mouth;
                if mouth.contains_key(&edge.0) && mouth.contains_key(&edge.1) {
                    mouth.insert(point, 0.0);
                }
                point
            }
        };
        mixed(a, b, t, point)
    }

    /// The outline `ring` (no corner of it bent in) cut where `off` is 0: the parts on either side
    /// of the line, or the outline alone where the line does not cross it. A corner within `clear`
    /// of the line is on it.
    fn cut_ring(&mut self, ring: Vec<At>, clear: f64, off: impl Fn(V2) -> f64) -> Vec<Vec<At>> {
        let offs: Vec<f64> = ring.iter().map(|c| off(self.place(c.point))).collect();
        if !(offs.iter().any(|&d| d > clear) && offs.iter().any(|&d| d < -clear)) {
            return vec![ring];
        }
        let mut parts = [Vec::new(), Vec::new()];
        let mut put = |part: usize, c: At| {
            let part: &mut Vec<At> = &mut parts[part];
            if part.iter().all(|have| have.point != c.point) {
                part.push(c);
            }
        };
        for k in 0..ring.len() {
            let next = (k + 1) % ring.len();
            let (a, b) = (ring[k], ring[next]);
            if offs[k] <= clear {
                put(0, a);
            }
            if offs[k] >= -clear {
                put(1, a);
            }
            let crosses = (offs[k] > clear && offs[next] < -clear)
                || (offs[k] < -clear && offs[next] > clear);
            if !crosses {
                continue;
            }
            let (p, q) = (self.place(a.point), self.place(b.point));
            let t = crossing(|t| off([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]));
            let c = if !self.fixed.contains(&ordered(a.point, b.point)) {
                self.between(a, b, t)
            } else if t < 0.5 {
                a
            } else {
                b
            };
            put(0, c);
            put(1, c);
        }
        parts.into_iter().filter(|part| part.len() > 2).collect()
    }

    /// Each face `at` gives lines for cut where `off` (a place, for the face) has the value of one
    /// of them, as `cut_ring` does.
    pub fn cut(
        &mut self,
        clear: f64,
        off: impl Fn(What, V2) -> f64,
        at: impl Fn(&Self, &Outline) -> Vec<f64>,
    ) {
        for face in std::mem::take(&mut self.faces) {
            let (what, shows) = (face.what, face.shows);
            let mut parts = vec![face.ring.clone()];
            for line in at(self, &face) {
                parts = parts
                    .into_iter()
                    .flat_map(|ring| self.cut_ring(ring, clear, |p| off(what, p) - line))
                    .collect();
            }
            if parts.len() == 1 {
                self.faces.push(face);
            } else {
                self.faces.extend(
                    parts
                        .into_iter()
                        .map(|ring| Outline::new(ring, what, shows)),
                );
            }
        }
    }

    /// Each outline with the places made on its edges as corners of it.
    pub fn join(&mut self) {
        let faces = std::mem::take(&mut self.faces);
        self.faces = faces
            .into_iter()
            .map(|face| {
                let ring = &face.ring;
                let mut out = Vec::with_capacity(ring.len());
                for k in 0..ring.len() {
                    let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
                    out.push(a);
                    let (edge, from, to) = self.edge_of(a.point, b.point);
                    let mut inside: Vec<(f64, usize)> = self
                        .made
                        .get(&edge)
                        .into_iter()
                        .flatten()
                        .map(|&(along, point)| ((along - from) / (to - from), point))
                        .filter(|&(t, point)| {
                            t > 0.0 && t < 1.0 && point != a.point && point != b.point
                        })
                        .collect();
                    inside.sort_by(|x, y| x.0.total_cmp(&y.0));
                    out.extend(inside.into_iter().map(|(t, point)| mixed(a, b, t, point)));
                }
                Outline {
                    whole: face.whole && out.len() == ring.len(),
                    ring: out,
                    ..face
                }
            })
            .collect();
    }

    /// The piece with its faces as they are now, what each shows, and the edge each place made is
    /// on with how far along it the place is.
    pub fn finish(mut self) -> (Piece, Vec<Shows>, BTreeMap<usize, (Edge, f64)>) {
        self.join();
        let mut shows = Vec::new();
        for face in &self.faces {
            let laid = match face.ring[..] {
                [a, b, c, d] if face.whole => vec![[a, b, d, c]],
                _ => laid(&self.piece.points, &face.ring),
            };
            let what = face.what;
            shows.extend(laid.iter().map(|_| face.shows));
            self.piece
                .faces
                .extend(laid.into_iter().map(|at| Face { at, what }));
        }
        (self.piece, shows, self.on)
    }
}

/// The corner at the place `point`, `t` of the way from `a` to `b`.
fn mixed(a: At, b: At, t: f64, point: usize) -> At {
    let mix = |a: f64, b: f64| a + (b - a) * t;
    At {
        point,
        fade: mix(a.fade, b.fade),
        across: mix(a.across, b.across),
        along: mix(a.along, b.along),
    }
}

/// The corners of the faces that lay the outline `ring` (none of its corners bent in, some on a
/// line between their neighbours): one face where it has three or four corners, else the triangles
/// between its corners whose thinnest is the least thin.
fn laid(points: &[V2], ring: &[At]) -> Vec<[At; 4]> {
    let place = |k: usize| points[ring[k].point];
    // How far a triangle is from being a line: its height over its longest side.
    let shape = |i: usize, j: usize, k: usize| -> f64 {
        let [p, q, r] = [i, j, k].map(place);
        let longest = [(p, q), (q, r), (r, p)]
            .iter()
            .map(|(a, b)| (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2))
            .fold(0.0, f64::max);
        area(p, q, r).abs() / longest.max(SAME_PLACE * SAME_PLACE)
    };
    let n = ring.len();
    let bent =
        |k: usize| area(place((k + n - 1) % n), place(k), place((k + 1) % n)).abs() > ON_A_LINE;
    match *ring {
        [a, b, c] => return vec![[a, b, c, c]],
        [a, b, c, d] if (0..4).all(bent) => return vec![[a, b, d, c]],
        _ => {}
    }
    // The best way to lay the part of the outline from corner `i` to corner `k`: how thin its
    // thinnest triangle is, and the corner that makes the triangle on the line between the two.
    let mut best = vec![vec![(f64::INFINITY, 0); n]; n];
    for apart in 2..n {
        for i in 0..n - apart {
            let k = i + apart;
            best[i][k] = (i + 1..k)
                .map(|j| (shape(i, j, k).min(best[i][j].0).min(best[j][k].0), j))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap_or((0.0, i + 1));
        }
    }
    let mut out = Vec::new();
    let mut parts = vec![(0, n - 1)];
    while let Some((i, k)) = parts.pop() {
        if k - i < 2 {
            continue;
        }
        let j = best[i][k].1;
        out.push([ring[i], ring[j], ring[k], ring[k]]);
        parts.extend([(i, j), (j, k)]);
    }
    out
}
