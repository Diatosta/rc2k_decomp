//! What an entry the course is built from will do, drawn over the course shown until the course is
//! built again (the build takes its time, and the player chooses when): a barrier run's foot and
//! top with posts, a wall of trees' line with posts (moved, or dropped), the outline of the road's
//! land made wider or lower, and the land lit to a value.
//!
//! The shapes are measured against the route (`join_frame::RouteFrame`: the checkpoints, with their
//! heights), the way the entries are made at a place, and not against the road the builder will lay:
//! where an entry names no distance from the road's middle the shapes take `Reach::edge`, the
//! distance the caller takes the road's edge to be. They show where and how much, not the exact
//! faces.

use crate::Direction;
use crate::course_joins::{JoinId, ends_of};
use crate::doc_entries::DocEntry;
use crate::join_doc::Entry;
use crate::join_frame::RouteFrame;
use crate::joins::{EASE_SPAN, SideText};

/// The most samples along a stretch: a longer stretch is sampled more sparsely.
const MOST_SAMPLES: usize = 40;
/// The least metres between samples: more than the length up to which an editor takes a line for
/// the pole of a mark (5 m), which it hides where the scene stands before it; a stretch is drawn
/// whole.
const LEAST_STEP: f64 = 6.0;
/// The metres between a run's or a wall's posts.
const POST_STEP: f64 = 5.0;
/// A barrier run's height when the entry names none (about a barrier's).
const RUN_HEIGHT: f64 = 1.0;
/// How tall a wall of trees is drawn.
const TREES_HEIGHT: f64 = 8.0;
/// How far past the road's edge a dropped wall of trees is drawn (the wall's own place is the
/// stage's to say).
const TREES_BEYOND_EDGE: f64 = 4.0;
/// How wide the lit land is drawn past the road's edge.
const LIGHT_REACH: f64 = 8.0;
/// The metres the shapes stand above the route's line, so that the road does not hide them.
const LIFT: f64 = 0.15;

/// The distances the shapes take where the entry names none.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    /// The road's edge, in metres from the route.
    pub edge: f64,
}

/// What a shape shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// The route along the stretch.
    Route,
    /// A barrier run.
    Run,
    /// A wall of trees where it will stand.
    Trees,
    /// A wall of trees that will be taken away.
    Dropped,
    /// The road's land's new edge.
    Land,
    /// Land lit to this value (0 dark to 255 full).
    Light(u8),
}

/// A line of a preview, in metres on the course (x, y up, z).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub a: [f64; 3],
    pub b: [f64; 3],
    pub look: Look,
}

/// A quad of a preview to be filled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fill {
    pub corners: [[f64; 3]; 4],
    pub look: Look,
}

/// The shapes of one entry at one place of the course, and a word to say what it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Preview {
    pub lines: Vec<Line>,
    pub fills: Vec<Fill>,
    pub label: ([f64; 3], String),
}

/// The places of the course (the index of each join's first stage) where the joins an entry is
/// filed under stand: the course's stages `ids` driven the ways `ways`. A join the course takes
/// twice is built twice, as a copy: both places.
pub fn join_places_of(entry: &DocEntry, ids: &[u32], ways: &[Direction]) -> Vec<usize> {
    crate::course_joins::joins_of(ids, ways)
        .iter()
        .enumerate()
        .filter(|(n, join)| filed_here(entry, **join, ways, *n))
        .map(|(n, _)| n)
        .collect()
}

fn filed_here(entry: &DocEntry, join: JoinId, ways: &[Direction], n: usize) -> bool {
    match &entry.to {
        None => join.stages[0] == entry.join,
        Some(to) => {
            join.stages == [entry.join, to.stage] && ends_of(ways[n], ways[n + 1]) == to.ends
        }
    }
}

/// The stretch an entry is about: its stage, side, from and to (`None`: not an entry the course is
/// built from).
fn stretch_of(entry: &Entry) -> Option<(u32, SideText, f64, f64)> {
    Some(match entry {
        Entry::Run(r) => (r.stage, r.side, r.from, r.to),
        Entry::Ground(g) => (g.stage, g.side, g.from, g.to),
        Entry::TreeWall(w) => (w.stage, w.side, w.from, w.to),
        Entry::Light(l) => (l.stage, l.side, l.from, l.to),
        _ => return None,
    })
}

/// The route along a stretch: each sample's place, the unit vector to the stretch's side on the
/// plan, and how much of an eased change the stretch has there (0 to 1).
struct Along {
    places: Vec<([f64; 3], (f64, f64), f64)>,
}

impl Along {
    /// The place `out` metres to the side of sample `k`, `up` metres above the route.
    fn at(&self, k: usize, out: f64, up: f64) -> [f64; 3] {
        let (p, side, _) = self.places[k];
        [p[0] + side.0 * out, p[1] + LIFT + up, p[2] + side.1 * out]
    }

    fn weight(&self, k: usize) -> f64 {
        self.places[k].2
    }

    fn len(&self) -> usize {
        self.places.len()
    }
}

/// The samples of join `join`'s route along the stretch of `entry`.
fn along(frame: &RouteFrame, join: usize, entry: &Entry) -> Option<Along> {
    let (stage, side, from, to) = stretch_of(entry)?;
    let stages = frame.stages_of(join)?;
    let (first, last) = frame.ends(join)?;
    let length = last - first;
    // Metres from the road's first end: at the second stage's end they count back from its start.
    let (a, b) = if stage == stages[0] {
        (from, to)
    } else if stage == stages[1] {
        (length - to, length - from)
    } else {
        return None;
    };
    if b <= a || a.is_nan() || b.is_nan() {
        return None;
    }
    let step = ((b - a) / MOST_SAMPLES as f64).max(LEAST_STEP);
    let count = ((b - a) / step).ceil() as usize;
    let ramp = EASE_SPAN.min((b - a) / 2.0);
    let sign = match side {
        SideText::Left => 1.0,
        SideText::Right => -1.0,
    };
    let places = (0..=count)
        .map(|k| {
            let at = (a + step * k as f64).min(b);
            let (p, left) = frame.place_at(join, at)?;
            let eased = |t: f64| {
                let t = t.clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            };
            let weight = eased((at - a) / ramp).min(eased((b - at) / ramp));
            Some((p, (left.0 * sign, left.1 * sign), weight))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Along { places })
}

/// Lines between the samples' places `out(k)` metres out and `up(k)` metres up.
fn line_along(
    along: &Along,
    look: Look,
    out: impl Fn(usize) -> f64,
    up: impl Fn(usize) -> f64,
) -> Vec<Line> {
    (1..along.len())
        .map(|k| Line {
            a: along.at(k - 1, out(k - 1), up(k - 1)),
            b: along.at(k, out(k), up(k)),
            look,
        })
        .collect()
}

/// Posts `height` metres tall at `out` metres, about every `POST_STEP` metres along.
fn posts(along: &Along, look: Look, out: f64, height: f64, step: f64) -> Vec<Line> {
    let every = ((POST_STEP / step).round() as usize).max(1);
    (0..along.len())
        .filter(|k| k % every == 0 || *k + 1 == along.len())
        .map(|k| Line {
            a: along.at(k, out, 0.0),
            b: along.at(k, out, height),
            look,
        })
        .collect()
}

/// The preview of `entry` at the course's join `join` (`None`: not an entry the course is built
/// from, or its stage is not one of the join's).
pub fn preview(frame: &RouteFrame, join: usize, entry: &Entry, reach: Reach) -> Option<Preview> {
    let along = along(frame, join, entry)?;
    let n = along.len();
    // The metres between samples (all but the last are evenly spaced).
    let step = if n > 2 {
        let (a, b) = (along.places[0].0, along.places[1].0);
        ((b[0] - a[0]).powi(2) + (b[2] - a[2]).powi(2))
            .sqrt()
            .max(LEAST_STEP)
    } else {
        LEAST_STEP
    };
    let mut lines = line_along(&along, Look::Route, |_| 0.0, |_| 0.0);
    let mut fills = Vec::new();
    let (word, label_out, label_up) = match entry {
        Entry::Run(r) => {
            let out = r.distance.unwrap_or(reach.edge);
            let height = r.height.unwrap_or(RUN_HEIGHT);
            lines.extend(line_along(&along, Look::Run, |_| out, |_| 0.0));
            lines.extend(line_along(&along, Look::Run, |_| out, |_| height));
            lines.extend(posts(&along, Look::Run, out, height, step));
            (
                format!("barrier run {:.0}-{:.0} m", r.from, r.to),
                out,
                height,
            )
        }
        Entry::TreeWall(w) => {
            // Drawn as a wall: its line on the ground, its top and upright posts.
            let (look, out, word) = match (w.action.as_str(), w.distance) {
                ("move", Some(distance)) => (
                    Look::Trees,
                    distance,
                    format!("wall of trees at {distance:.0} m"),
                ),
                _ => (
                    Look::Dropped,
                    reach.edge + TREES_BEYOND_EDGE,
                    format!("trees dropped ({})", w.part.as_deref().unwrap_or("both")),
                ),
            };
            lines.extend(line_along(&along, look, |_| out, |_| 0.0));
            lines.extend(line_along(&along, look, |_| out, |_| TREES_HEIGHT));
            lines.extend(posts(&along, look, out, TREES_HEIGHT, step));
            (word, out, TREES_HEIGHT)
        }
        Entry::Ground(g) => {
            let edge = reach.edge;
            let out = |k: usize| edge + g.widen * along.weight(k);
            let down = |k: usize| -g.lower * along.weight(k);
            lines.extend(line_along(&along, Look::Land, out, down));
            lines.extend(line_along(&along, Look::Land, |_| edge, |_| 0.0));
            lines.push(Line {
                a: along.at(0, edge, 0.0),
                b: along.at(0, out(0), down(0)),
                look: Look::Land,
            });
            lines.push(Line {
                a: along.at(n - 1, edge, 0.0),
                b: along.at(n - 1, out(n - 1), down(n - 1)),
                look: Look::Land,
            });
            let middle = n / 2;
            (
                format!("land +{:.0} m wide, {:.1} m lower", g.widen, g.lower),
                out(middle),
                down(middle),
            )
        }
        Entry::Light(l) => {
            let look = Look::Light(l.value);
            let (near, far) = (reach.edge, reach.edge + LIGHT_REACH);
            fills.extend((1..n).map(|k| Fill {
                corners: [
                    along.at(k - 1, near, 0.0),
                    along.at(k - 1, far, 0.0),
                    along.at(k, far, 0.0),
                    along.at(k, near, 0.0),
                ],
                look,
            }));
            lines.extend(line_along(&along, look, |_| near, |_| 0.0));
            lines.extend(line_along(&along, look, |_| far, |_| 0.0));
            (format!("land lit {}", l.value), far, 0.0)
        }
        _ => return None,
    };
    let label = along.at(n / 2, label_out, label_up + 1.0);
    Some(Preview {
        lines,
        fills,
        label: (label, word),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::join_frame::StageSpan;
    use crate::joins::{GroundText, LightText, RunText, TreeWallText};

    /// Two stages joined by a road along +x: stage 41's checkpoints 0 .. 2 (0 to 20 m), the road
    /// from 20 m to 120 m, stage 42's 12 .. 14; the route climbs 1 m in 10.
    fn frame() -> RouteFrame {
        let route: Vec<(f64, f64)> = (0..15).map(|i| (f64::from(i) * 10.0, 0.0)).collect();
        let heights = (0..15).map(f64::from).collect();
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
                    first: 12,
                    last: 14,
                },
            ],
        )
        .unwrap()
        .with_heights(heights)
        .unwrap()
    }

    const REACH: Reach = Reach { edge: 4.0 };

    fn run(stage: u32, side: SideText, from: f64, to: f64) -> Entry {
        Entry::Run(RunText {
            stage,
            side,
            from,
            to,
            height: Some(1.5),
            distance: Some(6.0),
            picture: None,
        })
    }

    #[test]
    fn a_run_stands_at_its_distance_on_its_side_from_its_stages_end() {
        let p = preview(&frame(), 0, &run(41, SideText::Left, 0.0, 20.0), REACH).unwrap();
        let runs: Vec<&Line> = p.lines.iter().filter(|l| l.look == Look::Run).collect();
        assert!(!runs.is_empty());
        // From stage 41's end (x 20) to 20 m along, 6 m to the left of a route along +x (+z... the
        // left is the frame's: -z for +x), the feet on the route's height plus the lift.
        let (_, left) = frame().place_at(0, 0.0).unwrap();
        for l in &runs {
            for p in [l.a, l.b] {
                assert!((20.0 - 1e-9..=40.0 + 1e-9).contains(&p[0]), "{p:?}");
                assert!((p[2] - 6.0 * left.1).abs() < 1e-9, "{p:?}");
            }
        }
        // Posts as tall as the run.
        assert!(
            runs.iter()
                .any(|l| (l.b[1] - l.a[1] - 1.5).abs() < 1e-9 && l.a[0] == l.b[0])
        );
        // At the second stage's end the metres count back from its start (x 120): 100 to 120.
        let p = preview(&frame(), 0, &run(42, SideText::Right, 0.0, 20.0), REACH).unwrap();
        for l in p.lines.iter().filter(|l| l.look == Look::Run) {
            assert!((100.0 - 1e-9..=120.0 + 1e-9).contains(&l.a[0]), "{l:?}");
            assert!((l.a[2] + 6.0 * left.1).abs() < 1e-9, "{l:?}");
        }
        // The route under it climbs with the checkpoints.
        let route = p.lines.iter().find(|l| l.look == Look::Route).unwrap();
        assert!((route.a[1] - (route.a[0] / 10.0 + LIFT)).abs() < 1e-9);
    }

    #[test]
    fn an_entry_of_another_stage_or_of_no_stretch_has_no_preview() {
        assert!(preview(&frame(), 0, &run(43, SideText::Left, 0.0, 20.0), REACH).is_none());
        assert!(preview(&frame(), 0, &run(41, SideText::Left, 20.0, 20.0), REACH).is_none());
    }

    #[test]
    fn the_land_widens_and_lowers_easing_in_and_out() {
        let ground = Entry::Ground(GroundText {
            stage: 41,
            side: SideText::Left,
            from: 0.0,
            to: 40.0,
            widen: 10.0,
            lower: 2.0,
        });
        let p = preview(&frame(), 0, &ground, REACH).unwrap();
        let land: Vec<&Line> = p.lines.iter().filter(|l| l.look == Look::Land).collect();
        let (_, left) = frame().place_at(0, 0.0).unwrap();
        let out = |q: [f64; 3]| q[2] / left.1;
        let widest = land.iter().map(|l| out(l.a)).fold(0.0, f64::max);
        assert!((widest - 14.0).abs() < 1e-9, "{widest}");
        // At the stretch's ends the land is as it was: the edge.
        let first = land.iter().map(|l| l.a[0]).fold(f64::INFINITY, f64::min);
        assert!(
            land.iter()
                .filter(|l| l.a[0] == first)
                .all(|l| (out(l.a) - 4.0).abs() < 1e-9)
        );
        assert!(p.label.1.contains("+10 m"));
    }

    #[test]
    fn a_dropped_wall_of_trees_is_crossed_out_and_a_moved_one_stands_at_its_distance() {
        let wall = |action: &str, distance| {
            Entry::TreeWall(TreeWallText {
                stage: 41,
                side: SideText::Right,
                from: 0.0,
                to: 20.0,
                action: action.to_owned(),
                part: None,
                distance,
            })
        };
        let dropped = preview(&frame(), 0, &wall("drop", None), REACH).unwrap();
        assert!(dropped.lines.iter().any(|l| l.look == Look::Dropped));
        assert!(dropped.label.1.starts_with("trees dropped"));
        // A wall: lines along the ground and along the top, and upright posts; nothing slanted.
        let walls: Vec<&Line> = dropped
            .lines
            .iter()
            .filter(|l| l.look == Look::Dropped)
            .collect();
        assert!(walls.iter().any(|l| is_along(l, 0.0)));
        assert!(walls.iter().any(|l| is_along(l, TREES_HEIGHT)));
        assert!(walls.iter().any(|l| l.a[0] == l.b[0] && l.a[2] == l.b[2]));
        assert!(walls.iter().all(|l| is_along(l, 0.0)
            || is_along(l, TREES_HEIGHT)
            || (l.a[0] == l.b[0] && l.a[2] == l.b[2])));
        let moved = preview(&frame(), 0, &wall("move", Some(30.0)), REACH).unwrap();
        let (_, left) = frame().place_at(0, 0.0).unwrap();
        assert!(
            moved
                .lines
                .iter()
                .filter(|l| l.look == Look::Trees)
                .all(|l| (l.a[2] + 30.0 * left.1).abs() < 1e-9)
        );
    }

    /// Whether a line runs along the route at `up` metres above it (the test route climbs 1 m in
    /// 10, so both ends are that far above the route's height there).
    fn is_along(l: &Line, up: f64) -> bool {
        let above = |p: [f64; 3]| p[1] - p[0] / 10.0 - LIFT;
        (l.a[0] != l.b[0] || l.a[2] != l.b[2])
            && (above(l.a) - up).abs() < 1e-6
            && (above(l.b) - up).abs() < 1e-6
    }

    #[test]
    fn lit_land_is_filled_with_its_value() {
        let light = Entry::Light(LightText {
            stage: 41,
            side: SideText::Left,
            from: 0.0,
            to: 20.0,
            value: 90,
        });
        let p = preview(&frame(), 0, &light, REACH).unwrap();
        assert!(!p.fills.is_empty());
        assert!(p.fills.iter().all(|f| f.look == Look::Light(90)));
    }

    #[test]
    fn an_entry_is_previewed_at_every_place_of_its_join() {
        use crate::doc_entries::JoinTo;
        let ids = [41, 42, 41, 42];
        let ways = [Direction::Forward; 4];
        let entry = |to| DocEntry {
            join: 41,
            to,
            entry: run(41, SideText::Left, 0.0, 20.0),
        };
        assert_eq!(join_places_of(&entry(None), &ids, &ways), [0, 2]);
        let full = entry(Some(JoinTo {
            stage: 42,
            ends: ends_of(Direction::Forward, Direction::Forward),
        }));
        assert_eq!(join_places_of(&full, &ids, &ways), [0, 2]);
        let other_ends = entry(Some(JoinTo {
            stage: 42,
            ends: ends_of(Direction::Backward, Direction::Forward),
        }));
        assert!(join_places_of(&other_ends, &ids, &ways).is_empty());
    }
}
