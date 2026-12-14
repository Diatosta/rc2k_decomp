//! Where a refusal of the road builder is: the line, how far along it, the points either side of
//! the place, and the place on the ground. The editor shows it in the view (a marker and the
//! stretch of road at fault) and frames the camera on it.

/// A place on a road line that a refusal is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Where {
    /// The check number of the road line; none while the builder has not yet told which line it was
    /// laying (`EditError::on_line` fills it in).
    pub line: Option<u32>,
    /// How far along the line, in millimetres; none for a refusal that is about a point or a
    /// junction, not a stretch.
    pub along_mm: Option<u32>,
    /// The points of the line either side of the place, counted from 0 (the same one twice for a
    /// refusal about one point, or before the first and after the last).
    pub between: (usize, usize),
    /// The place on the ground, in millimetres: x and z.
    pub at: [i32; 2],
    /// What is wrong with the road's heights here, when that is what the refusal is about (the
    /// editor offers to mend it: `height_fix`).
    pub height: Option<HeightTrouble>,
}

/// What a refusal about a road's heights is, with what its mending needs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeightTrouble {
    /// The road is not level where another road meets it: the junction takes this much road each
    /// side of the place, in millimetres.
    Uneven { zone_mm: u32 },
}

/// Something the build laid as asked that may look or drive wrong: the words, with the place they
/// are about. The build is made all the same, and the editor rings every warning of the last build
/// where it is (kept beside the build, not in it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    /// What may be wrong, in words (they tell the place too).
    pub message: String,
    /// Where on the road it is.
    pub place: Where,
    /// What it is about, for those that more than one part of the build finds.
    pub cause: Cause,
}

/// What a warning is about, where two parts of the build may both find the same trouble.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    /// Anything else.
    General,
    /// Two roads that do not meet come nearer than their widths.
    RoadsTooNear,
    /// A stream begins, ends or runs on a road that has neither a ford nor a bridge there.
    StreamOnRoad,
}

impl Warning {
    /// A warning with these words (which tell the place themselves) about `place`.
    pub fn new(place: Where, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            place,
            cause: Cause::General,
        }
    }

    /// The same warning, about `cause`.
    pub fn because(self, cause: Cause) -> Self {
        Self { cause, ..self }
    }

    /// `warnings` without the later ones that tell of what an earlier one of the same cause (other
    /// than `General`) already told within `reach` metres on the ground.
    pub fn once_each(warnings: Vec<Warning>, reach: f64) -> Vec<Warning> {
        let mut kept: Vec<Warning> = Vec::with_capacity(warnings.len());
        for warning in warnings {
            let told = warning.cause != Cause::General
                && kept.iter().any(|k| {
                    k.cause == warning.cause && {
                        let (dx, dz) = (
                            f64::from(k.place.at[0] - warning.place.at[0]),
                            f64::from(k.place.at[1] - warning.place.at[1]),
                        );
                        (dx * dx + dz * dz).sqrt() <= reach * 1000.0
                    }
                });
            if !told {
                kept.push(warning);
            }
        }
        kept
    }
}

/// How far the stretch of road at fault reaches each side of the place, in metres.
pub const STRETCH: f64 = 15.0;

impl Where {
    /// The place `way` metres along a line whose points are at the ways `point_ways`, at `at`
    /// (metres on the ground).
    pub fn along(point_ways: &[f64], way: f64, at: [f64; 2]) -> Self {
        Self {
            line: None,
            along_mm: Some((way.max(0.0) * 1000.0).round() as u32),
            between: between_points(point_ways, way),
            at: at.map(|m| (m * 1000.0).round() as i32),
            height: None,
        }
    }

    /// The place of point `k` of a line (at `at`, in metres on the ground).
    pub fn point(k: usize, at: [f64; 2]) -> Self {
        Self {
            line: None,
            along_mm: None,
            between: (k, k),
            at: at.map(|m| (m * 1000.0).round() as i32),
            height: None,
        }
    }

    /// A place on the ground that is on no road line (a stream's crossing): `at` in metres.
    pub fn ground(at: [f64; 2]) -> Self {
        Self {
            line: None,
            along_mm: None,
            between: (0, 0),
            at: at.map(|m| (m * 1000.0).round() as i32),
            height: None,
        }
    }

    /// The same place, as a trouble with the road's heights.
    pub fn with_height(self, trouble: HeightTrouble) -> Self {
        Self {
            height: Some(trouble),
            ..self
        }
    }

    /// The same place on line `id`.
    pub fn on(self, id: u32) -> Self {
        Self {
            line: Some(id),
            ..self
        }
    }

    /// The metres along the line, if it is a stretch.
    pub fn along_m(&self) -> Option<f64> {
        self.along_mm.map(|mm| f64::from(mm) / 1000.0)
    }

    /// How the place is told in a message: "943 m along it, between points 9 and 10" (points are
    /// counted from 1 there, as the panel counts them).
    pub fn say(&self) -> String {
        let (a, b) = (self.between.0 + 1, self.between.1 + 1);
        let points = if a == b {
            format!("at point {a}")
        } else {
            format!("between points {a} and {b}")
        };
        match self.along_m() {
            Some(m) => format!("{m:.0} m along it, {points}"),
            None => points,
        }
    }
}

/// The points either side of the place `way` metres along a line whose points are at `ways` (in
/// the line's order, rising): the last point at or before it and the next. Before the first point
/// it is the first twice, after the last the last twice.
pub fn between_points(ways: &[f64], way: f64) -> (usize, usize) {
    let Some(last) = ways.len().checked_sub(1) else {
        return (0, 0);
    };
    let after = ways.partition_point(|&w| w <= way);
    match after {
        0 => (0, 0),
        n if n > last => (last, last),
        n => (n - 1, n),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_between_the_points_either_side_of_it() {
        let ways = [0.0, 100.0, 300.0, 900.0];
        assert_eq!(between_points(&ways, 50.0), (0, 1));
        assert_eq!(between_points(&ways, 100.0), (1, 2));
        assert_eq!(between_points(&ways, 899.0), (2, 3));
    }

    #[test]
    fn beyond_the_ends_it_is_the_end_point_twice() {
        let ways = [10.0, 20.0];
        assert_eq!(between_points(&ways, 0.0), (0, 0));
        assert_eq!(between_points(&ways, 25.0), (1, 1));
        assert_eq!(between_points(&[], 5.0), (0, 0));
    }

    #[test]
    fn the_place_is_told_with_points_counted_from_one() {
        let spot = Where::along(&[0.0, 900.0, 1000.0], 943.0, [1.0, -2.5]);
        assert_eq!(spot.say(), "943 m along it, between points 2 and 3");
        assert_eq!(spot.at, [1000, -2500]);
        assert_eq!(Where::point(4, [0.0, 0.0]).say(), "at point 5");
    }
}
