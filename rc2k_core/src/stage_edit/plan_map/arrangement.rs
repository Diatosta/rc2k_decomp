//! The map's faces from settled edges: half-edges turned around each vertex by exact angle, faces walked,
//! islands placed in the faces around them, regions' winding numbers carried across the edges.

use super::exact::cross;
use super::snap::{Piece, settle};
use super::{COORD_LIMIT, Edge, Face, MAX_SEGMENTS, PlanError, PlanMap, Pt, Segment};
use std::cmp::Ordering;

/// The planar map of the segments. Zero-length segments are dropped (they bound nothing).
pub fn build(segments: &[Segment]) -> Result<PlanMap, PlanError> {
    if segments.len() > MAX_SEGMENTS {
        return Err(PlanError("too many segments"));
    }
    let mut pieces = Vec::with_capacity(segments.len());
    for (src, s) in segments.iter().enumerate() {
        for p in [s.from, s.to] {
            if p.x.abs() > COORD_LIMIT || p.y.abs() > COORD_LIMIT {
                return Err(PlanError("a coordinate is past the limit"));
            }
        }
        if s.from == s.to {
            continue;
        }
        let (a, b, sign) = if s.from < s.to {
            (s.from, s.to, 1)
        } else {
            (s.to, s.from, -1)
        };
        pieces.push(Piece {
            a,
            b,
            src: src as u32,
            sign,
        });
    }
    let pieces = settle(pieces)?;
    Map::new(segments, &pieces)?.finish()
}

/// Adds a sorted list of (region, amount) to another, dropping zeros.
fn add(list: &[(u32, i32)], other: &[(u32, i32)], factor: i32) -> Vec<(u32, i32)> {
    let mut out = Vec::with_capacity(list.len() + other.len());
    let (mut i, mut j) = (0, 0);
    while i < list.len() || j < other.len() {
        let (region, amount) = match (list.get(i), other.get(j)) {
            (Some(&(r, x)), Some(&(s, y))) if r == s => {
                i += 1;
                j += 1;
                (r, x + factor * y)
            }
            (Some(&(r, x)), Some(&(s, _))) if r < s => {
                i += 1;
                (r, x)
            }
            (Some(&(r, x)), None) => {
                i += 1;
                (r, x)
            }
            (_, Some(&(s, y))) => {
                j += 1;
                (s, factor * y)
            }
            (None, None) => unreachable!(),
        };
        if amount != 0 {
            out.push((region, amount));
        }
    }
    out
}

/// An edge before its faces are known: its vertices and its regions' amounts.
type RawEdge = (u32, u32, Vec<(u32, i32)>);

struct Map {
    vertices: Vec<Pt>,
    /// (from, to, regions) per edge.
    edges: Vec<RawEdge>,
}

impl Map {
    fn new(segments: &[Segment], pieces: &[Piece]) -> Result<Map, PlanError> {
        let mut vertices: Vec<Pt> = pieces.iter().flat_map(|p| [p.a, p.b]).collect();
        vertices.sort_unstable();
        vertices.dedup();
        let id = |p: Pt| vertices.binary_search(&p).expect("every end is a vertex") as u32;
        let mut edges: Vec<RawEdge> = Vec::new();
        let mut last: Option<(Pt, Pt)> = None;
        for p in pieces {
            if last != Some((p.a, p.b)) {
                edges.push((id(p.a), id(p.b), Vec::new()));
                last = Some((p.a, p.b));
            }
            if let Some(region) = segments[p.src as usize].region {
                let entry = &mut edges.last_mut().expect("an edge was pushed").2;
                *entry = add(entry, &[(region, i32::from(p.sign))], 1);
            }
        }
        Ok(Map { vertices, edges })
    }

    fn point(&self, v: u32) -> Pt {
        self.vertices[v as usize]
    }

    /// The vertex a half-edge starts at (`2e` runs from the edge's `from`, `2e + 1` back).
    fn origin(&self, h: u32) -> u32 {
        let e = &self.edges[(h / 2) as usize];
        if h.is_multiple_of(2) { e.0 } else { e.1 }
    }

    fn direction(&self, h: u32) -> (i64, i64) {
        let (o, d) = (self.point(self.origin(h)), self.point(self.origin(h ^ 1)));
        (d.x - o.x, d.y - o.y)
    }

    fn finish(self) -> Result<PlanMap, PlanError> {
        let half_edges = 2 * self.edges.len() as u32;
        // Half-edges by vertex, turned counter-clockwise.
        let mut start = vec![0u32; self.vertices.len() + 1];
        for h in 0..half_edges {
            start[self.origin(h) as usize + 1] += 1;
        }
        for v in 0..self.vertices.len() {
            start[v + 1] += start[v];
        }
        let mut around = vec![0u32; half_edges as usize];
        let mut fill = start.clone();
        for h in 0..half_edges {
            let v = self.origin(h) as usize;
            around[fill[v] as usize] = h;
            fill[v] += 1;
        }
        let turn = |h: u32| {
            let (dx, dy) = self.direction(h);
            (u8::from(!(dy > 0 || (dy == 0 && dx > 0))), dx, dy)
        };
        for v in 0..self.vertices.len() {
            around[start[v] as usize..start[v + 1] as usize].sort_unstable_by(|&p, &q| {
                let ((hp, px, py), (hq, qx, qy)) = (turn(p), turn(q));
                hp.cmp(&hq).then_with(|| 0.cmp(&cross(px, py, qx, qy)))
            });
        }
        let mut place = vec![0u32; half_edges as usize];
        for v in 0..self.vertices.len() {
            for (k, &h) in around[start[v] as usize..start[v + 1] as usize]
                .iter()
                .enumerate()
            {
                place[h as usize] = k as u32;
            }
        }
        // The half-edge after `h` with the face on its left: the one clockwise from `h`'s reverse.
        let next = |h: u32| {
            let t = h ^ 1;
            let v = self.origin(t) as usize;
            let degree = start[v + 1] - start[v];
            around[(start[v] + (place[t as usize] + degree - 1) % degree) as usize]
        };

        // The cycles.
        let mut cycle_of = vec![u32::MAX; half_edges as usize];
        let mut cycles: Vec<Vec<u32>> = Vec::new();
        let mut areas: Vec<i128> = Vec::new();
        for first in 0..half_edges {
            if cycle_of[first as usize] != u32::MAX {
                continue;
            }
            let (mut h, mut area, mut walk) = (first, 0i128, Vec::new());
            loop {
                cycle_of[h as usize] = cycles.len() as u32;
                walk.push(h);
                let (p, q) = (self.point(self.origin(h)), self.point(self.origin(h ^ 1)));
                area += cross(p.x, p.y, q.x, q.y);
                h = next(h);
                if h == first {
                    break;
                }
            }
            cycles.push(walk);
            areas.push(area);
        }

        // Bounded faces are the cycles of positive area; the others are the outsides of islands.
        let mut face_of_cycle: Vec<Option<u32>> = vec![None; cycles.len()];
        let mut faces: Vec<Face> = Vec::new();
        for (c, walk) in cycles.iter().enumerate() {
            if areas[c] > 0 {
                face_of_cycle[c] = Some(faces.len() as u32);
                faces.push(Face {
                    outer: walk.iter().map(|&h| self.origin(h)).collect(),
                    holes: Vec::new(),
                    area2: areas[c],
                    cover: Vec::new(),
                });
            }
        }
        let mut islands: Vec<(Pt, usize)> = Vec::new();
        for (c, walk) in cycles.iter().enumerate() {
            if areas[c] <= 0 {
                let low = walk
                    .iter()
                    .map(|&h| self.point(self.origin(h)))
                    .min()
                    .expect("a cycle has a vertex");
                islands.push((low, c));
            }
        }
        islands.sort_unstable();
        let finder = FaceFinder::new(&self);
        for &(low, c) in &islands {
            face_of_cycle[c] =
                finder.face_left_of(low, |h| face_of_cycle[cycle_of[h as usize] as usize]);
        }
        for &(_, c) in &islands {
            if let (true, Some(f)) = (areas[c] < 0, face_of_cycle[c]) {
                let f = &mut faces[f as usize];
                f.holes
                    .push(cycles[c].iter().map(|&h| self.origin(h)).collect());
                f.area2 += areas[c];
            }
        }

        // Winding numbers, from the outside in.
        let outside = faces.len();
        let sides: Vec<(usize, usize)> = (0..self.edges.len() as u32)
            .map(|e| {
                let side = |h: u32| {
                    face_of_cycle[cycle_of[h as usize] as usize].map_or(outside, |f| f as usize)
                };
                (side(2 * e), side(2 * e + 1))
            })
            .collect();
        let mut touching: Vec<Vec<u32>> = vec![Vec::new(); faces.len() + 1];
        for (e, &(l, r)) in sides.iter().enumerate() {
            touching[l].push(e as u32);
            touching[r].push(e as u32);
        }
        let mut winding: Vec<Option<Vec<(u32, i32)>>> = vec![None; faces.len() + 1];
        winding[outside] = Some(Vec::new());
        let mut queue = vec![outside];
        while let Some(f) = queue.pop() {
            let known = winding[f].clone().expect("queued faces are known");
            for &e in &touching[f] {
                let (l, r) = sides[e as usize];
                let delta = &self.edges[e as usize].2;
                let (other, value) = if l == f {
                    (r, add(&known, delta, -1))
                } else {
                    (l, add(&known, delta, 1))
                };
                if winding[other].is_none() {
                    winding[other] = Some(value);
                    queue.push(other);
                }
            }
        }
        for (e, &(l, r)) in sides.iter().enumerate() {
            let (Some(wl), Some(wr)) = (&winding[l], &winding[r]) else {
                return Err(PlanError("a face is not reached across the edges"));
            };
            if *wl != add(wr, &self.edges[e].2, 1) {
                return Err(PlanError("a region's segments do not close up"));
            }
        }
        for (f, face) in faces.iter_mut().enumerate() {
            face.cover = winding[f].take().expect("every face was reached");
        }

        let edges = self
            .edges
            .iter()
            .zip(&sides)
            .map(|(e, &(l, r))| Edge {
                from: e.0,
                to: e.1,
                left: (l != outside).then_some(l as u32),
                right: (r != outside).then_some(r as u32),
                regions: e.2.clone(),
            })
            .collect();
        Ok(PlanMap {
            vertices: self.vertices,
            edges,
            faces,
        })
    }
}

/// An edge met by the look to the west: its x at that height is `num / dy`, and it leans `dx` per `dy`.
#[derive(Clone, Copy)]
struct Hit {
    edge: u32,
    num: i128,
    dy: i128,
    dx: i128,
}

/// Finds the face next to a point by looking to the left, over edges kept in bands by height.
struct FaceFinder<'a> {
    map: &'a Map,
    low: i64,
    band: i64,
    bands: Vec<Vec<u32>>,
}

impl<'a> FaceFinder<'a> {
    fn new(map: &'a Map) -> FaceFinder<'a> {
        let (mut low, mut high) = (i64::MAX, i64::MIN);
        for v in &map.vertices {
            low = low.min(v.y);
            high = high.max(v.y);
        }
        if map.vertices.is_empty() {
            return FaceFinder {
                map,
                low: 0,
                band: 1,
                bands: Vec::new(),
            };
        }
        let count = map.edges.len().isqrt() as i64 + 1;
        let band = ((high - low + 1) + count - 1) / count;
        let mut bands = vec![Vec::new(); count as usize];
        for (e, edge) in map.edges.iter().enumerate() {
            let (a, b) = (map.point(edge.0).y, map.point(edge.1).y);
            if a != b {
                for k in (a.min(b) - low) / band..=(a.max(b) - low) / band {
                    bands[k as usize].push(e as u32);
                }
            }
        }
        FaceFinder {
            map,
            low,
            band,
            bands,
        }
    }

    /// The face just left of `at` (the lowest, leftmost point of its island): the one on the east side of the
    /// nearest edge to the west, as `face_of(half-edge with it on the left)`, or `None` where there is none.
    fn face_left_of(&self, at: Pt, face_of: impl Fn(u32) -> Option<u32>) -> Option<u32> {
        let band = &self.bands[((at.y - self.low) / self.band) as usize];
        let mut best: Option<Hit> = None;
        for &e in band {
            let edge = &self.map.edges[e as usize];
            let (p, q) = (self.map.point(edge.0), self.map.point(edge.1));
            let (lo, hi) = if p.y < q.y { (p, q) } else { (q, p) };
            if !(lo.y <= at.y && at.y < hi.y) {
                continue;
            }
            let dy = i128::from(hi.y - lo.y);
            let dx = i128::from(hi.x - lo.x);
            let num = i128::from(lo.x) * dy + dx * i128::from(at.y - lo.y);
            if num >= i128::from(at.x) * dy {
                continue;
            }
            let hit = Hit {
                edge: e,
                num,
                dy,
                dx,
            };
            // Further east wins; at one point the edge that leans further east wins.
            let better = best.is_none_or(|b| match (hit.num * b.dy).cmp(&(b.num * hit.dy)) {
                Ordering::Greater => true,
                Ordering::Equal => hit.dx * b.dy > b.dx * hit.dy,
                Ordering::Less => false,
            });
            if better {
                best = Some(hit);
            }
        }
        let e = best?.edge;
        // The half-edge going down has the east on its left.
        let (p, q) = (
            self.map.point(self.map.edges[e as usize].0),
            self.map.point(self.map.edges[e as usize].1),
        );
        face_of(if q.y < p.y { 2 * e } else { 2 * e + 1 })
    }
}
