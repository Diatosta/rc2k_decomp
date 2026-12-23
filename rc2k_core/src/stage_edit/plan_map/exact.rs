//! Exact tests on whole-number points. Sizes are bounded by `COORD_LIMIT` (see the module doc), so
//! every product below fits `i128`.

use super::Pt;
use std::cmp::Ordering;

/// Twice the signed area of the triangle: positive when `c` is left of `a` to `b`.
pub fn cross3(a: Pt, b: Pt, c: Pt) -> i128 {
    cross(b.x - a.x, b.y - a.y, c.x - a.x, c.y - a.y)
}

/// The cross product of two vectors.
pub fn cross(ax: i64, ay: i64, bx: i64, by: i64) -> i128 {
    i128::from(ax) * i128::from(by) - i128::from(ay) * i128::from(bx)
}

/// The sign of `cross3`.
pub fn orient(a: Pt, b: Pt, c: Pt) -> i32 {
    cross3(a, b, c).signum() as i32
}

/// The dot product of two vectors.
pub fn dot(ax: i64, ay: i64, bx: i64, by: i64) -> i128 {
    i128::from(ax) * i128::from(bx) + i128::from(ay) * i128::from(by)
}

/// A fraction with a positive denominator.
#[derive(Clone, Copy, Debug)]
pub struct Frac {
    pub num: i128,
    pub den: i128,
}

impl Frac {
    pub fn new(num: i128, den: i128) -> Frac {
        debug_assert!(den != 0);
        if den < 0 {
            Frac {
                num: -num,
                den: -den,
            }
        } else {
            Frac { num, den }
        }
    }

    pub fn cmp(self, other: Frac) -> Ordering {
        (self.num * other.den).cmp(&(other.num * self.den))
    }
}

/// The nearest grid point to the crossing of the lines through `a, b` and `c, d`, halves upward (the point
/// `p` belongs to the pixel `floor(p + 1/2)`), or `None` where the lines are parallel.
pub fn rounded_crossing(a: Pt, b: Pt, c: Pt, d: Pt) -> Option<Pt> {
    let (d1x, d1y) = (b.x - a.x, b.y - a.y);
    let (d2x, d2y) = (d.x - c.x, d.y - c.y);
    let den = cross(d1x, d1y, d2x, d2y);
    if den == 0 {
        return None;
    }
    let tn = cross(c.x - a.x, c.y - a.y, d2x, d2y);
    let (tn, den) = if den < 0 { (-tn, -den) } else { (tn, den) };
    let round = |origin: i64, delta: i64| {
        let numerator = i128::from(origin) * den + i128::from(delta) * tn;
        (2 * numerator + den).div_euclid(2 * den) as i64
    };
    Some(Pt::new(round(a.x, d1x), round(a.y, d1y)))
}

/// Whether the segment `a, b` meets the closed box `[x0, x1] x [y0, y1]`.
pub fn segment_meets_box(a: Pt, b: Pt, x0: i64, y0: i64, x1: i64, y1: i64) -> bool {
    if a.x.max(b.x) < x0 || a.x.min(b.x) > x1 || a.y.max(b.y) < y0 || a.y.min(b.y) > y1 {
        return false;
    }
    let corners = [
        Pt::new(x0, y0),
        Pt::new(x1, y0),
        Pt::new(x1, y1),
        Pt::new(x0, y1),
    ];
    let (mut positive, mut negative) = (false, false);
    for corner in corners {
        match orient(a, b, corner) {
            1 => positive = true,
            -1 => negative = true,
            _ => return true,
        }
    }
    positive && negative
}

/// Where a segment enters a grid point's square, as the fraction of the way along it and whether that entry
/// is open (the point itself is not in the square).
#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub at: Frac,
    pub open: bool,
}

impl Entry {
    pub fn cmp(self, other: Entry) -> Ordering {
        self.at.cmp(other.at).then(self.open.cmp(&other.open))
    }
}

/// Whether the segment `a, b` meets the half-open unit square `[v - 1/2, v + 1/2)` around the grid point `v`
/// (the set of points that round to `v`), and where it first does.
pub fn enters_pixel(a: Pt, b: Pt, v: Pt) -> Option<Entry> {
    // Doubled coordinates make the square's corners whole.
    let mut lo = (Frac::new(0, 1), false);
    let mut hi = (Frac::new(1, 1), false);
    let axes = [
        (2 * a.x, 2 * (b.x - a.x), 2 * v.x),
        (2 * a.y, 2 * (b.y - a.y), 2 * v.y),
    ];
    for (start, delta, centre) in axes {
        let (start, delta, low, high) = (
            i128::from(start),
            i128::from(delta),
            i128::from(centre - 1),
            i128::from(centre + 1),
        );
        // low <= start + t * delta < high
        match delta.cmp(&0) {
            Ordering::Equal => {
                if start < low || start >= high {
                    return None;
                }
            }
            Ordering::Greater => {
                raise(&mut lo, Frac::new(low - start, delta), false);
                lower(&mut hi, Frac::new(high - start, delta), true);
            }
            Ordering::Less => {
                raise(&mut lo, Frac::new(high - start, delta), true);
                lower(&mut hi, Frac::new(low - start, delta), false);
            }
        }
    }
    match lo.0.cmp(hi.0) {
        Ordering::Less => {}
        Ordering::Equal if !lo.1 && !hi.1 => {}
        _ => return None,
    }
    Some(Entry {
        at: lo.0,
        open: lo.1,
    })
}

/// Raises a lower bound.
fn raise(bound: &mut (Frac, bool), to: Frac, open: bool) {
    match to.cmp(bound.0) {
        Ordering::Greater => *bound = (to, open),
        Ordering::Equal => bound.1 |= open,
        Ordering::Less => {}
    }
}

/// Lowers an upper bound.
fn lower(bound: &mut (Frac, bool), to: Frac, open: bool) {
    match to.cmp(bound.0) {
        Ordering::Less => *bound = (to, open),
        Ordering::Equal => bound.1 |= open,
        Ordering::Greater => {}
    }
}

/// How two segments (each with its smaller end first) meet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meeting {
    /// Not at all, or only at an end both have.
    Clean,
    /// Across, at the point rounded to the grid.
    Crossing(Pt),
    /// An end of one lies inside the other, or they overlap along a line.
    Joined,
}

/// How the segments `a, b` and `c, d` meet (`a < b`, `c < d`).
pub fn meeting(a: Pt, b: Pt, c: Pt, d: Pt) -> Meeting {
    if a.x.max(b.x) < c.x.min(d.x)
        || c.x.max(d.x) < a.x.min(b.x)
        || a.y.max(b.y) < c.y.min(d.y)
        || c.y.max(d.y) < a.y.min(b.y)
    {
        return Meeting::Clean;
    }
    let (o1, o2, o3, o4) = (
        orient(a, b, c),
        orient(a, b, d),
        orient(c, d, a),
        orient(c, d, b),
    );
    if o1 == 0 && o2 == 0 {
        // Collinear: the order of the points along the line is their order as points.
        return if a.max(c) < b.min(d) {
            Meeting::Joined
        } else {
            Meeting::Clean
        };
    }
    if o1 * o2 < 0 && o3 * o4 < 0 {
        return match rounded_crossing(a, b, c, d) {
            Some(p) => Meeting::Crossing(p),
            None => Meeting::Joined,
        };
    }
    let inside = |o: i32, p: Pt, s: Pt, e: Pt| o == 0 && p != s && p != e && s < p && p < e;
    if inside(o1, c, a, b) || inside(o2, d, a, b) || inside(o3, a, c, d) || inside(o4, b, c, d) {
        Meeting::Joined
    } else {
        Meeting::Clean
    }
}

/// Whether the closed segment `c, d` meets the open segment `a, b` (its ends left out).
pub fn meets_open(a: Pt, b: Pt, c: Pt, d: Pt) -> bool {
    let (d1, d2) = (orient(a, b, c), orient(a, b, d));
    if d1 * d2 > 0 {
        return false;
    }
    if d1 == 0 && d2 == 0 {
        // Collinear: the projections along `a, b`, open at its ends.
        let (ux, uy) = (b.x - a.x, b.y - a.y);
        let length = dot(ux, uy, ux, uy);
        let (p, q) = (
            dot(c.x - a.x, c.y - a.y, ux, uy),
            dot(d.x - a.x, d.y - a.y, ux, uy),
        );
        return p.max(q) > 0 && p.min(q) < length;
    }
    let (o3, o4) = (orient(c, d, a), orient(c, d, b));
    o3 * o4 < 0
}
