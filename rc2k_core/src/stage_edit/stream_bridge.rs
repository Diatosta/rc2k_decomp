//! A small bridge where a stream line passes under a road: the road keeps its height and its faces
//! (they are the deck), the stream's channel runs on under them, dipped so that there is room under
//! the road, and the channel's two mouths at the road's edges are closed by stone walls with an arch
//! picture over the opening (the way the game's own culverts are made, as a picture whose arch is
//! see-through). Nothing under or beside the deck is driven on (the game's own bridges are the same).
//!
//! This module holds the rules that need no faces: where a stream crosses a road, whether a bridge
//! fits there (and if not, how far off it is), the deck's heights and how the water dips toward it.
//! `stream` lays the channel and the walls with them.

use super::EditError;
use super::look::Look;
use super::road_line::{FordSpan, TieRoad};
use super::trouble::{Cause, Warning, Where};
use crate::math::portable;
use serde::{Deserialize, Serialize};
use std::ops::RangeInclusive;

/// The headroom between the water and the road above it, in millimetres.
pub const HEADROOMS: RangeInclusive<i32> = 600..=4000;
/// The headroom a new bridge has, in millimetres.
pub const DEFAULT_HEADROOM: i32 = 1500;
/// How far from the bridge, in metres, the water has risen back to where it would be without it.
pub const RAMP: f64 = 6.0;
/// The least and the most the road may be wide where it crosses the stream (its built width, in
/// metres): a bridge is small.
pub const LEAST_DECK: f64 = 3.0;
pub const MOST_DECK: f64 = 24.0;
/// The most, in degrees, the stream may cross the road off square.
pub const MOST_SKEW: f64 = 25.0;
/// The most, in degrees, the road may turn within a stream's reach of the bridge.
pub const MOST_BEND: f64 = 10.0;
/// How much room, in metres, a junction or a ford of the road leaves beside the bridge's walls.
const JUNCTION_ROOM: f64 = 3.0;
/// How much of the stream, in metres, there is to be each side of the bridge: the channel's closing
/// taper and a little more (the water's dip needs the channel open).
pub const END_ROOM: f64 = super::stream::TAPER + 2.0;
/// A mouth this close, in metres, to one of the stream's cross-sections takes its place.
const SNAP: f64 = 0.3;
/// How closely a face has to lie inside a road's built width, in metres, to be part of its deck.
const DECK_TOLERANCE: f64 = 0.02;

/// The texture kinds a bridge's pictures are of, and where a game stage has them: the arch (the
/// window of picture 182 whose opening is see-through) and the plain stone, as Bothwell's culvert
/// has them (stage 72, textures 171 and 173).
pub const ARCH_KIND: u32 = 2912;
pub const STONE_KIND: u32 = 2914;
pub const PICTURES_FROM: (u32, usize, usize) = (72, 171, 173);

/// The stage's textures of a bridge's two pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pictures {
    pub arch: u16,
    pub stone: u16,
}

/// How a stream passes under a road.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bridge {
    /// How far above the water the road lies where the stream passes under it, in millimetres.
    pub headroom: i32,
    /// The picture over the opening of each mouth (its arch is see-through).
    pub arch: Look,
    /// The picture of the stone beside the opening.
    pub stone: Look,
}

impl Default for Bridge {
    fn default() -> Self {
        Self {
            headroom: DEFAULT_HEADROOM,
            arch: Look::default(),
            stone: Look::default(),
        }
    }
}

impl Bridge {
    /// A new bridge with the pictures `pictures`.
    pub fn with_pictures(pictures: Pictures) -> Self {
        Self {
            arch: Look {
                texture: pictures.arch,
                ..Look::default()
            },
            stone: Look {
                texture: pictures.stone,
                ..Look::default()
            },
            ..Self::default()
        }
    }

    /// Why the bridge's numbers are past what a bridge may have, if they are (the pictures are looked
    /// at by `problem`). The banks may be any width: a narrow bank is a steeper one.
    pub fn limit_problem(&self, label: &str) -> Option<String> {
        if !HEADROOMS.contains(&self.headroom) {
            return Some(format!(
                "{label}: the bridge's headroom is {} mm, it must be {} to {}",
                self.headroom,
                HEADROOMS.start(),
                HEADROOMS.end()
            ));
        }
        None
    }

    /// Why the bridge cannot be made, if it cannot.
    pub fn problem(&self, label: &str) -> Option<String> {
        if self.arch.texture == 0 || self.stone.texture == 0 {
            return Some(format!(
                "{label}: choose the bridge's arch and stone pictures first"
            ));
        }
        self.limit_problem(label)
    }
}

/// The two mouths of a bridge: the numbers of the cross-sections at the road's edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub from: usize,
    pub to: usize,
}

/// A place of the plan in metres.
type V2 = [f64; 2];

/// A stream's crossing of a road: where the stream meets the road's built edge on the way in and on
/// the way out, the road's number in the list and the way along the road there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crossing {
    pub road: usize,
    pub way: f64,
    pub enter: V2,
    pub leave: V2,
}

fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn length(a: V2) -> f64 {
    (a[0] * a[0] + a[1] * a[1]).sqrt()
}

fn dot(a: V2, b: V2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn cross(a: V2, b: V2) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

/// The angle between two directions, in degrees (0 to 180).
fn angle_between(a: V2, b: V2) -> f64 {
    portable::atan2(cross(a, b).abs(), dot(a, b)).to_degrees()
}

fn say(at: V2) -> String {
    format!("{:.1}, {:.1}", at[0], at[1])
}

/// The place on the segment from `outside` to `inside` where the stream reaches the road's built
/// edge (`inside` lies within it, `outside` does not).
fn edge_between(road: &TieRoad, outside: V2, inside: V2) -> V2 {
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    let at = |t: f64| {
        [
            outside[0] + (inside[0] - outside[0]) * t,
            outside[1] + (inside[1] - outside[1]) * t,
        ]
    };
    for _ in 0..40 {
        let mid = (lo + hi) / 2.0;
        if road.nearest_built(at(mid)).2 < 0.0 {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    at((lo + hi) / 2.0)
}

/// The length of the path `stations` from its start to place `at` on segment `k` (the segment from
/// `stations[k]`).
fn way_to(stations: &[V2], k: usize, at: V2) -> f64 {
    let before: f64 = stations[..=k]
        .windows(2)
        .map(|w| length(sub(w[1], w[0])))
        .sum();
    before + length(sub(at, stations[k]))
}

/// How a road's direction differs, in degrees, at two ways.
fn turn_between(road: &TieRoad, a: f64, b: f64) -> f64 {
    angle_between(road.direction(a), road.direction(b))
}

/// Every crossing of the path `stations` over the roads `roads` (each with its number in the list,
/// its fords and the road): where it enters and leaves the road's built width. A crossing at a road's
/// ford is the ford's, and is left out. The first refusal names the road and the place: the bridge
/// does not fit there (how far off it is is told). A stream that starts or ends on the road has no
/// bridge there (its stretch on the road is left out), and a bridge too near a junction or a ford
/// is built: a warning with its place goes to `warnings` for each.
/// `reach` is the channel's half width.
pub fn crossings(
    stations: &[V2],
    roads: &[(usize, Vec<FordSpan>, &TieRoad)],
    reach: f64,
    label: &str,
    road_label: &dyn Fn(usize) -> String,
    warnings: &mut Vec<Warning>,
) -> Result<Vec<Crossing>, EditError> {
    let n = stations.len();
    let mut found: Vec<(usize, Crossing)> = Vec::new();
    for (number, fords, road) in roads {
        let inside: Vec<bool> = stations
            .iter()
            .map(|&p| road.nearest_built(p).2 < 0.0)
            .collect();
        let mut i = 0;
        while i < n {
            if !inside[i] {
                i += 1;
                continue;
            }
            let first = i;
            while i < n && inside[i] {
                i += 1;
            }
            let last = i - 1;
            let name = road_label(*number);
            if first == 0 || last + 1 == n {
                // The line begins or ends on the road: no bridge can carry it there, and the
                // stretch on the road is left out of the stream (told here with its place).
                let at = stations[if first == 0 { 0 } else { n - 1 }];
                warnings.push(
                    Warning::new(
                        Where::ground(at),
                        format!(
                            "{label} {} {name} at {}: a stream passes under a road, it does not begin or end on one, so no bridge is made there and the stretch of the stream on the road is left out (move the end of the line off the road, or past it)",
                            if first == 0 { "begins on" } else { "ends on" },
                            say(at)
                        ),
                    )
                    .because(Cause::StreamOnRoad),
                );
                continue;
            }
            let enter = edge_between(road, stations[first - 1], stations[first]);
            let leave = edge_between(road, stations[last + 1], stations[last]);
            let way = (road.nearest_built(enter).0 + road.nearest_built(leave).0) / 2.0;
            if fords.iter().any(|f| (f.from..=f.to).contains(&way)) {
                continue;
            }
            let crossing = Crossing {
                road: *number,
                way,
                enter,
                leave,
            };
            check_fit(road, &name, label, reach, &crossing, warnings)?;
            found.push((first - 1, crossing));
        }
    }
    found.sort_by_key(|f| f.0);
    // The room the line leaves to each side of a bridge, and between two.
    let mut spots: Vec<(f64, f64, &Crossing)> = Vec::new();
    for (k, crossing) in &found {
        spots.push((
            way_to(stations, *k, crossing.enter),
            way_to(stations, *k, crossing.leave),
            crossing,
        ));
    }
    let total: f64 = stations.windows(2).map(|w| length(sub(w[1], w[0]))).sum();
    for (from, to, crossing) in &spots {
        let road = roads
            .iter()
            .find(|r| r.0 == crossing.road)
            .map(|r| r.2)
            .ok_or_else(|| EditError::new(format!("{label}: a crossing of an unknown road")))?;
        if *from < END_ROOM {
            return Err(too_little_room(
                label,
                &road_label(crossing.road),
                road,
                crossing.enter,
                *from,
                "first",
            ));
        }
        if total - *to < END_ROOM {
            return Err(too_little_room(
                label,
                &road_label(crossing.road),
                road,
                crossing.leave,
                total - *to,
                "last",
            ));
        }
    }
    for pair in spots.windows(2) {
        let gap = pair[1].0 - pair[0].1;
        if gap < 2.0 * RAMP {
            return Err(EditError::at(
                Where::ground(pair[1].2.enter),
                format!(
                    "{label} has two bridges {gap:.1} m apart, at {} and {}: the water needs {:.0} m between bridges to dip and rise",
                    say(pair[0].2.enter),
                    say(pair[1].2.enter),
                    2.0 * RAMP
                ),
            ));
        }
    }
    Ok(found.into_iter().map(|(_, c)| c).collect())
}

/// The refusal of a bridge over `road` (called `name`) whose stream has only `room` metres past the
/// road's built edge, at `edge`, to its `end` point: it says where the edge is (asphalt, verge,
/// sidewalk), so that the room can be told from what the view shows, and how far to move the point.
fn too_little_room(
    label: &str,
    name: &str,
    road: &TieRoad,
    edge: V2,
    room: f64,
    end: &str,
) -> EditError {
    let (way, side, _) = road.nearest_built(edge);
    let half = road.half_width(way);
    let walk = road.edge(side, way) - half;
    let built = road.built_edge(side, way);
    let verge = built - half - walk;
    let parts = if walk > 0.0 {
        format!("asphalt {half:.1} m, verge {verge:.1} m, sidewalk {walk:.1} m")
    } else {
        format!("asphalt {half:.1} m, verge {verge:.1} m")
    };
    EditError::at(
        Where::ground(edge),
        format!(
            "{label} passes under {name} {way:.0} m along it with only {room:.1} m of stream between the road's built edge and the stream's {end} point: a bridge needs {END_ROOM:.0} m of stream each side of the road (the channel closes and dips there). The built edge is {built:.1} m from the road's middle ({parts}); move the stream's {end} point {:.1} m further from the road, or end the stream before the road (the place is marked in the view: {})",
            END_ROOM - room,
            say(edge)
        ),
    )
}

/// Whether the bridge fits where `crossing` is: the deck's width, how square the stream crosses, a
/// straight road. The refusal says by how much it does not. A junction or a ford beside it does
/// not refuse: the bridge is built and the warning says by how much it is too near.
fn check_fit(
    road: &TieRoad,
    name: &str,
    label: &str,
    reach: f64,
    crossing: &Crossing,
    warnings: &mut Vec<Warning>,
) -> Result<(), EditError> {
    let deck = length(sub(crossing.leave, crossing.enter));
    if !(LEAST_DECK..=MOST_DECK).contains(&deck) {
        return Err(EditError::at(
            Where::ground(crossing.enter),
            format!(
                "{label} crosses {name} at {} where its built width is {deck:.1} m: a small bridge needs {LEAST_DECK:.0} to {MOST_DECK:.0} m",
                say(crossing.enter)
            ),
        ));
    }
    let across = sub(crossing.leave, crossing.enter);
    // How far the stream's way lies from square to the road: the angle to the road's normal.
    let skew = (90.0 - angle_between(across, road.direction(crossing.way))).abs();
    if skew > MOST_SKEW {
        return Err(EditError::at(
            Where::ground(crossing.enter),
            format!(
                "{label} crosses {name} at {} {skew:.0} degrees off square: a bridge needs {MOST_SKEW:.0} at the most (turn the stream's points so that it meets the road squarely)",
                say(crossing.enter)
            ),
        ));
    }
    let window = reach + 4.0;
    let bend = turn_between(road, crossing.way - window, crossing.way + window);
    if bend > MOST_BEND {
        return Err(EditError::at(
            Where::ground(crossing.enter),
            format!(
                "{label} crosses {name} at {} where the road turns {bend:.0} degrees within {window:.0} m each side of it: a bridge needs a road that turns {MOST_BEND:.0} at the most (move the crossing to a straight)",
                say(crossing.enter)
            ),
        ));
    }
    // The bridge's span along the road is the channel's width round the crossing; a junction's zone
    // or a ford's water keeps `JUNCTION_ROOM` clear of it.
    for (from, to, junction) in road.cut_zones() {
        let (span_from, span_to) = (crossing.way - reach, crossing.way + reach);
        let gap = (from - span_to).max(span_from - to);
        if gap < JUNCTION_ROOM {
            let (what, took) = if junction {
                (
                    "a junction",
                    "the mouths of the road that meets it and their kerbs",
                )
            } else {
                ("a ford", "its water and ramps")
            };
            warnings.push(Warning::new(
                Where::ground(crossing.enter),
                format!(
                    "{label} crosses {name} at {} {:.1} m along it, where the bridge's span ({:.1} to {:.1} m) is {:.1} m from {what} of the road that takes {from:.1} to {to:.1} m of it ({took}): a bridge needs {JUNCTION_ROOM:.0} m clear or its mouths and the junction's faces overlap (move the crossing along the road)",
                    say(crossing.enter),
                    crossing.way,
                    span_from,
                    span_to,
                    gap.max(0.0)
                ),
            ));
        }
    }
    Ok(())
}

/// The path `stations` with a station at each crossing's two mouths and one `STOP_ZONE` metres
/// outside each (a place within `SNAP` of a station is that station moved onto it), and the numbers
/// of the mouths' stations. The cell between a mouth and its guard is the wall that stops the car.
pub fn with_mouths(stations: &[V2], crossings: &[Crossing]) -> (Vec<V2>, Vec<Span>) {
    let n = stations.len();
    let mut moved = stations.to_vec();
    let mut mouth = vec![false; n];
    let mut taken = vec![false; n];
    let mut inserted: Vec<Vec<(V2, bool)>> = vec![Vec::new(); n];
    for crossing in crossings {
        let across = sub(crossing.leave, crossing.enter);
        let way = length(across);
        let d = if way > 0.0 {
            [across[0] / way, across[1] / way]
        } else {
            [1.0, 0.0]
        };
        let guard = |at: V2, sign: f64| {
            [
                at[0] + d[0] * STOP_ZONE * sign,
                at[1] + d[1] * STOP_ZONE * sign,
            ]
        };
        for (at, is_mouth) in [
            (guard(crossing.enter, -1.0), false),
            (crossing.enter, true),
            (crossing.leave, true),
            (guard(crossing.leave, 1.0), false),
        ] {
            let k = (0..n - 1)
                .min_by(|&a, &b| {
                    segment_miss(stations, a, at).total_cmp(&segment_miss(stations, b, at))
                })
                .unwrap_or(0);
            let onto = [k, k + 1]
                .into_iter()
                .find(|&j| length(sub(at, moved[j])) < SNAP && !taken[j]);
            match onto {
                Some(j) => {
                    moved[j] = at;
                    taken[j] = true;
                    mouth[j] = is_mouth;
                }
                None => inserted[k].push((at, is_mouth)),
            }
        }
    }
    let mut path: Vec<V2> = Vec::with_capacity(n + 4 * crossings.len());
    let mut marked: Vec<usize> = Vec::with_capacity(2 * crossings.len());
    for k in 0..n {
        path.push(moved[k]);
        if mouth[k] {
            marked.push(path.len() - 1);
        }
        let from = moved[k];
        inserted[k].sort_by(|a, b| length(sub(a.0, from)).total_cmp(&length(sub(b.0, from))));
        for &(at, is_mouth) in &inserted[k] {
            path.push(at);
            if is_mouth {
                marked.push(path.len() - 1);
            }
        }
    }
    let spans = marked
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&[from, to]| Span { from, to })
        .collect();
    (path, spans)
}

/// How far place `at` lies from segment `k` of the path.
fn segment_miss(stations: &[V2], k: usize, at: V2) -> f64 {
    let (a, b) = (stations[k], stations[k + 1]);
    let ab = sub(b, a);
    let len2 = dot(ab, ab);
    let t = if len2 == 0.0 {
        0.0
    } else {
        (dot(sub(at, a), ab) / len2).clamp(0.0, 1.0)
    };
    length(sub(at, [a[0] + ab[0] * t, a[1] + ab[1] * t]))
}

/// How far, in metres, before a mouth the channel's ground is a wall to the car: the game's ground
/// search finds the road above a car once its wheels are under the deck's edge, so the wall has to
/// stand before that (the car stops in the channel, short of the arch).
pub const STOP_ZONE: f64 = 0.5;

/// How a deck and its approaches stand along a stretch of the stream.
#[derive(Clone, Debug, PartialEq)]
pub struct Deck {
    /// Whether the cross-section is under the road (from one mouth to the other, both included).
    pub under: Vec<bool>,
    /// The road's surface at each cross-section, inside and, as its nearest mouth has it, outside.
    pub top: Vec<f64>,
    /// How far the water has dipped at each cross-section, 1 under the road and from the mouths
    /// outwards falling to 0 in `RAMP` metres.
    pub dip: Vec<f64>,
    /// Whether the cell between cross-sections `c` and `c + 1` lies within `STOP_ZONE` metres of a
    /// mouth, outside the road.
    pub blocked: Vec<bool>,
}

impl Deck {
    /// The deck of the bridges `spans` over cross-sections `ways` metres along the stretch, the
    /// ground's heights at the line `centre` (the road's own, inside).
    pub fn new(spans: &[Span], ways: &[f64], centre: &[f64]) -> Self {
        let n = ways.len();
        let mut deck = Deck {
            under: vec![false; n],
            top: centre.to_vec(),
            dip: vec![0.0; n],
            blocked: vec![false; n.saturating_sub(1)],
        };
        for span in spans {
            let Span { from, to } = *span;
            let (top_in, top_out) = if to > from + 1 {
                (centre[from + 1], centre[to - 1])
            } else {
                (centre[from], centre[to])
            };
            let (w0, w1) = (ways[from], ways[to]);
            for c in 0..n.saturating_sub(1) {
                if (c < from && w0 - ways[c + 1] < STOP_ZONE - 0.01)
                    || (c >= to && ways[c] - w1 < STOP_ZONE - 0.01)
                {
                    deck.blocked[c] = true;
                }
            }
            for i in 0..n {
                let (top, d) = if i < from {
                    (top_in, ways[from] - ways[i])
                } else if i > to {
                    (top_out, ways[i] - ways[to])
                } else {
                    deck.under[i] = true;
                    let t = if w1 > w0 {
                        (ways[i] - w0) / (w1 - w0)
                    } else {
                        0.0
                    };
                    (top_in + (top_out - top_in) * t, 0.0)
                };
                let dip = (1.0 - d / RAMP).clamp(0.0, 1.0);
                if dip > deck.dip[i] {
                    deck.dip[i] = dip;
                    deck.top[i] = top;
                }
            }
        }
        deck
    }

    /// Whether the cell between cross-sections `c` and `c + 1` is a wall to the car (see `STOP_ZONE`).
    pub fn cell_blocked(&self, c: usize) -> bool {
        self.blocked[c]
    }

    /// Whether the cell between cross-sections `c` and `c + 1` is under the road.
    pub fn cell_under(&self, c: usize) -> bool {
        self.under[c] && self.under[c + 1]
    }
}

/// Whether the face with `corners` (x, z in metres) lies inside the built width of one of `roads`:
/// it is part of a deck and a stream is not cut into it.
pub fn on_deck(corners: &[V2], roads: &[&TieRoad]) -> bool {
    !corners.is_empty()
        && roads.iter().any(|road| {
            corners
                .iter()
                .all(|&c| road.nearest_built(c).2 <= DECK_TOLERANCE)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bridge_needs_its_pictures_and_a_headroom_in_range_whatever_the_banks() {
        let bridge = Bridge {
            arch: Look {
                texture: 3,
                ..Look::default()
            },
            stone: Look {
                texture: 4,
                ..Look::default()
            },
            ..Bridge::default()
        };
        assert_eq!(bridge.problem("Stream 1"), None);
        let why = Bridge::default().problem("Stream 1").expect("none");
        assert!(why.contains("pictures"), "{why}");
        let high = Bridge {
            headroom: 5000,
            ..bridge
        };
        assert!(high.problem("Stream 1").unwrap().contains("5000"));
    }

    #[test]
    fn the_deck_lies_under_the_mouths_and_the_water_dips_toward_it() {
        let ways: Vec<f64> = (0..20).map(|i| f64::from(i) * 2.0).collect();
        let centre: Vec<f64> = (0..20).map(|_| 10.0).collect();
        let deck = Deck::new(&[Span { from: 8, to: 11 }], &ways, &centre);
        assert_eq!(
            deck.under.iter().filter(|&&u| u).count(),
            4,
            "{:?}",
            deck.under
        );
        assert!((8..=11).all(|i| deck.under[i] && deck.dip[i] == 1.0));
        assert!(deck.cell_under(9) && !deck.cell_under(7) && !deck.cell_under(11));
        // The cell next to each mouth, outside the road, is a wall (its guard station is at
        // `STOP_ZONE`): 7 before the first, 11 after the second.
        let blocked: Vec<usize> = (0..19).filter(|&c| deck.cell_blocked(c)).collect();
        assert_eq!(blocked, vec![7, 11]);
        // Two metres out the dip is two thirds of the way back, RAMP out none.
        assert!((deck.dip[7] - (1.0 - 2.0 / RAMP)).abs() < 1.0e-12);
        assert_eq!(deck.dip[4], 0.0);
        assert_eq!(deck.dip[17], 0.0);
        assert!(deck.top.iter().all(|&t| (t - 10.0).abs() < 1.0e-12));
    }

    #[test]
    fn a_sloping_road_gives_each_station_its_own_top() {
        let ways: Vec<f64> = (0..10).map(|i| f64::from(i) * 2.0).collect();
        let centre = [5.0, 5.0, 5.0, 5.0, 5.0, 5.2, 5.4, 5.4, 5.4, 5.4];
        let deck = Deck::new(&[Span { from: 3, to: 7 }], &ways, &centre);
        // The mouths take the road's height one cross-section inside.
        assert!((deck.top[3] - 5.0).abs() < 1.0e-12, "{:?}", deck.top);
        assert!((deck.top[7] - 5.4).abs() < 1.0e-12);
        assert!((deck.top[5] - 5.2).abs() < 1.0e-9);
        // Outside, a station has its nearest mouth's top.
        assert!((deck.top[9] - 5.4).abs() < 1.0e-12);
    }

    #[test]
    fn a_mouth_takes_the_place_of_a_station_it_is_near_and_is_added_otherwise() {
        let stations: Vec<V2> = (0..10).map(|i| [f64::from(i) * 2.0, 0.0]).collect();
        let crossing = Crossing {
            road: 0,
            way: 0.0,
            enter: [8.1, 0.0],
            leave: [13.0, 0.0],
        };
        let (path, spans) = with_mouths(&stations, &[crossing]);
        assert_eq!(path.len(), 13);
        assert_eq!(spans, vec![Span { from: 5, to: 8 }]);
        assert_eq!(path[5], [8.1, 0.0]);
        assert_eq!(path[8], [13.0, 0.0]);
        // A guard station half a metre out of each mouth.
        assert_eq!(path[4], [7.6, 0.0]);
        assert_eq!(path[9], [13.5, 0.0]);
        assert!(path.windows(2).all(|w| w[1][0] > w[0][0]));
    }
}
