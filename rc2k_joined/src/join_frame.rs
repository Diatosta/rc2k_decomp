//! The route as a frame to measure places against: for a place on the plan, which join it is at,
//! how many metres along the road from the first stage's end, how far to the side of the route
//! and on which side. The join editor keys the road's pieces by these numbers (a piece has no
//! number in a stage's own file), and the debug window names a place by them.

/// A stage's checkpoints along the route.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StageSpan {
    pub number: u32,
    /// The route's first and last checkpoint of the stage.
    pub first: usize,
    pub last: usize,
}

/// A place measured against a join.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// The join: the index of its first stage in the rally's order, and the two stages' numbers.
    pub join: usize,
    pub stages: [u32; 2],
    /// Metres along the route from the first stage's last checkpoint (negative: before it).
    pub at: f64,
    /// Metres before the second stage's first checkpoint (negative: past it).
    pub to_second: f64,
    /// Metres from the route, to its left (positive) or right (negative).
    pub side: f64,
}

impl Place {
    /// Whether the place lies to the route's left.
    pub fn left(&self) -> bool {
        self.side > 0.0
    }
}

/// A place of the route on the plan, the direction of travel there and the unit vector to its left.
pub type RoutePoint = ((f64, f64), (f64, f64), (f64, f64));

/// The route's checkpoints on the plan, in metres, and the stages along it.
#[derive(Clone, Debug)]
pub struct RouteFrame {
    route: Vec<(f64, f64)>,
    /// The checkpoints' heights, in metres (none: the frame is of the plan alone, at height 0).
    heights: Vec<f64>,
    along: Vec<f64>,
    spans: Vec<StageSpan>,
}

fn length(dx: f64, dz: f64) -> f64 {
    (dx * dx + dz * dz).sqrt()
}

impl RouteFrame {
    /// The frame of a route of checkpoints at `route` (metres on the plan, in order) whose stages
    /// are `spans` (in order). Refused: fewer than two stages, or a stage's checkpoints off the route.
    pub fn new(route: Vec<(f64, f64)>, spans: Vec<StageSpan>) -> Result<Self, String> {
        if spans.len() < 2 {
            return Err("a route of fewer than two stages".to_owned());
        }
        if route.len() < 2
            || spans
                .iter()
                .any(|s| s.last >= route.len() || s.first > s.last)
        {
            return Err("a stage's checkpoints are not on the route".to_owned());
        }
        let mut along = vec![0.0];
        for pair in route.windows(2) {
            let last = along[along.len() - 1];
            along.push(last + length(pair[1].0 - pair[0].0, pair[1].1 - pair[0].1));
        }
        Ok(Self {
            route,
            heights: Vec::new(),
            along,
            spans,
        })
    }

    /// The route's place `at` metres from the first end of join `join` with its height (from the
    /// checkpoints' heights, along the route between them), and the unit vector to its left on the
    /// plan.
    pub fn place_at(&self, join: usize, at: f64) -> Option<([f64; 3], (f64, f64))> {
        let ((x, z), _, left) = self.point_at(join, at)?;
        let (from, _) = self.ends(join)?;
        let target = from + at;
        let y = match self.heights.as_slice() {
            [] => 0.0,
            heights => {
                let k = self
                    .along
                    .partition_point(|&a| a <= target)
                    .saturating_sub(1)
                    .min(self.route.len() - 2);
                let span = self.along[k + 1] - self.along[k];
                let t = if span > 0.0 {
                    ((target - self.along[k]) / span).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                heights[k] + t * (heights[k + 1] - heights[k])
            }
        };
        Some(([x, y, z], left))
    }

    /// The joins: the stage pairs, in order.
    pub fn joins(&self) -> impl Iterator<Item = [u32; 2]> + '_ {
        self.spans.windows(2).map(|w| [w[0].number, w[1].number])
    }

    /// The join `join` (the index of its first stage): the metres along the route at its two ends.
    pub fn ends(&self, join: usize) -> Option<(f64, f64)> {
        let (a, b) = (self.spans.get(join)?, self.spans.get(join + 1)?);
        Some((self.along[a.last], self.along[b.first]))
    }

    /// The route's segment (from checkpoint `k` to `k + 1`) nearest to `p`, with where along it
    /// the nearest point lies (0 to 1).
    fn nearest_segment(&self, p: (f64, f64)) -> (usize, f64) {
        let mut best = (0usize, 0.0f64, f64::INFINITY);
        for k in 0..self.route.len() - 1 {
            let (a, b) = (self.route[k], self.route[k + 1]);
            let (dx, dz) = (b.0 - a.0, b.1 - a.1);
            let squared = dx * dx + dz * dz;
            let t = if squared > 0.0 {
                (((p.0 - a.0) * dx + (p.1 - a.1) * dz) / squared).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let d = length(p.0 - a.0 - t * dx, p.1 - a.1 - t * dz);
            if d < best.2 {
                best = (k, t, d);
            }
        }
        (best.0, best.1)
    }

    /// Where a place on the plan lies against the join nearest to it along the route.
    pub fn locate(&self, p: (f64, f64)) -> Option<Place> {
        let (k, t) = self.nearest_segment(p);
        let (a, b) = (self.route[k], self.route[k + 1]);
        let here = self.along[k] + t * (self.along[k + 1] - self.along[k]);
        let join = (0..self.spans.len() - 1).min_by(|&i, &j| {
            let miss = |n: usize| {
                let (from, to) = self.ends(n).unwrap_or((0.0, 0.0));
                (from - here).max(here - to).max(0.0)
            };
            miss(i).total_cmp(&miss(j))
        })?;
        let (from, to) = self.ends(join)?;
        let (tx, tz) = (b.0 - a.0, b.1 - a.1);
        let norm = length(tx, tz);
        let (rx, rz) = (p.0 - (a.0 + t * tx), p.1 - (a.1 + t * tz));
        // The left of the direction of travel on the plan (x right, z ahead when facing +z... the
        // sign is the cross product, as the debug window has always named the sides).
        let side = if norm > 0.0 {
            (rx * -tz + rz * tx) / norm
        } else {
            0.0
        };
        Some(Place {
            join,
            stages: [self.spans[join].number, self.spans[join + 1].number],
            at: here - from,
            to_second: to - here,
            side,
        })
    }

    /// The route's place `at` metres from the first end of join `join`, with the route's direction
    /// there (a unit vector) and the unit vector to the left of it (the side that `Place::side`
    /// counts as positive).
    pub fn point_at(&self, join: usize, at: f64) -> Option<RoutePoint> {
        let (from, _) = self.ends(join)?;
        let target = (from + at).clamp(0.0, self.along[self.along.len() - 1]);
        let k = self
            .along
            .partition_point(|&a| a <= target)
            .saturating_sub(1)
            .min(self.route.len() - 2);
        let span = self.along[k + 1] - self.along[k];
        let t = if span > 0.0 {
            (target - self.along[k]) / span
        } else {
            0.0
        };
        let (a, b) = (self.route[k], self.route[k + 1]);
        let (tx, tz) = (b.0 - a.0, b.1 - a.1);
        let norm = length(tx, tz).max(1e-9);
        let (dx, dz) = (tx / norm, tz / norm);
        // `locate`'s side is (r x -t_z + r_z x t_x): the left normal is (-dz, dx).
        Some(((a.0 + t * tx, a.1 + t * tz), (dx, dz), (-dz, dx)))
    }
}

/// How far along the road from a join's first end (the first stage's finish) its view looks, in
/// metres.
pub const JOIN_LOOK_AHEAD: f64 = 30.0;

impl RouteFrame {
    /// A view of the join `join`: the first stage's finish (its last checkpoint, with its height)
    /// and the place [`JOIN_LOOK_AHEAD`] metres on along the route that the view looks toward.
    pub fn join_view(&self, join: usize) -> Option<([f64; 3], [f64; 3])> {
        let (at, _) = self.place_at(join, 0.0)?;
        let (toward, _) = self.place_at(join, JOIN_LOOK_AHEAD)?;
        Some((at, toward))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three stages along x: checkpoints 0 .. 9 (stage 1: 0 .. 2), 10 m apart, stage 2: 5 .. 6,
    /// stage 3: 9.
    fn frame() -> RouteFrame {
        let route: Vec<(f64, f64)> = (0..10).map(|i| (f64::from(i) * 10.0, 0.0)).collect();
        RouteFrame::new(
            route,
            vec![
                StageSpan {
                    number: 41,
                    first: 0,
                    last: 2,
                },
                StageSpan {
                    number: 42,
                    first: 5,
                    last: 6,
                },
                StageSpan {
                    number: 43,
                    first: 9,
                    last: 9,
                },
            ],
        )
        .unwrap()
    }

    #[test]
    fn a_place_is_measured_along_the_join_and_to_a_side() {
        let f = frame();
        let p = f.locate((33.0, 4.0)).unwrap();
        assert_eq!(p.stages, [41, 42]);
        assert!((p.at - 13.0).abs() < 1e-9, "{}", p.at);
        assert!((p.to_second - 17.0).abs() < 1e-9);
        assert!(
            p.left(),
            "z positive of a route running along +x is to the left: {p:?}"
        );
        assert!((p.side - 4.0).abs() < 1e-9 || (p.side + 4.0).abs() < 1e-9);
        let q = f.locate((33.0, -4.0)).unwrap();
        assert_eq!(q.left(), !p.left());
        // Inside the second stage: the second join's, negative metres to the first end's.
        let inside = f.locate((55.0, 0.0)).unwrap();
        assert_eq!(inside.stages, [41, 42]);
        assert!((inside.to_second + 5.0).abs() < 1e-9);
    }

    #[test]
    fn a_point_at_gives_the_place_back() {
        let f = frame();
        for (at, side) in [(13.0, 4.0), (2.5, -6.0), (20.0, 0.5)] {
            let (c, _, left) = f.point_at(0, at).unwrap();
            let p = (c.0 + left.0 * side, c.1 + left.1 * side);
            let placed = f.locate(p).unwrap();
            assert!((placed.at - at).abs() < 1e-9, "{placed:?}");
            assert!((placed.side - side).abs() < 1e-9, "{placed:?}");
        }
    }

    #[test]
    fn a_route_that_does_not_fit_its_stages_is_refused() {
        assert!(RouteFrame::new(vec![(0.0, 0.0), (1.0, 0.0)], vec![]).is_err());
        let spans = vec![
            StageSpan {
                number: 1,
                first: 0,
                last: 1,
            },
            StageSpan {
                number: 2,
                first: 1,
                last: 5,
            },
        ];
        assert!(RouteFrame::new(vec![(0.0, 0.0), (1.0, 0.0)], spans).is_err());
    }
}
