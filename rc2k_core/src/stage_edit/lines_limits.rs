//! The limits of the numbers a line's panel takes, in one place: the panel clamps what is typed
//! to them (the `clamp_*` functions) and the file loader refuses a line past them
//! (`beyond_limits`), so that the editor can never save a value its own loader refuses.

use super::lines::{
    LEAST_SPACING, Line, MOST_HEIGHT, MOST_OFFSET, MOST_SPACING, Poles, Spec, Wall,
};
use super::lines_follow::{LEAST_REACH, MOST_REACH};
use super::lines_tie::{LEAST_PIECE, MOST_DISTANCE, Tie};

/// The most thickness of a wall's block, in millimetres.
pub const MOST_THICKNESS: i32 = 20_000;
/// The furthest along a road a tie may reach, in millimetres: 100 km, twice the width of the world
/// box the road's points lie in.
pub const MOST_ALONG: i32 = 100_000_000;
/// The shortest stretch of road a tie runs along, in millimetres.
const LEAST_STRETCH: i32 = (LEAST_PIECE * 1000.0) as i32;

/// A wall's height, in millimetres: 1 to `MOST_HEIGHT`.
pub fn clamp_height(mm: i32) -> i32 {
    mm.clamp(1, MOST_HEIGHT)
}

/// The height of a layer above the first, in millimetres: 1 to `MOST_HEIGHT`.
pub fn clamp_band_height(mm: i32) -> i32 {
    mm.clamp(1, MOST_HEIGHT)
}

/// The spacing of posts or poles, in millimetres.
pub fn clamp_spacing(mm: i32) -> i32 {
    mm.clamp(LEAST_SPACING, MOST_SPACING)
}

/// A wall block's thickness, in millimetres: 0 (upright faces) to `MOST_THICKNESS`.
pub fn clamp_thickness(mm: i32) -> i32 {
    mm.clamp(0, MOST_THICKNESS)
}

/// How far a pole stands off the line, in millimetres, either side.
pub fn clamp_offset(mm: i32) -> i32 {
    mm.clamp(-MOST_OFFSET, MOST_OFFSET)
}

/// The snap reach, in millimetres.
pub fn clamp_reach(mm: i32) -> i32 {
    mm.clamp(LEAST_REACH, MOST_REACH)
}

/// A tie's distance from the road's edge, in millimetres.
pub fn clamp_tie_distance(mm: i32) -> i32 {
    mm.clamp(0, MOST_DISTANCE)
}

/// A tie's end along the road, in millimetres: at least a stretch past `from`, at most `MOST_ALONG`.
pub fn clamp_tie_to(from: i32, mm: i32) -> i32 {
    mm.clamp(
        from.saturating_add(LEAST_STRETCH).min(MOST_ALONG),
        MOST_ALONG,
    )
}

/// A tie's start along the road, in millimetres: 0 up to a stretch before `to`.
pub fn clamp_tie_from(to: i32, mm: i32) -> i32 {
    mm.min(to.saturating_sub(LEAST_STRETCH)).max(0)
}

impl Tie {
    /// The tie with every number inside the limits the loader holds (the stretch kept a piece long).
    pub fn clamped(self) -> Tie {
        let from = clamp_tie_from(self.to.min(MOST_ALONG), self.from);
        Tie {
            from,
            to: clamp_tie_to(from, self.to),
            distance: clamp_tie_distance(self.distance),
            ..self
        }
    }
}

fn outside(what: &str, label: &str, value: i32, least: i32, most: i32) -> String {
    format!("{label}: the {what} is {value} mm, it must be {least} to {most}")
}

/// Why a line's numbers are past the limits, if any is. Checked when a file is read.
pub fn beyond(line: &Line) -> Option<String> {
    let label = line.label();
    let spacing = line
        .spec
        .spacing()
        .filter(|s| !(LEAST_SPACING..=MOST_SPACING).contains(s))
        .map(|s| outside("spacing", &label, s, LEAST_SPACING, MOST_SPACING));
    let own = match line.spec {
        Spec::Wall(w) => wall_beyond(&w, &label),
        Spec::Poles(p) => poles_beyond(&p, &label),
        Spec::Road(r) => r.limit_problem(&label),
        Spec::Stream(t) => t.limit_problem(&label),
    };
    spacing.or(own).or_else(|| {
        let tie = line.tie?;
        if tie.to > MOST_ALONG {
            return Some(outside("end of the tie", &label, tie.to, 0, MOST_ALONG));
        }
        (!(0..=MOST_ALONG).contains(&tie.from))
            .then(|| outside("start of the tie", &label, tie.from, 0, MOST_ALONG))
    })
}

fn wall_beyond(w: &Wall, label: &str) -> Option<String> {
    if w.snap && !(LEAST_REACH..=MOST_REACH).contains(&w.reach) {
        return Some(outside(
            "snap reach",
            label,
            w.reach,
            LEAST_REACH,
            MOST_REACH,
        ));
    }
    if !(1..=MOST_HEIGHT).contains(&w.height) {
        return Some(outside("height", label, w.height, 1, MOST_HEIGHT));
    }
    if !(0..=MOST_THICKNESS).contains(&w.thickness) {
        return Some(outside("thickness", label, w.thickness, 0, MOST_THICKNESS));
    }
    w.more
        .iter()
        .find(|b| b.height > MOST_HEIGHT)
        .map(|b| outside("height of a layer", label, b.height, 1, MOST_HEIGHT))
}

fn poles_beyond(p: &Poles, label: &str) -> Option<String> {
    (p.offset.unsigned_abs() > MOST_OFFSET.unsigned_abs())
        .then(|| outside("offset", label, p.offset, -MOST_OFFSET, MOST_OFFSET))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_edit::lines::{LinePoint, WallBand};
    use crate::stage_edit::road_line::{Road, RoadSide};

    fn wall_line(wall: Wall) -> Line {
        let mut line = Line::new(1, Spec::Wall(Wall { texture: 3, ..wall }));
        line.points = vec![LinePoint::new(0, 0), LinePoint::new(10_000, 0)];
        line
    }

    #[test]
    fn a_road_with_numbers_past_the_limits_is_refused_when_read() {
        let mut road = Road::default();
        let mut line = Line::new(1, Spec::Road(road));
        line.points = vec![LinePoint::new(0, 0), LinePoint::new(10_000, 0)];
        assert!(beyond(&line).is_none(), "no pictures yet is still read");
        road.first.half_width = i32::MAX;
        let mut wide = line.clone();
        wide.spec = Spec::Road(road);
        assert!(beyond(&wide).unwrap().contains("half width"));
    }

    #[test]
    fn a_stream_that_cannot_be_built_is_still_read() {
        use crate::stage_edit::stream::Stream;
        let stream = Stream {
            depth: 2500,
            width: 3000,
            ..Stream::default()
        };
        let mut line = Line::new(1, Spec::Stream(stream));
        line.points = vec![LinePoint::new(0, 0), LinePoint::new(10_000, 0)];
        assert_eq!(
            beyond(&line),
            None,
            "within every limit: read, refused at Apply"
        );
        assert!(stream.problem(&line.label()).is_some());
    }

    #[test]
    fn what_the_panel_clamps_to_the_loader_takes_and_one_past_it_is_refused() {
        let at = |h, s, t, r| Wall {
            height: h,
            spacing: s,
            thickness: t,
            reach: r,
            ..Wall::default()
        };
        let top = at(MOST_HEIGHT, MOST_SPACING, MOST_THICKNESS, MOST_REACH);
        let bottom = at(1, LEAST_SPACING, 0, LEAST_REACH);
        assert!(beyond(&wall_line(top)).is_none());
        assert!(beyond(&wall_line(bottom)).is_none());
        let wide = at(i32::MAX, i32::MAX, i32::MAX, i32::MAX);
        let clamped = Wall {
            height: clamp_height(wide.height),
            spacing: clamp_spacing(wide.spacing),
            thickness: clamp_thickness(wide.thickness),
            reach: clamp_reach(wide.reach),
            ..wide
        };
        assert_eq!(clamped, top);
        assert!(beyond(&wall_line(wide)).is_some());
        for (value, expect) in [(MOST_HEIGHT + 1, false), (MOST_HEIGHT, true), (0, false)] {
            assert_eq!(
                beyond(&wall_line(at(value, 4000, 0, 500))).is_none(),
                expect
            );
        }
        assert!(beyond(&wall_line(at(1500, MOST_SPACING + 1, 0, 500))).is_some());
        assert!(beyond(&wall_line(at(1500, LEAST_SPACING - 1, 0, 500))).is_some());
        assert!(beyond(&wall_line(at(1500, 4000, MOST_THICKNESS + 1, 500))).is_some());
        assert!(beyond(&wall_line(at(1500, 4000, -1, 500))).is_some());
        assert_eq!(clamp_thickness(-5), 0);
    }

    #[test]
    fn layers_poles_and_ties_agree_with_their_clamps() {
        let mut wall = Wall::default();
        wall.more[0] = WallBand {
            height: clamp_band_height(i32::MAX),
            texture: 1,
        };
        assert!(beyond(&wall_line(wall)).is_none());
        wall.more[0].height = MOST_HEIGHT + 1;
        assert!(beyond(&wall_line(wall)).is_some());

        for offset in [i32::MIN, i32::MAX] {
            let mut line = Line::new(
                1,
                Spec::Poles(Poles {
                    kind: 2,
                    offset: clamp_offset(offset),
                    ..Poles::default()
                }),
            );
            assert!(beyond(&line).is_none());
            line.spec = Spec::Poles(Poles {
                kind: 2,
                offset,
                ..Poles::default()
            });
            assert!(beyond(&line).is_some());
        }

        let tie = Tie {
            road: 1,
            side: RoadSide::Left.into(),
            from: 5_000,
            to: i32::MAX,
            distance: i32::MAX,
            round: false,
        }
        .clamped();
        assert_eq!((tie.to, tie.distance), (MOST_ALONG, MOST_DISTANCE));
        assert!(tie.problem("t").is_none());
        let mut line = wall_line(Wall::default());
        line.tie = Some(tie);
        assert!(beyond(&line).is_none());
        line.tie = Some(Tie {
            to: MOST_ALONG + 1,
            ..tie
        });
        assert!(beyond(&line).is_some());
        // Ends squeezed together keep a piece between them.
        let short = Tie {
            from: 9_000,
            to: 9_100,
            ..tie
        }
        .clamped();
        assert!(short.problem("t").is_none());
        assert_eq!(clamp_tie_to(0, -4), LEAST_STRETCH);
    }

    #[test]
    fn a_stream_with_no_picture_is_read_but_one_with_numbers_past_the_limits_is_not() {
        use crate::stage_edit::stream::{DEPTHS, Stream, WIDTHS};
        let mut stream = Stream::default();
        let mut line = Line::new(1, Spec::Stream(stream));
        line.points = vec![LinePoint::new(0, 0), LinePoint::new(10_000, 0)];
        assert!(stream.problem("s").is_some(), "no picture yet");
        assert!(
            beyond(&line).is_none(),
            "a stream with no picture is still read"
        );
        for (width, depth) in [
            (*WIDTHS.start(), *DEPTHS.start()),
            (*WIDTHS.end(), *DEPTHS.end()),
        ] {
            stream.width = width;
            stream.depth = depth;
            line.spec = Spec::Stream(stream);
            assert!(beyond(&line).is_none(), "{width} {depth}");
        }
        stream.width = WIDTHS.end() + 1;
        line.spec = Spec::Stream(stream);
        assert!(beyond(&line).unwrap().contains("width"));
    }
}
