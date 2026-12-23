//! The line of walls that holds a car beside a built road. Going along the road, the nearest
//! standing face on a side (a wall, a fence, a barrier) is what a car meets there; where that
//! nearest face is suddenly another one, nearer or farther, with nothing standing between the
//! two, a car can drive through the gap and get behind the walls (a wall that comes up out of the
//! ground before the one behind it ends, a wall that begins a few metres off the stage's
//! barrier). Each such gap is closed with a piece of the road's own wall that stands there, laid
//! across from the one to the other: a wood's corner.

use crate::course::{self, CourseImage, FaceBytes, UNIT};
use crate::land::Land;
use crate::maths;
use crate::profile::{TWO_SIDED, steepness};
use std::collections::{HashMap, HashSet};

/// A face stands (a wall's, a fence's) where its normal's vertical share is under this.
const UPRIGHT: f64 = 0.4;
/// A standing face holds a car where its top is this many metres or more over the land (the
/// stages' lowest fences and stone walls are about a metre).
const STANDS: f64 = 0.8;
/// A standing face whose foot is this far over the land holds nothing (a crown's row, a banner).
const OFF_GROUND: f64 = 1.5;
/// The shortest foot of a face that counts, in metres.
const SHORTEST: f64 = 0.5;
/// How far from the route's middle the line of walls is looked for, from and to, in metres.
const REACH: (f64, f64) = (2.0, 60.0);
/// The metres between two places of the route the line is looked at.
pub const STEP: f64 = 1.0;
/// The line goes on from one place to the next where it moves across by no more than this.
const GOES_ON: f64 = 1.5;
/// A stretch with nothing standing within `COVERED` metres of it, this long or longer, lets a
/// car through.
const CAR: f64 = 1.8;
const COVERED: f64 = 0.9;
/// A gap wider than this (metres) is left: a wall laid that far across the land is a wall of
/// its own, not a corner.
const WIDEST: f64 = 24.0;
/// How many places along the route (`STEP` apart) a hole in a line of walls may be long.
const HOLE: usize = 32;
/// The metres between the places a stretch between two walls is probed at.
const PROBE: f64 = 0.3;
/// The metres a square of the plan's grid is wide.
const SQUARE: f64 = 16.0;
/// The longest face of a closing piece, in metres, where the wall it copies tells no length.
const PIECE: f64 = 8.0;

/// A place of the route the line of walls is looked at: the place on the plan and the unit
/// vector to the left of the way driven.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub place: [f64; 2],
    pub left: [f64; 2],
}

/// The part of a standing face's foot over which it holds a car.
#[derive(Clone, Copy, Debug)]
struct Stretch {
    ends: [[f64; 2]; 2],
    face: usize,
    mine: bool,
}

/// A gap in the line of walls: its two ends on the plan, and the standing faces the line has at
/// each of them (a face's number and whether it is the builder's).
#[derive(Clone, Copy, Debug)]
pub struct Gap {
    pub ends: [[f64; 2]; 2],
    pub faces: [(usize, bool); 2],
    /// Whether the gap is on the left of the route.
    pub left: bool,
}

fn metres(p: [i32; 3]) -> [f64; 3] {
    p.map(|v| f64::from(v) / f64::from(UNIT))
}

fn apart(a: [f64; 2], b: [f64; 2]) -> f64 {
    maths::hypot(a[0] - b[0], a[1] - b[1])
}

fn square(p: [f64; 2]) -> (i64, i64) {
    (
        (p[0] / SQUARE).floor() as i64,
        (p[1] / SQUARE).floor() as i64,
    )
}

/// How far `p` lies from the stretch `s`.
fn off(p: [f64; 2], s: &[[f64; 2]; 2]) -> f64 {
    let (ax, az) = (s[1][0] - s[0][0], s[1][1] - s[0][1]);
    let t = (((p[0] - s[0][0]) * ax + (p[1] - s[0][1]) * az) / (ax * ax + az * az).max(1e-12))
        .clamp(0.0, 1.0);
    maths::hypot(p[0] - s[0][0] - ax * t, p[1] - s[0][1] - az * t)
}

/// The corners of a standing quad by the two ends of its foot: at each end the lower corner,
/// then the upper. None where the quad has not two corners over each of two places.
fn ends_of(p: &[[f64; 3]; 4]) -> Option<[[usize; 2]; 2]> {
    let plan = |k: usize| [p[k][0], p[k][2]];
    // The corner farthest from the first on the plan is of the other end.
    let far =
        (1..4).max_by(|&a, &b| apart(plan(0), plan(a)).total_cmp(&apart(plan(0), plan(b))))?;
    let (mut here, mut there) = (Vec::new(), Vec::new());
    for k in 0..4 {
        if apart(plan(k), plan(0)) <= apart(plan(k), plan(far)) {
            here.push(k);
        } else {
            there.push(k);
        }
    }
    if here.len() != 2 || there.len() != 2 {
        return None;
    }
    here.sort_by(|&a, &b| p[a][1].total_cmp(&p[b][1]));
    there.sort_by(|&a, &b| p[a][1].total_cmp(&p[b][1]));
    Some([[here[0], here[1]], [there[0], there[1]]])
}

/// The standing stretches near the samples, found by place.
struct Standing {
    stretches: Vec<Stretch>,
    squares: HashMap<(i64, i64), Vec<usize>>,
    land: Land,
}

impl Standing {
    /// The standing faces of `image` within reach of `samples`, each with the part of its foot
    /// over which its top is `STANDS` or more over the land.
    fn near(image: &CourseImage, mine: &impl Fn(usize) -> bool, samples: &[Vec<Sample>]) -> Self {
        // The squares within reach of the samples.
        let mut wanted: HashSet<(i64, i64)> = HashSet::new();
        let around = (REACH.1 / SQUARE).ceil() as i64 + 1;
        for sample in samples.iter().flatten() {
            let (x, z) = square(sample.place);
            for dx in -around..=around {
                for dz in -around..=around {
                    wanted.insert((x + dx, z + dz));
                }
            }
        }
        let mut land = Land::default();
        let mut upright: Vec<(usize, [[f64; 3]; 4])> = Vec::new();
        for (n, face) in image.faces.iter().enumerate() {
            if !course::is_geometry(face) {
                continue;
            }
            let corners: [[i32; 3]; 4] = std::array::from_fn(|k| image.corner(face, k));
            let p = corners.map(metres);
            // (A face is near where any square it lies over is: its corners may all lie beyond.)
            let squares = p.map(|c| square([c[0], c[2]]));
            let (x0, x1) = (
                squares.iter().map(|s| s.0).min().unwrap_or(0),
                squares.iter().map(|s| s.0).max().unwrap_or(0),
            );
            let (z0, z1) = (
                squares.iter().map(|s| s.1).min().unwrap_or(0),
                squares.iter().map(|s| s.1).max().unwrap_or(0),
            );
            if !(x0..=x1).any(|x| (z0..=z1).any(|z| wanted.contains(&(x, z)))) {
                continue;
            }
            if steepness(&corners) < UPRIGHT {
                upright.push((n, p));
            } else {
                land.add_face(&corners);
            }
        }
        let mut out = Standing {
            stretches: Vec::new(),
            squares: HashMap::new(),
            land,
        };
        for (n, p) in upright {
            let Some([here, there]) = ends_of(&p) else {
                continue;
            };
            let (a, b) = (p[here[0]], p[there[0]]);
            if maths::hypot(a[0] - b[0], a[2] - b[2]) < SHORTEST {
                continue;
            }
            let (top_a, top_b) = (p[here[1]][1], p[there[1]][1]);
            let ground = |f: [f64; 3]| out.land.top(f[0], f[2]).unwrap_or(f[1]);
            let (ga, gb) = (ground(a), ground(b));
            if a[1] - ga > OFF_GROUND && b[1] - gb > OFF_GROUND {
                continue;
            }
            let (ca, cb) = (top_a - ga - STANDS, top_b - gb - STANDS);
            if ca < 0.0 && cb < 0.0 {
                continue;
            }
            // The part of the foot over which the face stands.
            let (ta, tb) = if ca < 0.0 {
                (ca / (ca - cb), 1.0)
            } else if cb < 0.0 {
                (0.0, ca / (ca - cb))
            } else {
                (0.0, 1.0)
            };
            let on = |t: f64| [a[0] + (b[0] - a[0]) * t, a[2] + (b[2] - a[2]) * t];
            out.add(Stretch {
                ends: [on(ta), on(tb)],
                face: n,
                mine: mine(n),
            });
        }
        out
    }

    fn add(&mut self, stretch: Stretch) {
        let (a, b) = (square(stretch.ends[0]), square(stretch.ends[1]));
        for x in a.0.min(b.0)..=a.0.max(b.0) {
            for z in a.1.min(b.1)..=a.1.max(b.1) {
                self.squares
                    .entry((x, z))
                    .or_default()
                    .push(self.stretches.len());
            }
        }
        self.stretches.push(stretch);
    }

    /// The stretches of the squares about `p`.
    fn about(&self, p: [f64; 2]) -> impl Iterator<Item = &Stretch> + '_ {
        let (x, z) = square(p);
        (-1..=1)
            .flat_map(move |dx| (-1..=1).map(move |dz| (x + dx, z + dz)))
            .filter_map(|at| self.squares.get(&at))
            .flatten()
            .map(|&n| &self.stretches[n])
    }

    /// The nearest stretch the line from `from` along `way` meets within `REACH`: how far, and
    /// which.
    fn met(&self, from: [f64; 2], way: [f64; 2]) -> Option<(f64, Stretch)> {
        let mut best: Option<(f64, Stretch)> = None;
        let mut at = 0.0;
        while at <= REACH.1 + SQUARE {
            let p = [from[0] + way[0] * at, from[1] + way[1] * at];
            for s in self.about(p) {
                let (ax, az) = (s.ends[1][0] - s.ends[0][0], s.ends[1][1] - s.ends[0][1]);
                let across = way[0] * az - way[1] * ax;
                if across.abs() < 1e-9 {
                    continue;
                }
                let (rx, rz) = (s.ends[0][0] - from[0], s.ends[0][1] - from[1]);
                let t = (rx * az - rz * ax) / across;
                let u = (rx * way[1] - rz * way[0]) / across;
                if (REACH.0..=REACH.1).contains(&t)
                    && (0.0..=1.0).contains(&u)
                    && best.is_none_or(|b| t < b.0)
                {
                    best = Some((t, *s));
                }
            }
            at += SQUARE;
        }
        best
    }

    /// Whether something stands within `COVERED` metres of `p`.
    fn covered(&self, p: [f64; 2]) -> bool {
        self.about(p).any(|s| off(p, &s.ends) <= COVERED)
    }
}

/// The gaps in the line of walls beside the runs of `samples` (each run: places `STEP` metres
/// apart along the route, in order), on both sides.
pub fn find(
    image: &CourseImage,
    mine: impl Fn(usize) -> bool,
    samples: &[Vec<Sample>],
) -> Vec<Gap> {
    let standing = Standing::near(image, &mine, samples);
    gaps_of(&standing, samples)
}

fn gaps_of(standing: &Standing, samples: &[Vec<Sample>]) -> Vec<Gap> {
    let mut gaps = Vec::new();
    for run in samples {
        for sign in [1.0, -1.0] {
            let met: Vec<Option<(f64, Stretch)>> = run
                .iter()
                .map(|s| standing.met(s.place, [s.left[0] * sign, s.left[1] * sign]))
                .collect();
            let at = |s: &Sample, d: f64| {
                [
                    s.place[0] + s.left[0] * sign * d,
                    s.place[1] + s.left[1] * sign * d,
                ]
            };
            // Where the line moves across by more than it may, from one place to the next.
            let jump = |k: usize| -> Option<f64> {
                let (near, far) = (met[k]?.0, met[k + 1]?.0);
                ((far - near).abs() > GOES_ON).then_some(far - near)
            };
            let mut k = 0;
            while k + 1 < run.len() {
                let Some(out) = jump(k) else {
                    k += 1;
                    continue;
                };
                // A hole in a line: the line goes out to what stands behind and comes back
                // within `HOLE` metres. The stretch looked at is the hole itself, from the
                // line's end to where it goes on, not the way out to what stands behind.
                let back = (out > 0.0)
                    .then(|| {
                        (k + 1..(k + 1 + HOLE).min(run.len() - 1))
                            .find(|&m| jump(m).is_some_and(|j| j < 0.0))
                    })
                    .flatten();
                let last = back.unwrap_or(k);
                let (Some((d0, s0)), Some((d1, s1))) = (met[k], met[last + 1]) else {
                    k += 1;
                    continue;
                };
                let (from, to) = (at(&run[k], d0), at(&run[last + 1], d1));
                k = last + 1;
                // The longest stretch between the two with nothing standing by it.
                let long = apart(from, to);
                let steps = (long / PROBE).ceil().max(1.0) as usize;
                let on = |n: usize| {
                    let t = n as f64 / steps as f64;
                    [
                        from[0] + (to[0] - from[0]) * t,
                        from[1] + (to[1] - from[1]) * t,
                    ]
                };
                let mut open: Option<(usize, usize)> = None;
                let mut begun: Option<usize> = None;
                for n in 0..=steps + 1 {
                    let clear = n <= steps && !standing.covered(on(n));
                    match (clear, begun) {
                        (true, None) => begun = Some(n),
                        (false, Some(b)) => {
                            if open.is_none_or(|(x, y)| n - b > y - x) {
                                open = Some((b, n));
                            }
                            begun = None;
                        }
                        _ => {}
                    }
                }
                let Some((b, e)) = open else { continue };
                // (The stretch runs from the last place something stands by to the next: the
                // walls themselves where it begins or ends right by them.)
                let by = (COVERED / PROBE).ceil() as usize + 1;
                let ends = [
                    if b <= by { from } else { on(b - 1) },
                    if e + by >= steps { to } else { on(e) },
                ];
                if !(CAR..=WIDEST).contains(&apart(ends[0], ends[1])) {
                    continue;
                }
                gaps.push(Gap {
                    ends,
                    faces: [(s0.face, s0.mine), (s1.face, s1.mine)],
                    left: sign > 0.0,
                });
            }
        }
    }
    gaps
}

/// One face of a wall's stack as it stands at an end of its foot: its number, the corners it
/// has at that end and at the other (the lower, then the upper), and how high over the stack's
/// foot it begins and ends there.
struct Tier {
    face: usize,
    here: [usize; 2],
    there: [usize; 2],
    span: (f64, f64),
}

/// The stack of the faces (those `wanted`: the builder's, or the stages') that stand on the
/// foot of face `face`, as they stand at the end of the foot nearest `near`, how long the foot
/// is and how high the stack's foot is there.
fn stack_at(
    image: &CourseImage,
    wanted: &impl Fn(usize) -> bool,
    face: usize,
    near: [f64; 2],
) -> (Vec<Tier>, f64, f64) {
    let corners_of = |n: usize| -> [[f64; 3]; 4] {
        std::array::from_fn(|k| metres(image.corner(&image.faces[n], k)))
    };
    let Some(ends) = ends_of(&corners_of(face)) else {
        return (Vec::new(), 0.0, 0.0);
    };
    let foot = {
        let p = corners_of(face);
        ends.map(|end| [p[end[0]][0], p[end[0]][2]])
    };
    let (here, there) = if apart(foot[0], near) <= apart(foot[1], near) {
        (foot[0], foot[1])
    } else {
        (foot[1], foot[0])
    };
    let mut tiers = Vec::new();
    for n in 0..image.faces.len() {
        if !wanted(n) || !course::is_geometry(&image.faces[n]) {
            continue;
        }
        let corners: [[i32; 3]; 4] = std::array::from_fn(|k| image.corner(&image.faces[n], k));
        if steepness(&corners) >= UPRIGHT {
            continue;
        }
        let p = corners.map(metres);
        let at = |end: [f64; 2]| -> Vec<usize> {
            let mut ks: Vec<usize> = (0..4)
                .filter(|&k| apart([p[k][0], p[k][2]], end) < 0.1)
                .collect();
            ks.sort_by(|&a, &b| p[a][1].total_cmp(&p[b][1]));
            ks
        };
        let (a, b) = (at(here), at(there));
        if a.len() != 2 || b.len() != 2 {
            continue;
        }
        tiers.push(Tier {
            face: n,
            here: [a[0], a[1]],
            there: [b[0], b[1]],
            span: (p[a[0]][1], p[a[1]][1]),
        });
    }
    let base = tiers.iter().map(|t| t.span.0).fold(f64::MAX, f64::min);
    for tier in &mut tiers {
        tier.span = (tier.span.0 - base, tier.span.1 - base);
    }
    (tiers, apart(here, there), base)
}

/// Closes the gaps in the line of walls beside the runs of `samples` where the builder's wall
/// stands at one end of a gap at least (`mine` says which faces are the builder's; a gap
/// between two of a stage's own walls is the stage's): the stack of the wall that stands at
/// one of its ends (the lower of the two, the builder's or a stage's) is laid across the
/// gap from end to end, standing on the land at its full height, in faces no longer than its
/// own, drawn from both sides. Returns how many gaps were closed.
pub fn close(
    image: &mut CourseImage,
    mine: impl Fn(usize) -> bool,
    samples: &[Vec<Sample>],
) -> usize {
    let standing = Standing::near(image, &mine, samples);
    let gaps = gaps_of(&standing, samples);
    let mut closed: Vec<[[f64; 2]; 2]> = Vec::new();
    let unit = f64::from(UNIT);
    for gap in gaps {
        // (A gap met from both of its sides, or twice along the road, is closed once.)
        let same = |c: &[[f64; 2]; 2]| {
            (apart(c[0], gap.ends[0]) < CAR && apart(c[1], gap.ends[1]) < CAR)
                || (apart(c[0], gap.ends[1]) < CAR && apart(c[1], gap.ends[0]) < CAR)
        };
        if closed.iter().any(same) {
            continue;
        }
        // A gap between two walls of a stage's own is the stage's.
        if !gap.faces.iter().any(|face| face.1) {
            continue;
        }
        // The wall at an end, the builder's or the stage's: the lower of the two (a fence
        // turned in is less of a thing across the land than a wood's corner, and a stage's
        // fence that ends beside the builder's wood goes on to it as the fence it is).
        let stacks = (0..2)
            .map(|k| {
                let (face, built) = gap.faces[k];
                let same = |n: usize| mine(n) == built;
                (k, stack_at(image, &same, face, gap.ends[k]))
            })
            .filter(|(_, (tiers, _, _))| !tiers.is_empty());
        let tall = |tiers: &[Tier]| tiers.iter().map(|t| t.span.1).fold(0.0, f64::max);
        let Some((k, (tiers, long, base))) =
            stacks.min_by(|a, b| tall(&a.1.0).total_cmp(&tall(&b.1.0)))
        else {
            continue;
        };
        let (from, to) = (gap.ends[k], gap.ends[1 - k]);
        let across = apart(from, to);
        let pieces = (across / long.clamp(SHORTEST, PIECE)).ceil().max(1.0) as usize;
        let on = |n: usize| {
            let t = n as f64 / pieces as f64;
            [
                from[0] + (to[0] - from[0]) * t,
                from[1] + (to[1] - from[1]) * t,
            ]
        };
        // The land's height along the piece: where none lies, that of the nearest place before
        // (the wall's own foot where none lies under its end either).
        let mut ground = Vec::with_capacity(pieces + 1);
        let mut last = standing.land.top(from[0], from[1]).unwrap_or(base);
        for n in 0..=pieces {
            let p = on(n);
            last = standing.land.top(p[0], p[1]).unwrap_or(last);
            ground.push(last);
        }
        for n in 0..pieces {
            for tier in &tiers {
                let mut made: FaceBytes = image.faces[tier.face];
                let mut set = |corner: usize, p: [f64; 2], y: f64| {
                    image
                        .points
                        .push([p[0], y, p[1]].map(|v| (v * unit).round() as i32));
                    course::set_dword(&mut made, 4 + 4 * corner, (image.points.len() - 1) as u32);
                };
                set(tier.here[0], on(n), ground[n] + tier.span.0);
                set(tier.here[1], on(n), ground[n] + tier.span.1);
                set(tier.there[0], on(n + 1), ground[n + 1] + tier.span.0);
                set(tier.there[1], on(n + 1), ground[n + 1] + tier.span.1);
                // Seen from the road on either side of it: a face drawn from one side takes
                // its light for the other side too (it has none of its own, and was black).
                made[0] |= TWO_SIDED;
                if made[0x28..0x2C].iter().all(|&light| light == 0) {
                    made.copy_within(0x14..0x18, 0x28);
                }
                // What the file holds only for the game to work out: the normals.
                made[0x18..0x20].fill(0);
                made[0x30..0x40].fill(0);
                image.faces.push(made);
            }
        }
        closed.push(gap.ends);
    }
    closed.len()
}

/// The places `STEP` metres apart along `route` (the checkpoints on the plan, in order) from
/// `from` metres before checkpoint `first` to `to` metres past checkpoint `last`, as far as the
/// route goes.
pub fn samples_along(route: &[[f64; 2]], first: usize, last: usize, margin: f64) -> Vec<Sample> {
    let mut along = vec![0.0; route.len()];
    for k in 1..route.len() {
        along[k] = along[k - 1] + apart(route[k - 1], route[k]);
    }
    let Some(&end) = along.last() else {
        return Vec::new();
    };
    let (from, to) = (
        (along[first.min(route.len() - 1)] - margin).max(0.0),
        (along[last.min(route.len() - 1)] + margin).min(end),
    );
    let mut out = Vec::new();
    let mut at = from;
    let mut k = 0;
    while at <= to {
        while k + 2 < route.len() && along[k + 1] < at {
            k += 1;
        }
        if k + 1 >= route.len() {
            break;
        }
        let (a, b) = (route[k], route[k + 1]);
        let span = (along[k + 1] - along[k]).max(1e-9);
        let t = ((at - along[k]) / span).clamp(0.0, 1.0);
        let (dx, dz) = ((b[0] - a[0]) / span, (b[1] - a[1]) / span);
        out.push(Sample {
            place: [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t],
            left: [-dz, dx],
        });
        at += STEP;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{FACE, HEADER, set_dword};

    fn empty() -> CourseImage {
        CourseImage {
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
            origin: Vec::new(),
            pictures: Default::default(),
        }
    }

    fn quad(image: &mut CourseImage, corners: [[f64; 3]; 4]) {
        let unit = f64::from(UNIT);
        let mut face = [0u8; FACE];
        face[2] = 0x80;
        face[0x14..0x18].fill(200);
        for (k, c) in corners.iter().enumerate() {
            image.points.push(c.map(|v| (v * unit) as i32));
            set_dword(&mut face, 4 + 4 * k, (image.points.len() - 1) as u32);
        }
        image.faces.push(face);
    }

    /// A wall along x from `from` to `to`, `left` metres left of a route along +x (its left is
    /// +z... the samples say), `tall` over a base of `base`.
    fn wall(image: &mut CourseImage, from: f64, to: f64, z: f64, base: f64, tall: f64) {
        quad(
            image,
            [
                [from, base + tall, z],
                [to, base + tall, z],
                [from, base, z],
                [to, base, z],
            ],
        );
    }

    fn land(image: &mut CourseImage) {
        quad(
            image,
            [
                [-100.0, 0.0, -100.0],
                [-100.0, 0.0, 100.0],
                [200.0, 0.0, -100.0],
                [200.0, 0.0, 100.0],
            ],
        );
    }

    fn route() -> Vec<Sample> {
        samples_along(&[[0.0, 0.0], [100.0, 0.0]], 0, 1, 0.0)
    }

    #[test]
    fn the_samples_lie_a_metre_apart_with_the_left_of_the_way_driven() {
        let samples = route();
        assert_eq!(samples.len(), 101);
        assert!((samples[40].place[0] - 40.0).abs() < 1e-9);
        assert_eq!(samples[40].left, [0.0, 1.0]);
    }

    #[test]
    fn a_wall_that_begins_nearer_the_road_than_the_one_before_it_is_joined_to_it() {
        // The stage's wall stands 20 m out as far as x 50; the road's begins there 8 m out.
        let mut image = empty();
        land(&mut image);
        wall(&mut image, 0.0, 50.0, 20.0, 0.0, 10.0);
        wall(&mut image, 50.0, 58.0, 8.0, 0.0, 6.0);
        wall(&mut image, 50.0, 58.0, 8.0, 6.0, 3.0);
        wall(&mut image, 58.0, 100.0, 8.0, 0.0, 9.0);
        let samples = vec![route()];
        let gaps = find(&image, |n| n >= 2, &samples);
        assert_eq!(gaps.len(), 1, "{gaps:?}");
        assert!(gaps[0].left);
        let before = image.faces.len();
        assert_eq!(close(&mut image, |n| n >= 2, &samples), 1);
        // The road's stack of two faces, in two pieces across the 12 m.
        assert_eq!(image.faces.len(), before + 4);
        let made = |n: usize| n >= 2;
        assert!(find(&image, made, &samples).is_empty());
        // Each piece stands on the land as tall as the wall's own faces, across the road's way.
        for face in &image.faces[before..] {
            let p: Vec<[f64; 3]> = (0..4).map(|k| metres(image.corner(face, k))).collect();
            let xs = p.iter().map(|c| c[0]);
            assert!(xs.clone().fold(f64::MIN, f64::max) - xs.fold(f64::MAX, f64::min) < 1.5);
            let top = p.iter().map(|c| c[1]).fold(f64::MIN, f64::max);
            assert!(top == 6.0 || top == 9.0, "{top}");
            assert_ne!(face[0] & TWO_SIDED, 0);
            assert_eq!(face[0x14..0x18], face[0x28..0x2C]);
        }
    }

    #[test]
    fn a_stages_fence_that_ends_beside_the_roads_wood_goes_on_to_it_as_a_fence() {
        // The stage's fence stands 8 m out as far as x 50; the road's wood begins there 20 m
        // out, five times as tall.
        let mut image = empty();
        land(&mut image);
        wall(&mut image, 0.0, 50.0, 8.0, 0.0, 2.0);
        wall(&mut image, 50.0, 100.0, 20.0, 0.0, 10.0);
        let samples = vec![route()];
        let made = |n: usize| n >= 2;
        assert_eq!(find(&image, made, &samples).len(), 1);
        let before = image.faces.len();
        assert_eq!(close(&mut image, made, &samples), 1);
        assert!(image.faces.len() > before);
        // Every piece is as tall as the fence, not as the wood.
        for face in &image.faces[before..] {
            let top = (0..4).map(|k| metres(image.corner(face, k))[1]);
            assert_eq!(top.fold(f64::MIN, f64::max), 2.0);
        }
        assert!(find(&image, made, &samples).is_empty());
    }

    #[test]
    fn walls_that_meet_or_slant_or_are_the_stages_own_are_left() {
        // A wall that slants in from 20 m to 8 m, joined end to end.
        let mut slant = empty();
        land(&mut slant);
        wall(&mut slant, 0.0, 50.0, 20.0, 0.0, 10.0);
        quad(
            &mut slant,
            [
                [50.0, 10.0, 20.0],
                [52.0, 10.0, 8.0],
                [50.0, 0.0, 20.0],
                [52.0, 0.0, 8.0],
            ],
        );
        wall(&mut slant, 52.0, 100.0, 8.0, 0.0, 10.0);
        let samples = vec![route()];
        assert!(find(&slant, |n| n >= 2, &samples).is_empty());
        // Two walls of a stage with a gap between them: found, and left.
        let mut stage = empty();
        land(&mut stage);
        wall(&mut stage, 0.0, 50.0, 20.0, 0.0, 10.0);
        wall(&mut stage, 50.0, 100.0, 8.0, 0.0, 10.0);
        assert_eq!(find(&stage, |_| false, &samples).len(), 1);
        assert_eq!(close(&mut stage, |_| false, &samples), 0);
    }

    #[test]
    fn a_hole_in_a_line_is_closed_along_the_line_and_a_gap_too_wide_is_left() {
        // A fence 8 m out ends at x 40 and the road's goes on from x 47, a wood 30 m out behind
        // both: the hole is closed from the one to the other, not out to the wood.
        let mut image = empty();
        land(&mut image);
        wall(&mut image, 0.0, 100.0, 30.0, 0.0, 10.0);
        wall(&mut image, 0.0, 40.0, 8.0, 0.0, 2.0);
        wall(&mut image, 47.0, 100.0, 8.0, 0.0, 2.0);
        let samples = vec![route()];
        let gaps = find(&image, |n| n == 3, &samples);
        assert_eq!(gaps.len(), 1, "{gaps:?}");
        for end in gaps[0].ends {
            assert!((end[1] - 8.0).abs() < 0.01, "{end:?}");
        }
        assert_eq!(close(&mut image, |n| n == 3, &samples), 1);
        assert!(find(&image, |n| n >= 3, &samples).is_empty());
        // A wall that begins 8 m out where the one before it stood 40 m out: too far to join.
        let mut wide = empty();
        land(&mut wide);
        wall(&mut wide, 0.0, 50.0, 40.0, 0.0, 10.0);
        wall(&mut wide, 50.0, 100.0, 8.0, 0.0, 10.0);
        assert!(find(&wide, |n| n == 2, &samples).is_empty());
    }

    #[test]
    fn a_wall_holds_a_car_only_where_it_stands_over_the_land() {
        // A wall 8 m out comes up out of the ground from x 40 (its top 4 m under the land) to
        // x 64 (4 m over it), before the wall 20 m out: the line changes where it stands 0.8 m
        // over the land, and is closed there.
        let mut image = empty();
        land(&mut image);
        wall(&mut image, 0.0, 100.0, 20.0, 0.0, 10.0);
        quad(
            &mut image,
            [
                [40.0, -4.0, 8.0],
                [64.0, 4.0, 8.0],
                [40.0, -12.0, 8.0],
                [64.0, -4.0, 8.0],
            ],
        );
        wall(&mut image, 64.0, 100.0, 8.0, -4.0, 8.0);
        let samples = vec![route()];
        let gaps = find(&image, |n| n >= 2, &samples);
        assert_eq!(gaps.len(), 1, "{gaps:?}");
        let x = gaps[0].ends[0][0].min(gaps[0].ends[1][0]);
        assert!((x - 54.4).abs() < 1.5, "{x}");
    }
}
