//! Streams: a line of points whose channel is cut into the ground and laid with the stage's water
//! picture, as the game's own stages have their streams: flat faces at the water's level with no
//! picture of their own and a water picture over them (as a ford's water is), above a bed the wheels
//! take as a wet surface (`switch::WET`, so the game's splash, sound and slowing happen by its own
//! rules) and dimly lit as the game's beds are (the water's picture washes a brightly lit bed out
//! to white), with banks that rise from the water's edge to the ground beside it.
//!
//! The channel is laid along the line from cross-sections every `STEP` metres. A cross-section is
//! six points: the ground's own height at each outer edge of the banks, the water's edge each side
//! at the water's level, and the bed's two corners below it (the sides slope down to the bed at
//! `BED_SLOPE`). The ground the channel covers is taken away (`lines_cut::cut_out`): the faces it
//! reaches are cut along the channel's edge and what lies outside is made again, so there is no gap
//! and nothing lies twice.
//!
//! The water's level follows the ground: under the lowest ground of a stretch of the channel by the
//! stream's `sink`, smoothed along the line so that the water falls and rises gently. At each end of
//! the line the channel closes by tapering to the ground's own height over `TAPER` metres, so that
//! nothing is left open there.
//!
//! Where the line comes near a road line's road it must pass at the road's ford (`road_ford`): the
//! road's water takes the stream's place there, and the channel stops short of the ford's banks at its
//! full width, walled up. Where a road has no ford (and no bridge) the stretch of the stream near it is
//! left out, and a warning names the place.
//!
//! Everything is worked out with the four basic operations and the square root only, so the same
//! line makes the same faces on every machine.

use super::EditError;
use super::image::{CourseImage, FaceBytes, Point, UNIT};
use super::lines::{Ground, Line, Made, follow_ground};
use super::lines_cut::{Cell, cut_out, places_of};
use super::look::{AddedFace, Look, switch};
use super::placement;
use super::road_ford::{BED_LIGHT, OPAQUE, WATER_LIGHT, smooth, water_look};
use super::road_line::{FordSpan, TieRoad};
use super::road_sections::RoadRun;
use super::stream_bridge::{self, Bridge, Deck, Span};
use super::trouble::{Cause, STRETCH, Warning, Where};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Millimetres in a metre.
const MM: f64 = 1000.0;
/// The widths of the water, in millimetres.
pub const WIDTHS: std::ops::RangeInclusive<i32> = 300..=30_000;
/// The depths of the bed below the water's level, in millimetres.
pub const DEPTHS: std::ops::RangeInclusive<i32> = 100..=3000;
/// The widths of the bank from the water's edge to where it meets the ground, in millimetres (none
/// is an upright side).
pub const BANKS: std::ops::RangeInclusive<i32> = 0..=30_000;
/// How far below the lowest ground beside it the water lies, in millimetres.
pub const SINKS: std::ops::RangeInclusive<i32> = 50..=2000;
/// How far across the bed's side runs for each metre it drops.
pub const BED_SLOPE: f64 = 1.0;
/// The least width of flat bed left between the two sides, in metres.
const LEAST_BED: f64 = 0.1;
/// The depth of water, in metres, below which none is laid (the bed lies as near as the depth buffer
/// separates).
const LEAST_WATER: f64 = 0.05;
/// How many cross-sections each side of a bridge's mouths are taken to be at the bridge.
const BRIDGE_WINDOW: usize = 2;
/// How far apart the cross-sections are along the line, in metres.
pub const STEP: f64 = 2.0;
/// The length, in metres, over which the channel closes at each end.
pub const TAPER: f64 = 8.0;
/// The most cross-sections a stream has.
pub const MOST_STATIONS: usize = 5000;
/// The least length of a piece of the stream that is laid, in metres (a shorter piece between the
/// end of the line and a road is left out).
const LEAST_RUN: f64 = 4.0;
/// How far, in metres, the channel is kept from a road's edge where there is no ford.
const ROAD_MARGIN: f64 = 1.0;
/// How many cross-sections each side of one the water's level is looked at (the lowest ground there
/// sets it), and how many each side it is averaged over.
const LOOK: usize = 3;
const AVERAGE: usize = 2;
/// The least that the line may turn at a cross-section, as the cosine of half the turn: a sharper
/// bend cannot be laid with a constant width.
const LEAST_COS: f64 = 0.5;
/// The least share of a cell's length its inner edge keeps on a bend (below it the channel folds).
const LEAST_INNER: f64 = 0.25;

/// What a stream line makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stream {
    /// The width of the water, in millimetres.
    pub width: i32,
    /// How far the bed lies below the water's level, in millimetres.
    pub depth: i32,
    /// The width of the bank each side, from the water's edge to where it meets the ground, in
    /// millimetres.
    pub bank: i32,
    /// How far the water lies below the lowest ground beside it, in millimetres.
    pub sink: i32,
    /// The water's picture (the picture over the water face; its kind turns it).
    pub water: Look,
    /// The picture of the bed; none (texture 0) takes the picture of the ground it lies on.
    pub bed: Look,
    /// The picture of the banks; none (`None`) takes the bed's (what a stream made before the banks
    /// had a picture of their own has), texture 0 the picture of the ground each lies on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub banks: Option<Look>,
    /// The pictures of the water after its first (the look's own), laid in turn along the stream and
    /// round again, as a road's run is (`RoadRun`).
    #[serde(default, skip_serializing_if = "RoadRun::is_empty")]
    pub water_run: RoadRun,
    /// The same for the bed.
    #[serde(default, skip_serializing_if = "RoadRun::is_empty")]
    pub bed_run: RoadRun,
    /// The same for the banks.
    #[serde(default, skip_serializing_if = "RoadRun::is_empty")]
    pub banks_run: RoadRun,
    /// Where the line passes under a road, a small bridge carries the road over the channel; none
    /// asks for a ford there (a road with neither refuses the stream).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bridge: Option<Bridge>,
}

/// Which of a stream's pictures a run of pictures is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamPart {
    Water,
    Bed,
    Banks,
}

impl StreamPart {
    pub const ALL: [StreamPart; 3] = [StreamPart::Water, StreamPart::Bed, StreamPart::Banks];

    pub fn name(self) -> &'static str {
        match self {
            StreamPart::Water => "water",
            StreamPart::Bed => "bed",
            StreamPart::Banks => "banks",
        }
    }
}

impl Stream {
    /// The picture and run of `part`: the look and the pictures after its first.
    pub fn part(&self, part: StreamPart) -> (Look, RoadRun) {
        match part {
            StreamPart::Water => (self.water, self.water_run),
            StreamPart::Bed => (self.bed, self.bed_run),
            StreamPart::Banks => (self.banks_look(), self.banks_run()),
        }
    }

    /// `part` laid with `textures` in order along the stream (the first is the look's own picture,
    /// the look's kind stays). Refused when there are none or too many. The banks have a picture of
    /// their own from now on.
    pub fn with_textures(mut self, part: StreamPart, textures: &[u16]) -> Result<Self, EditError> {
        let (first, run) = RoadRun::of_textures(textures).map_err(EditError::new)?;
        let (look, _) = self.part(part);
        let look = Look {
            texture: first,
            ..look
        };
        match part {
            StreamPart::Water => (self.water, self.water_run) = (look, run),
            StreamPart::Bed => (self.bed, self.bed_run) = (look, run),
            StreamPart::Banks => (self.banks, self.banks_run) = (Some(look), run),
        }
        Ok(self)
    }
}

impl Default for Stream {
    fn default() -> Self {
        Self {
            width: 4000,
            depth: 600,
            bank: 4000,
            sink: 300,
            water: Look::default(),
            bed: Look::default(),
            banks: Some(Look::default()),
            water_run: RoadRun::default(),
            bed_run: RoadRun::default(),
            banks_run: RoadRun::default(),
            bridge: None,
        }
    }
}

impl Stream {
    /// Why the stream cannot be made, if it cannot (`label` names it).
    pub fn problem(&self, label: &str) -> Option<String> {
        if self.water.texture == 0 {
            return Some(format!("{label}: choose the water's picture first"));
        }
        if let Some(why) = self.bridge.and_then(|b| b.problem(label)) {
            return Some(why);
        }
        for (name, look, run) in [
            ("bed", self.bed, self.bed_run),
            ("banks", self.banks_look(), self.banks_run),
        ] {
            if look.texture == 0 && !run.is_empty() {
                return Some(format!(
                    "{label}: the {name} have a run of pictures but no first picture (choose one, or take the run away)"
                ));
            }
        }
        if let Some(why) = self.limit_problem(label) {
            return Some(why);
        }
        let need = 2.0 * f64::from(self.depth) / MM * BED_SLOPE + LEAST_BED;
        // Compared in whole millimetres: the least width is a width a player can type.
        if f64::from(self.width.max(0)) < (need * MM).round() {
            return Some(format!(
                "{label}: the water is {:.1} m wide but a bed {:.1} m deep needs {need:.1} m (its sides slope), widen it or make it shallower",
                f64::from(self.width) / MM,
                f64::from(self.depth) / MM
            ));
        }
        None
    }

    /// Why the stream's numbers are past what a stream may have, if they are (the picture is not
    /// looked at: a stream that has none yet is a good line, and neither is whether the bed fits the
    /// water: a file holding such a stream is read, and its Apply refuses).
    pub fn limit_problem(&self, label: &str) -> Option<String> {
        for (name, value, range) in [
            ("width", self.width, &WIDTHS),
            ("depth", self.depth, &DEPTHS),
            ("bank", self.bank, &BANKS),
            ("sink", self.sink, &SINKS),
        ] {
            if !range.contains(&value) {
                return Some(format!(
                    "{label}: the {name} is {value} mm, it must be {} to {}",
                    range.start(),
                    range.end()
                ));
            }
        }
        if let Some(why) = self.bridge.and_then(|b| b.limit_problem(label)) {
            return Some(why);
        }
        None
    }

    /// The banks' picture: their own, or the bed's when they have none.
    pub fn banks_look(&self) -> Look {
        self.banks.unwrap_or(self.bed)
    }

    /// The banks' run: their own, or the bed's when the banks have no picture of their own.
    pub fn banks_run(&self) -> RoadRun {
        if self.banks.is_some() {
            self.banks_run
        } else {
            self.bed_run
        }
    }

    /// Half the width of the channel, water and banks, in metres.
    pub fn half_extent(&self) -> f64 {
        f64::from(self.width + 2 * self.bank) / MM / 2.0
    }
}

/// A road line's road as a stream meets it.
pub struct RoadRef<'a> {
    /// What the road is called.
    pub label: String,
    pub road: &'a TieRoad,
}

/// A place of the plan in metres.
type V2 = [f64; 2];

/// A cross-section's frame on the line: its place, the way the line goes and the way across it
/// (to the line's side the road builder calls the right), and how much an offset is stretched so
/// that the channel keeps its width round a bend.
#[derive(Clone, Copy, Debug)]
struct Frame {
    at: V2,
    across: V2,
    stretch: f64,
}

impl Frame {
    /// The place `offset` metres across from the line, measured square to the way it goes.
    fn place(&self, offset: f64) -> V2 {
        let o = offset * self.stretch;
        [
            self.at[0] + self.across[0] * o,
            self.at[1] + self.across[1] * o,
        ]
    }
}

fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn dot(a: V2, b: V2) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn length(a: V2) -> f64 {
    dot(a, a).sqrt()
}

fn unit(a: V2) -> V2 {
    let l = length(a);
    [a[0] / l, a[1] / l]
}

fn say(at: V2) -> String {
    format!("{:.1}, {:.1}", at[0], at[1])
}

/// The cross-sections' frames along `stations`, refused where the line bends too sharply for the
/// channel's width.
fn frames_of(stations: &[V2], reach: f64, label: &str) -> Result<Vec<Frame>, EditError> {
    let legs: Vec<V2> = stations.windows(2).map(|w| unit(sub(w[1], w[0]))).collect();
    let mut frames = Vec::with_capacity(stations.len());
    for (i, &at) in stations.iter().enumerate() {
        let (dir, cos) = if i == 0 {
            (legs[0], 1.0)
        } else if i == stations.len() - 1 {
            (legs[i - 1], 1.0)
        } else {
            let d = unit([legs[i - 1][0] + legs[i][0], legs[i - 1][1] + legs[i][1]]);
            (d, dot(d, legs[i - 1]))
        };
        if cos < LEAST_COS {
            return Err(EditError::new(format!(
                "{label} bends too sharply at {}: a stream turns by 120 degrees at the most (round the corner with a bend radius)",
                say(at)
            )));
        }
        frames.push(Frame {
            at,
            across: [-dir[1], dir[0]],
            stretch: 1.0 / cos,
        });
    }
    for (i, pair) in frames.windows(2).enumerate() {
        let run = sub(pair[1].at, pair[0].at);
        for side in [reach, -reach] {
            let along = dot(sub(pair[1].place(side), pair[0].place(side)), legs[i]);
            if along < LEAST_INNER * length(run) {
                return Err(EditError::new(format!(
                    "{label} bends too tightly for its width at {}: the banks fold over each other (a bend of {:.0} m radius at the least, or a narrower stream)",
                    say(pair[0].at),
                    reach + 1.0
                )));
            }
        }
    }
    Ok(frames)
}

/// What stands between a cross-section and the road beside it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Meets {
    /// The channel is clear of every road.
    Clear,
    /// A road's ford covers it: the cross-section is left to the ford.
    Ford,
    /// The channel reaches a road that has no ford here: the road's number in the list, the way
    /// along it.
    Road(usize, f64),
}

/// How the channel at `frame` meets the roads: its footprint (the line and both outer edges) comes
/// within a margin of a road's built width, verge and sidewalk with it, unless it is at a ford, which
/// keeps it out of the ford's bank as well.
fn meets(frame: &Frame, reach: f64, roads: &[(usize, Vec<FordSpan>, &TieRoad)]) -> Meets {
    let footprint = [frame.place(-reach), frame.at, frame.place(reach)];
    for (n, fords, road) in roads {
        for at in footprint {
            let (way, _, beyond) = road.nearest_built(at);
            if let Some(ford) = fords.iter().find(|f| (f.from..=f.to).contains(&way)) {
                if beyond < ford.bank + ROAD_MARGIN {
                    return Meets::Ford;
                }
            } else if beyond < ROAD_MARGIN {
                return Meets::Road(*n, way);
            }
        }
    }
    Meets::Clear
}

/// The ground's height at `at`, or why the stream cannot be laid there.
fn height_at(ground: &Ground, at: V2, label: &str, what: &str) -> Result<f64, EditError> {
    ground.at(at[0], at[1]).map(|g| g.0).ok_or_else(|| {
        EditError::new(format!(
            "{label}: no ground under {what} at {}: a stream is laid on ground only",
            say(at)
        ))
    })
}

/// A point of the course by place, with its height: the number it has, made if it is new.
struct Book<'a> {
    first: u32,
    places: &'a mut HashMap<Point, u32>,
}

impl Book<'_> {
    fn add(&mut self, made: &mut Made, at: V2, height: f64) -> u32 {
        let fixed = |v: f64| (v * f64::from(UNIT)).round() as i32;
        let p = [fixed(at[0]), fixed(height), fixed(at[1])];
        *self.places.entry(p).or_insert_with(|| {
            made.points.push(p);
            self.first + made.points.len() as u32 - 1
        })
    }
}

/// The ground's heights along the outer edge of a cell, from one cross-section's edge to the next
/// with a point where the ground bends between (within a couple of centimetres).
fn edge_chain(ground: &Ground, from: V2, to: V2, label: &str) -> Result<Vec<(V2, f64)>, EditError> {
    follow_ground(ground, &[from, to])
        .into_iter()
        .map(|p| Ok((p, height_at(ground, p, label, "the banks")?)))
        .collect()
}

/// The heights of the water's level along a stretch of `n` cross-sections: under the lowest ground
/// near each, smoothed.
fn water_levels(lowest: &[f64]) -> Vec<f64> {
    let n = lowest.len();
    let near: Vec<f64> = (0..n)
        .map(|i| {
            lowest[i.saturating_sub(LOOK)..=(i + LOOK).min(n - 1)]
                .iter()
                .copied()
                .fold(f64::MAX, f64::min)
        })
        .collect();
    (0..n)
        .map(|i| {
            let part = &near[i.saturating_sub(AVERAGE)..=(i + AVERAGE).min(n - 1)];
            part.iter().sum::<f64>() / part.len() as f64
        })
        .collect()
}

/// How far the channel has closed at the way `s` along a stretch `total` metres long: 0 at either
/// end, 1 from `TAPER` metres in. An end that `capped` does not close (it is walled up instead).
fn opened(s: f64, total: f64, capped: [bool; 2]) -> f64 {
    let from_start = if capped[0] { f64::MAX } else { s };
    let from_end = if capped[1] { f64::MAX } else { total - s };
    smooth((from_start.min(from_end) / TAPER).clamp(0.0, 1.0))
}

/// The faces and cuts of the stream line `line` (settings `stream`) over `ground`: the channel, laid
/// in each stretch of the line that no road lies across, and the ground faces of `cuttable` the
/// channel covers taken away. `roads` are the stage's roads (their ford decides where the stream may
/// pass them); `named` holds the faces the markers of the course name as their ground.
pub fn build_stream(
    line: &Line,
    stream: &Stream,
    ground: &Ground,
    image: &CourseImage,
    cuttable: &dyn Fn(u32) -> bool,
    named: &HashSet<u32>,
    roads: &[RoadRef<'_>],
) -> Result<Made, EditError> {
    if let Some(why) = line.problem() {
        return Err(EditError::new(why));
    }
    let label = line.label();
    let stations = line.path(STEP);
    if stations.len() < 2 || stations.len() > MOST_STATIONS {
        return Err(EditError::new(format!(
            "{label} makes {} cross-sections, it may make 2 to {MOST_STATIONS}",
            stations.len()
        )));
    }
    let reach = stream.half_extent();
    let fords: Vec<(usize, Vec<FordSpan>, &TieRoad)> = roads
        .iter()
        .enumerate()
        .map(|(n, r)| (n, r.road.fords(), r.road))
        .collect();
    // A bridge's mouths are cross-sections of their own, at the road's edges.
    let mut warnings = Vec::new();
    let found = match &stream.bridge {
        Some(_) => stream_bridge::crossings(
            &stations,
            &fords,
            reach,
            &label,
            &|n| roads[n].label.clone(),
            &mut warnings,
        )?,
        None => Vec::new(),
    };
    let (stations, spans) = stream_bridge::with_mouths(&stations, &found);
    let frames = frames_of(&stations, reach, &label)?;
    let mut states: Vec<Meets> = frames.iter().map(|f| meets(f, reach, &fords)).collect();
    // Beside a bridge's mouths the road is the bridge's, not a road the channel runs into.
    for span in &spans {
        let near = span.from.saturating_sub(BRIDGE_WINDOW)
            ..=(span.to + BRIDGE_WINDOW).min(states.len() - 1);
        for state in &mut states[near] {
            if matches!(state, Meets::Road(..)) {
                *state = Meets::Clear;
            }
        }
    }
    // A stretch of the channel that reaches a road with no ford (and no bridge) is left out of the
    // stream, as a ford's is; each such stretch is told with its place.
    let mut i = 0;
    while i < states.len() {
        let Meets::Road(n, way) = states[i] else {
            i += 1;
            continue;
        };
        let first = i;
        while i < states.len() && matches!(states[i], Meets::Road(m, _) if m == n) {
            i += 1;
        }
        warnings.push(
            Warning::new(
                Where::ground(frames[first].at),
                format!(
                    "{label} comes within {ROAD_MARGIN} m of {} at {}, {way:.0} m along it, where the road has no ford: the stretch of the stream there ({:.0} m) is left out; make a ford there (the road line's point near it: Make a ford here){}, or move the stream",
                    roads[n].label,
                    say(frames[first].at),
                    frames[first..i]
                        .windows(2)
                        .map(|w| length(sub(w[1].at, w[0].at)))
                        .sum::<f64>(),
                    if stream.bridge.is_some() {
                        " or lay the stream across the road to pass under it as a bridge"
                    } else {
                        ", or choose a bridge for the stream"
                    }
                ),
            )
            .because(Cause::StreamOnRoad),
        );
    }
    let deck_roads: Vec<&TieRoad> = found.iter().map(|c| roads[c.road].road).collect();
    let off_deck = |g: u32| cuttable(g) && !on_deck(image, g, &deck_roads);
    let first = image.points.len() as u32;
    let mut made = Made {
        warnings: Warning::once_each(warnings, STRETCH),
        ..Made::default()
    };
    let mut places = places_of(&made, first);
    let mut cells: Vec<Cell> = Vec::new();
    let mut candidates: Vec<u32> = Vec::new();
    let mut at = 0;
    let mut left_out = 0;
    let mut bridged = 0;
    while at < frames.len() {
        if states[at] != Meets::Clear {
            at += 1;
            continue;
        }
        let end = (at..frames.len())
            .find(|&i| states[i] != Meets::Clear)
            .unwrap_or(frames.len());
        let run = &frames[at..end];
        // A stretch that ends at a ford is walled up there; one that ends at the line's end closes.
        let capped = [
            at > 0 && states[at - 1] == Meets::Ford,
            end < frames.len() && states[end] == Meets::Ford,
        ];
        let total: f64 = run.windows(2).map(|w| length(sub(w[1].at, w[0].at))).sum();
        if run.len() < 2 || total < LEAST_RUN {
            left_out += 1;
        } else {
            let mut book = Book {
                first,
                places: &mut places,
            };
            let here: Vec<Span> = spans
                .iter()
                .filter(|s| s.from >= at && s.to < end)
                .map(|s| Span {
                    from: s.from - at,
                    to: s.to - at,
                })
                .collect();
            bridged += here.len();
            let under = stream.bridge.as_ref().map(|b| (here.as_slice(), b));
            let laid = lay_run(
                run, total, capped, stream, ground, image, &label, &off_deck, under, &mut book,
                &mut made,
            )?;
            cells.extend(laid.cells);
            candidates.extend(laid.candidates);
        }
        at = end;
    }
    if bridged < spans.len() {
        return Err(EditError::new(format!(
            "{label}: a bridge's mouths are not in one stretch of the channel (a ford or the line's end is between them)"
        )));
    }
    if left_out > 0 {
        made.notes.push(format!(
            "{left_out} piece(s) of {label} between the road's ford and the line's end are under {LEAST_RUN} m and left out"
        ));
    }
    if cells.is_empty() {
        return Err(EditError::new(format!(
            "{label}: no stretch of it is long enough to lay beside the roads"
        )));
    }
    candidates.sort_unstable();
    candidates.dedup();
    let cut = cut_out(
        &cells,
        &candidates,
        image,
        named,
        first,
        &mut made,
        &mut places,
    );
    if cut.faces == 0 {
        return Err(EditError::new(format!(
            "{label} crosses no ground face it may cut"
        )));
    }
    if cut.named > 0 {
        made.notes.push(format!(
            "{} face(s) of the ground were made again for the stream; {} marker(s) stood on them and now stand on the course's first face",
            cut.faces, cut.named
        ));
    }
    Ok(made)
}

/// A bridge's mouth: the wall across the channel at the road's edge.
struct Mouth {
    /// Whether the channel it closes lies before it along the line (else after it).
    approach_before: bool,
    /// The cross-section it stands at.
    frame: Frame,
    /// Half the water's width and half the channel's, in metres.
    half: f64,
    reach: f64,
    /// The road's surface at the mouth.
    top: f64,
    /// The points of the water's edge at the mouth, left then right (the line's left is across
    /// negative), and its level.
    water: [u32; 2],
    level: f64,
    /// The points where the ground lies at the channel's outer edge, left then right.
    edges: [u32; 2],
    /// The light of the walls.
    light: u8,
}

/// The wall of a bridge's mouth, seen from the channel that leads to it: the arch over the water, a
/// stone wing each side up to the ground's edge, all as high as the road's surface. Nothing in it is
/// driven on.
fn lay_mouth(made: &mut Made, book: &mut Book<'_>, like: &FaceBytes, bridge: &Bridge, m: Mouth) {
    let unit = f64::from(UNIT);
    let first = book.first;
    let height_of = |made: &Made, id: u32| -> f64 {
        made.points
            .get((id - first) as usize)
            .map_or(m.top, |p| f64::from(p[1]) / unit)
    };
    let mut at = |made: &mut Made, o: f64, y: f64| book.add(made, m.frame.place(o), y);
    let top = m.top;
    let arch_top = [at(made, -m.half, top), at(made, m.half, top)];
    // A wing's upper outer corner is the ground's own where it is as high as the road, else above it.
    let mut wing_top = m.edges;
    for (k, sign) in [(0usize, -1.0), (1, 1.0)] {
        let ground = height_of(made, m.edges[k]);
        if ground < top - FLUSH {
            wing_top[k] = at(made, sign * m.reach, top);
        }
    }
    let _ = m.level;
    // Corners from the left to the right across the channel: top left, bottom left, top right,
    // bottom right (a wall seen from the channel before it); after it the other way round.
    let (kind_order, flip) = if m.approach_before {
        (6, false)
    } else {
        (7, true)
    };
    // `mirrored` lays the picture the other way round: the right wing's picture is the left wing's
    // mirror image, so that the two sides of the mouth read alike about the arch.
    let wall = |made: &mut Made, look: Look, tl: u32, bl: u32, tr: u32, br: u32, mirrored: bool| {
        let corners = if flip {
            [tr, br, tl, bl]
        } else {
            [tl, bl, tr, br]
        };
        let order = if mirrored { kind_order ^ 1 } else { kind_order };
        let look = Look {
            kind: (look.kind & !7) | order,
            ..look.with_switches(switch::NO_DRIVE | switch::SOLID_WALL, 0)
        };
        push_face(made, look, like, corners, [m.light; 4], false);
    };
    let [water_left, water_right] = m.water;
    wall(
        made,
        bridge.stone,
        wing_top[0],
        m.edges[0],
        arch_top[0],
        water_left,
        false,
    );
    wall(
        made,
        bridge.arch,
        arch_top[0],
        water_left,
        arch_top[1],
        water_right,
        false,
    );
    wall(
        made,
        bridge.stone,
        arch_top[1],
        water_right,
        wing_top[1],
        m.edges[1],
        true,
    );
}

/// How far, in metres, what is laid under or against a deck lies below its surface, so that no face
/// of the bridge shares the road's surface.
const UNDER_DECK: f64 = 0.05;

/// How far, in metres, the ground may lie below the road's surface at a wall's outer corner before the
/// wall has a corner of its own there.
const FLUSH: f64 = 0.02;

/// Whether the course's face `face` lies within one of the roads' built width: a deck, which no
/// channel is cut into.
fn on_deck(image: &CourseImage, face: u32, roads: &[&TieRoad]) -> bool {
    let Some(bytes) = image.faces.get(face as usize) else {
        return false;
    };
    let unit = f64::from(UNIT);
    let corners: Vec<V2> = image
        .corners(bytes)
        .iter()
        .map(|p| [f64::from(p[0]) / unit, f64::from(p[2]) / unit])
        .collect();
    stream_bridge::on_deck(&corners, roads)
}

/// What laying one stretch gives the caller: the cells whose ground is taken away and the ground
/// faces near enough to be cut.
struct Laid {
    cells: Vec<Cell>,
    candidates: Vec<u32>,
}

/// One face of the channel with the light of its four corners, `water` for the water's own (a quad,
/// or the triangles of it that are not flat on a line, when two of its corners are one point).
fn push_face(
    made: &mut Made,
    look: Look,
    like: &FaceBytes,
    corners: [u32; 4],
    lights: [u8; 4],
    water: bool,
) {
    let make = |points: [u32; 4], lights: [u8; 4]| {
        let mut face = AddedFace::new(look, points, Some(like));
        face.lights = lights;
        // The water's picture shows whole over the face; there is no picture over the rest.
        face.fog = [if water { OPAQUE } else { 0 }; 4];
        face
    };
    let [a, b, c, d] = corners;
    let distinct = |p: &[u32]| (0..p.len()).all(|i| (0..i).all(|j| p[i] != p[j]));
    if distinct(&corners) {
        made.faces.push(make(corners, lights));
        return;
    }
    for (t, l) in [([a, b, c], [0, 1, 2]), ([d, c, b], [3, 2, 1])] {
        if distinct(&t) {
            let lit = l.map(|k| lights[k]);
            made.faces.push(make(
                [t[0], t[1], t[2], t[2]],
                [lit[0], lit[1], lit[2], lit[2]],
            ));
        }
    }
}

/// `look` with the order that lays its picture with its right along `forward` and its down along
/// `down` (on the ground, as nearly as the eight orders allow) on the face with `corners` (points
/// the stretch has made). A face with no length or width keeps its look.
fn laid_along(
    made: &Made,
    first: u32,
    look: Look,
    corners: [u32; 4],
    forward: V2,
    down: V2,
) -> Look {
    let point = |id: u32| made.points.get((id - first) as usize).copied();
    let [Some(a), Some(b), Some(c), Some(d)] = corners.map(point) else {
        return look;
    };
    match placement::order_for_directions([a, b, c, d], forward, down) {
        Some(order) => Look {
            kind: placement::kind_with_order(look.kind, order),
            ..look
        },
        None => look,
    }
}

/// The stretch `run` of the line laid: the cross-sections' points, the faces between them (banks,
/// sides, bed and water) and the cells the ground is taken from.
#[allow(clippy::too_many_arguments)] // one stretch's inputs; a record of them would only be passed on
fn lay_run(
    run: &[Frame],
    total: f64,
    capped: [bool; 2],
    stream: &Stream,
    ground: &Ground,
    image: &CourseImage,
    label: &str,
    cuttable: &dyn Fn(u32) -> bool,
    bridged: Option<(&[Span], &Bridge)>,
    book: &mut Book<'_>,
    made: &mut Made,
) -> Result<Laid, EditError> {
    let n = run.len();
    let reach = stream.half_extent();
    let (half, depth, sink) = (
        f64::from(stream.width) / MM / 2.0,
        f64::from(stream.depth) / MM,
        f64::from(stream.sink) / MM,
    );
    // Along the stretch: the way, how far the channel is open, the ground at the line.
    let mut ways = vec![0.0];
    for w in run.windows(2) {
        ways.push(ways[ways.len() - 1] + length(sub(w[1].at, w[0].at)));
    }
    let open: Vec<f64> = ways.iter().map(|&s| opened(s, total, capped)).collect();
    let centre: Vec<f64> = run
        .iter()
        .map(|f| height_at(ground, f.at, label, "the stream"))
        .collect::<Result<_, _>>()?;
    // The outer edge of each cell, each side: the ground's heights along it.
    let chains: Vec<[Vec<(V2, f64)>; 2]> = run
        .windows(2)
        .map(|w| {
            Ok([
                edge_chain(ground, w[0].place(reach), w[1].place(reach), label)?,
                edge_chain(ground, w[0].place(-reach), w[1].place(-reach), label)?,
            ])
        })
        .collect::<Result<_, EditError>>()?;
    // A bridge: the road's height over each cross-section and how far the water dips toward it.
    let deck = Deck::new(bridged.map_or(&[][..], |(spans, _)| spans), &ways, &centre);
    let headroom = bridged.map_or(0.0, |(_, b)| f64::from(b.headroom) / MM);
    let lowest: Vec<f64> = (0..n)
        .map(|i| {
            let around = (i.saturating_sub(1)..i.min(n - 2) + 1).flat_map(|c| {
                chains[c]
                    .iter()
                    .flat_map(|side| side.iter().map(|p| p.1))
                    .collect::<Vec<f64>>()
            });
            let ground_level = around.fold(centre[i], f64::min) - sink;
            if deck.dip[i] > 0.0 {
                ground_level.min(deck.top[i] - headroom * deck.dip[i])
            } else {
                ground_level
            }
        })
        .collect();
    let target = water_levels(&lowest);
    let level: Vec<f64> = (0..n)
        .map(|i| {
            let level = centre[i] + open[i] * (target[i] - centre[i]);
            // Under the road the headroom is kept whatever the smoothing did.
            if deck.under[i] {
                level.min(deck.top[i] - headroom)
            } else {
                level
            }
        })
        .collect();
    // The ground under the line sets the pictures and the shade of what is laid.
    let (_, under) = ground
        .at(run[n / 2].at[0], run[n / 2].at[1])
        .ok_or_else(|| EditError::new(format!("{label}: no ground under the stream")))?;
    let like: FaceBytes = *image
        .faces
        .get(under as usize)
        .ok_or_else(|| EditError::new(format!("{label}: the ground face {under} is not there")))?;
    let ground_look = Look::of(&like).with_switches(0, super::look::WALL_A | super::look::WALL_B);
    // The picture of a cell of the stretch: the ground's own when the look has none, else the
    // look's, the run's picture for the cell in turn (the first for the first cell, round again).
    let picture = |look: Look, run: RoadRun, c: usize| -> Look {
        if look.texture == 0 {
            ground_look
        } else {
            Look {
                texture: run.texture_at(look.texture, c),
                ..look
            }
        }
    };
    let (banks_own, banks_run) = (stream.banks_look(), stream.banks_run());
    let bed_run = stream.bed_run;
    // A picture the player chose lies along the stream (`laid_along`); the ground's own is world
    // mapped and has no turn.
    let chosen = [stream.bed.texture != 0, banks_own.texture != 0];
    // The cross-sections' points: the water's edge and the bed's corner each side (right first).
    let mut rows: Vec<[u32; 4]> = Vec::with_capacity(n);
    for i in 0..n {
        let (hw, d) = (half * open[i], depth * open[i]);
        let run_across = d * BED_SLOPE;
        let at = |o: f64, y: f64| (run[i].place(o), y);
        let spots = [
            at(hw, level[i]),
            at(hw - run_across, level[i] - d),
            at(-(hw - run_across), level[i] - d),
            at(-hw, level[i]),
        ];
        rows.push(spots.map(|(p, y)| book.add(made, p, y)));
    }
    // The outer edges' points, with those where the ground bends between.
    // Under the deck the outer edge lies a little below the road, so that no face of the channel
    // lies in the road's surface.
    let outer: Vec<[Vec<u32>; 2]> = chains
        .iter()
        .enumerate()
        .map(|(c, sides)| {
            let ceiling = if deck.cell_under(c) {
                deck.top[c].min(deck.top[c + 1]) - UNDER_DECK
            } else {
                f64::INFINITY
            };
            [0, 1].map(|s| {
                sides[s]
                    .iter()
                    .map(|&(p, y)| book.add(made, p, y.min(ceiling)))
                    .collect()
            })
        })
        .collect();
    let own_light = super::look::lights_of(&like)[0];
    let shaded: Vec<u8> = open
        .iter()
        .map(|&o| {
            (f64::from(own_light) + (f64::from(BED_LIGHT) - f64::from(own_light)) * o)
                .round()
                .clamp(0.0, 255.0) as u8
        })
        .collect();
    for c in 0..n - 1 {
        let (a, b) = (rows[c], rows[c + 1]);
        let [right, left] = &outer[c];
        // The light of what lies under the water: dim, as the game's beds are, from where the channel
        // is open, and the ground's own where it has closed.
        let (here, next) = (shaded[c], shaded[c + 1]);
        // What lies under a road is not driven on.
        let covered = deck.cell_under(c);
        let bed_here = picture(stream.bed, bed_run, c);
        let water_here = water_look(Look {
            texture: stream.water_run.texture_at(stream.water.texture, c),
            ..stream.water
        });
        let banks_here = picture(banks_own, banks_run, c);
        let (wet_look, water, bank_look, bank_chosen) = {
            let wet = bed_here.with_switches(switch::WET, 0);
            if covered {
                let shut = |look: Look| look.with_switches(switch::NO_DRIVE, 0);
                // The channel's sides under the road are the bridge's stone.
                let sides = bridged.map_or(banks_here, |(_, b)| b.stone);
                (shut(wet), shut(water_here), shut(sides), true)
            } else if deck.cell_blocked(c) {
                // Short of a mouth the channel is a wall: the car stops in it before the arch.
                let wall = |look: Look| look.with_switches(switch::SOLID_WALL, 0);
                (wall(wet), wall(water_here), wall(banks_here), chosen[1])
            } else {
                (wet, water_here, banks_here, chosen[1])
            }
        };
        // The picture lies along the stream, its right the way the line goes and its down toward the
        // channel's middle (across the bed from the right), whichever way the corners are listed.
        let forward = unit(sub(run[c + 1].at, run[c].at));
        let across = run[c].across;
        let inward = [[-across[0], -across[1]], across];
        let lay = |made: &Made, look: Look, picked: bool, corners: [u32; 4], v: V2| {
            if picked {
                laid_along(made, book.first, look, corners, forward, v)
            } else {
                look
            }
        };
        // Across the channel from the right: bank, side, bed, side, bank; the water over them.
        // Each strip is a quad of two cuts across the channel, laid in the order the game's faces run (the road builder's).
        let strip = |made: &mut Made, look: Look, lo: [u32; 2], hi: [u32; 2], v: Option<V2>| {
            let corners = [hi[0], hi[1], lo[0], lo[1]];
            let look = match v {
                Some(v) => lay(made, look, chosen[0], corners, v),
                None => look,
            };
            let lights = if v.is_none() {
                [WATER_LIGHT; 4]
            } else {
                [here, next, here, next]
            };
            push_face(made, look, &like, corners, lights, v.is_none());
        };
        strip(made, wet_look, [a[1], b[1]], [a[0], b[0]], Some(inward[0]));
        strip(made, wet_look, [a[2], b[2]], [a[1], b[1]], Some(across));
        strip(made, wet_look, [a[3], b[3]], [a[2], b[2]], Some(inward[1]));
        // Where the bed has come up to the water (the channel's tapering ends) there is no water to lay:
        // it would lie on the bed.
        if depth * open[c].max(open[c + 1]) >= LEAST_WATER {
            strip(made, water, [a[3], b[3]], [a[0], b[0]], None);
        }
        // The banks, each a quad over the outer edge from the water's edge when the ground does not
        // bend between the cross-sections, else a fan of triangles over the outer edge's points from
        // the water's edge (lit as the bed at the water's edge and as the ground at the outer edge).
        let bank = |made: &mut Made, chain: &[u32], edge: [u32; 2], right_side: bool| {
            let last = chain.len() - 1;
            // The picture's down is toward the water.
            let v = if right_side { inward[0] } else { inward[1] };
            if last == 1 {
                // Listed round the quad as the fan's triangles run (facing up the channel's slope).
                let (corners, lights) = if right_side {
                    (
                        [edge[1], edge[0], chain[1], chain[0]],
                        [next, here, own_light, own_light],
                    )
                } else {
                    (
                        [chain[1], chain[0], edge[1], edge[0]],
                        [own_light, own_light, next, here],
                    )
                };
                let look = lay(made, bank_look, bank_chosen, corners, v);
                push_face(made, look, &like, corners, lights, false);
                return;
            }
            let put = |made: &mut Made, corners: [u32; 3], lights: [u8; 3]| {
                let quad = [corners[0], corners[1], corners[2], corners[2]];
                let look = lay(made, bank_look, bank_chosen, quad, v);
                push_face(
                    made,
                    look,
                    &like,
                    quad,
                    [lights[0], lights[1], lights[2], lights[2]],
                    false,
                );
            };
            if right_side {
                put(made, [edge[1], edge[0], chain[0]], [next, here, own_light]);
                for k in 0..last {
                    put(
                        made,
                        [chain[k], chain[k + 1], edge[1]],
                        [own_light, own_light, next],
                    );
                }
            } else {
                for k in 0..last {
                    put(
                        made,
                        [chain[k + 1], chain[k], edge[0]],
                        [own_light, own_light, here],
                    );
                }
                put(
                    made,
                    [edge[0], edge[1], chain[last]],
                    [here, next, own_light],
                );
            }
        };
        bank(made, right, [a[0], b[0]], true);
        bank(made, left, [a[3], b[3]], false);
    }
    // An end at a ford is closed by a wall: a fan from the ground's height at the line over the
    // cross-section's points, seen from inside the channel.
    for (end, station) in [(0usize, 0usize), (1, n - 1)] {
        if !capped[end] {
            continue;
        }
        let row = rows[station];
        let cell = if end == 0 { 0 } else { n - 2 };
        let (right, left) = (&outer[cell][0], &outer[cell][1]);
        let (right, left) = if end == 0 {
            (right[0], left[0])
        } else {
            (right[right.len() - 1], left[left.len() - 1])
        };
        let top = book.add(made, run[station].at, centre[station]);
        // From the left outer edge to the right: the outer edge, the water's edge, the bed's corners.
        let profile = [left, row[3], row[2], row[1], row[0], right];
        let light = shaded[station];
        for pair in profile.windows(2) {
            // Seen from the side the channel lies on: the start's wall faces along the line, the
            // end's against it.
            let corners = if end == 0 {
                [top, pair[1], pair[0]]
            } else {
                [top, pair[0], pair[1]]
            };
            push_face(
                made,
                picture(stream.bed, bed_run, cell),
                &like,
                [corners[0], corners[1], corners[2], corners[2]],
                [light; 4],
                false,
            );
        }
    }
    // The mouths of a bridge: stone walls closing the earth beside the opening, the arch over it.
    if let Some((spans, bridge)) = bridged {
        // The bridge's underside: stone across the channel under the deck, facing down, so that
        // from the stream the road above is a ceiling and not the sky.
        for (c, [right, left]) in outer.iter().enumerate() {
            if !deck.cell_under(c) {
                continue;
            }
            let (Some(&r0), Some(&r1), Some(&l0), Some(&l1)) =
                (right.first(), right.last(), left.first(), left.last())
            else {
                continue;
            };
            let roof = bridge.stone.with_switches(switch::NO_DRIVE, 0);
            push_face(made, roof, &like, [r0, l0, r1, l1], [own_light; 4], false);
        }
        for span in spans {
            for (mouth, station) in [(0usize, span.from), (1, span.to)] {
                let cell = if mouth == 0 { station - 1 } else { station };
                let edge = |side: usize| {
                    let chain = &outer[cell][side];
                    if mouth == 0 {
                        chain[chain.len() - 1]
                    } else {
                        chain[0]
                    }
                };
                lay_mouth(
                    made,
                    book,
                    &like,
                    bridge,
                    Mouth {
                        approach_before: mouth == 0,
                        frame: run[station],
                        half,
                        reach,
                        top: deck.top[station],
                        water: [rows[station][3], rows[station][0]],
                        level: level[station],
                        edges: [edge(1), edge(0)],
                        light: own_light,
                    },
                );
            }
        }
    }
    let cells: Vec<Cell> = run
        .windows(2)
        .enumerate()
        .filter(|(c, _)| !deck.cell_under(*c))
        .map(|(_, w)| {
            [
                w[0].place(reach),
                w[1].place(reach),
                w[1].place(-reach),
                w[0].place(-reach),
            ]
        })
        .collect();
    let mut candidates: Vec<u32> = Vec::new();
    for (i, f) in run.iter().enumerate() {
        if deck.under[i] {
            continue;
        }
        for o in [-reach, 0.0, reach] {
            let p = f.place(o);
            candidates.extend(ground.near(p[0], p[1]));
        }
    }
    // Neighbouring places name the same faces many times over: each is asked about once (the
    // question walks a road's whole centre line for a face by a bridge's deck).
    candidates.sort_unstable();
    candidates.dedup();
    candidates.retain(|&g| cuttable(g));
    Ok(Laid { cells, candidates })
}

#[cfg(test)]
mod tests {
    use super::super::image::{FACE, HEADER, set_dword};
    use super::super::lines::{LinePoint, Spec};
    use super::super::road_ford::Ford;
    use super::super::road_line::{Road, tie_roads};
    use super::*;
    use crate::stage_edit::road_sections::RoadSection;

    const GROUND: f64 = 50.0;

    /// A flat course of `n` by `n` quads of 10 metres from the origin, with the corners shared.
    fn grid(n: u32) -> CourseImage {
        let mut image = CourseImage {
            pictures: Default::default(),
            header: [0; HEADER],
            points: Vec::new(),
            faces: Vec::new(),
        };
        for j in 0..=n {
            for i in 0..=n {
                image.points.push([
                    i as i32 * 10 * UNIT,
                    (GROUND * f64::from(UNIT)) as i32,
                    j as i32 * 10 * UNIT,
                ]);
            }
        }
        let at = |i: u32, j: u32| j * (n + 1) + i;
        for j in 0..n {
            for i in 0..n {
                let mut quad = [0u8; FACE];
                quad[1] = 3;
                quad[0] = 4;
                for (k, p) in [at(i, j), at(i, j + 1), at(i + 1, j), at(i + 1, j + 1)]
                    .into_iter()
                    .enumerate()
                {
                    set_dword(&mut quad, 4 + 4 * k, p);
                }
                // The ground's own picture and shade.
                Look {
                    kind: 4,
                    texture: 7,
                    ..Look::default()
                }
                .put(&mut quad);
                quad[0x14..0x18].copy_from_slice(&[0x90; 4]);
                image.faces.push(quad);
            }
        }
        image
    }

    fn water() -> Look {
        Look {
            kind: 4,
            texture: 9,
            ..Look::default()
        }
    }

    fn stream_line(points: &[(f64, f64)]) -> Line {
        let stream = Stream {
            water: water(),
            ..Stream::default()
        };
        let mut line = Line::new(1, Spec::Stream(stream));
        line.points = points
            .iter()
            .map(|p| LinePoint::new((p.0 * MM) as i32, (p.1 * MM) as i32))
            .collect();
        line
    }

    fn settings(line: &Line) -> Stream {
        match line.spec {
            Spec::Stream(s) => s,
            _ => unreachable!(),
        }
    }

    fn lay(image: &CourseImage, line: &Line, roads: &[RoadRef<'_>]) -> Result<Made, EditError> {
        let ground = Ground::new(image, |_| true);
        build_stream(
            line,
            &settings(line),
            &ground,
            image,
            &|_| true,
            &HashSet::new(),
            roads,
        )
    }

    /// The image with `made` applied: the faces cut taken away, the new points and faces added.
    fn applied(image: &CourseImage, made: &Made) -> CourseImage {
        let mut out = image.clone();
        out.points.extend(made.points.iter().copied());
        let gone: HashSet<u32> = made.replaces.iter().copied().collect();
        out.faces = out
            .faces
            .iter()
            .enumerate()
            .filter(|(n, _)| !gone.contains(&(*n as u32)))
            .map(|(_, f)| *f)
            .collect();
        for face in &made.faces {
            out.faces.push(face.to_bytes());
        }
        out
    }

    fn triangles(image: &CourseImage, face: &FaceBytes) -> Vec<[[f64; 3]; 3]> {
        let c: Vec<[f64; 3]> = image
            .corners(face)
            .into_iter()
            .map(|p| p.map(|v| f64::from(v) / f64::from(UNIT)))
            .collect();
        let mut t = vec![[c[0], c[1], c[2]]];
        if c.len() == 4 {
            t.push([c[3], c[2], c[1]]);
        }
        t
    }

    fn plan_area(t: &[[f64; 3]; 3]) -> f64 {
        ((t[1][0] - t[0][0]) * (t[2][2] - t[0][2]) - (t[2][0] - t[0][0]) * (t[1][2] - t[0][2]))
            .abs()
            / 2.0
    }

    /// The plan's turn of a triangle's corners (negative for the way the game's ground faces run).
    fn turn(t: &[[f64; 3]; 3]) -> f64 {
        (t[1][0] - t[0][0]) * (t[2][2] - t[0][2]) - (t[2][0] - t[0][0]) * (t[1][2] - t[0][2])
    }

    fn is_water(face: &FaceBytes) -> bool {
        let look = Look::of(face);
        look.texture == 0 && look.second_texture == 9
    }

    /// The test ground's faces run the way a new stage's ground does (the order of a face's corners
    /// is the side it is drawn from: a face laid the other way round is not seen from above).
    #[test]
    fn the_test_ground_runs_the_way_a_new_stage_s_ground_does() {
        use super::super::new_stage::{self, FlatSpec};
        let look = |texture| Look {
            kind: 4,
            texture,
            ..Look::default()
        };
        let flat = new_stage::flat(FlatSpec {
            road: look(0x44),
            ground: look(0x57),
            span: 40,
        })
        .unwrap();
        let t = triangles(&flat, &flat.faces[0])[0];
        assert!(turn(&t) < 0.0, "{t:?}");
        let image = grid(2);
        assert!(turn(&triangles(&image, &image.faces[0])[0]) < 0.0);
    }

    /// `image` in a session with `lines` (numbered from 1) applied one by one.
    fn applied_in_session(
        image: &CourseImage,
        lines: Vec<Line>,
    ) -> (CourseImage, super::super::session::Session) {
        use super::super::edits::{Base, EditList};
        let mut image = image.clone();
        let mut session = super::super::session::Session::new(EditList::new(3), Base::of(&image));
        let lines: Vec<Line> = lines
            .into_iter()
            .zip(1..)
            .map(|(line, id)| Line { id, ..line })
            .collect();
        let count = lines.len() as u32;
        session.set_lines(&mut image, lines).unwrap();
        for id in 1..=count {
            let line = session.line(id).unwrap().clone();
            let made = lay(&image, &line, &[]).unwrap();
            assert!(!made.replaces.is_empty());
            session
                .apply_line(&mut image, id, &made, &Default::default())
                .unwrap();
        }
        (image, session)
    }

    fn nothing_taken_away(image: &CourseImage, session: &super::super::session::Session) {
        assert!((0..image.faces.len() as u32).all(|f| !session.is_removed(f)));
    }

    #[test]
    fn taking_streams_away_gives_the_ground_back() {
        let original = grid(12);
        let lines = vec![
            stream_line(&[(5.0, 60.0), (115.0, 60.0)]),
            stream_line(&[(5.0, 100.0), (115.0, 100.0)]),
        ];
        for order in [[1, 2], [2, 1]] {
            let (mut image, mut session) = applied_in_session(&original, lines.clone());
            for id in order {
                session.remove_line(&mut image, id).unwrap();
            }
            nothing_taken_away(&image, &session);
            assert_eq!(image.faces, original.faces);
        }
    }

    #[test]
    fn joining_two_streams_gives_their_ground_back_until_the_joined_one_is_applied() {
        let original = grid(12);
        let lines = vec![
            stream_line(&[(5.0, 60.0), (60.0, 60.0)]),
            stream_line(&[(60.0, 60.0), (115.0, 60.0)]),
        ];
        let (mut image, mut session) = applied_in_session(&original, lines);
        let joined = super::super::line_join::joined(session.lines(), 1, 2, None).unwrap();
        session.join_lines(&mut image, 1, 2, joined.line).unwrap();
        nothing_taken_away(&image, &session);
        assert_eq!(image.faces, original.faces);
        // The joined line is applied on whole ground.
        let line = session.line(1).unwrap().clone();
        let made = lay(&image, &line, &[]).unwrap();
        session
            .apply_line(&mut image, 1, &made, &Default::default())
            .unwrap();
    }

    #[test]
    fn a_stream_across_a_field_takes_the_ground_it_covers_and_lays_its_own() {
        let image = grid(12);
        let line = stream_line(&[(5.0, 60.0), (115.0, 60.0)]);
        let made = lay(&image, &line, &[]).unwrap();
        assert!(!made.faces.is_empty() && !made.replaces.is_empty());
        let after = applied(&image, &made);
        // Nothing is open and nothing lies twice: the ground is whole in the plan, bank to bank,
        // once (the water over the bed does not count).
        let total: f64 = after
            .faces
            .iter()
            .filter(|f| !is_water(f))
            .flat_map(|f| triangles(&after, f))
            .map(|t| plan_area(&t))
            .sum();
        assert!((total - 120.0 * 120.0).abs() < 1.0e-3, "{total}");
        // The faces face up the way the ground's do.
        for face in &made.faces {
            let bytes = face.to_bytes();
            for t in triangles(&after, &bytes) {
                if plan_area(&t) > 1.0e-6 {
                    assert!(turn(&t) < 0.0, "a face faces down: {t:?}");
                }
            }
        }
    }

    #[test]
    fn the_water_lies_below_the_ground_and_the_bed_below_the_water() {
        let image = grid(12);
        let line = stream_line(&[(5.0, 60.0), (115.0, 60.0)]);
        let stream = settings(&line);
        let made = lay(&image, &line, &[]).unwrap();
        let after = applied(&image, &made);
        let middle = |f: &FaceBytes| {
            let t = triangles(&after, f);
            t.iter()
                .flatten()
                .all(|p| (p[0] - 60.0).abs() < 2.01 && (p[2] - 60.0).abs() < 2.1)
        };
        let waters: Vec<&FaceBytes> = after
            .faces
            .iter()
            .filter(|f| is_water(f) && middle(f))
            .collect();
        assert!(!waters.is_empty());
        for f in &waters {
            for p in triangles(&after, f).iter().flatten() {
                let drop = GROUND - p[1];
                assert!(
                    (drop - f64::from(stream.sink) / MM).abs() < 0.05,
                    "the water is {drop} m under the ground"
                );
            }
        }
        // A wet face under it lies the depth lower at the bed.
        let bed = after
            .faces
            .iter()
            .filter(|f| {
                let l = Look::of(f);
                l.switches & switch::WET != 0 && middle(f)
            })
            .flat_map(|f| triangles(&after, f))
            .flatten()
            .map(|p| p[1])
            .fold(f64::MAX, f64::min);
        let want = GROUND - f64::from(stream.sink + stream.depth) / MM;
        assert!((bed - want).abs() < 0.05, "{bed} against {want}");
        // The water is shaded as the game's is and the bed under it dimly lit, where the ground beside
        // is lit in full (the water's picture washes a bright bed out to white).
        assert!(
            waters
                .iter()
                .all(|f| super::super::look::lights_of(f) == [WATER_LIGHT; 4])
        );
        for f in after
            .faces
            .iter()
            .filter(|f| Look::of(f).switches & switch::WET != 0 && middle(f))
        {
            assert_eq!(super::super::look::lights_of(f), [BED_LIGHT; 4]);
        }
        // The water does not drive and the wheels take the wet bed.
        assert!(
            waters
                .iter()
                .all(|f| Look::of(f).switches & switch::NO_DRIVE != 0)
        );
        assert!(
            waters
                .iter()
                .all(|f| Look::of(f).switches & switch::WET == 0)
        );
    }

    #[test]
    fn the_channel_closes_at_both_ends_to_the_ground() {
        let image = grid(12);
        let line = stream_line(&[(20.0, 60.0), (100.0, 60.0)]);
        let made = lay(&image, &line, &[]).unwrap();
        let after = applied(&image, &made);
        // Every new face's corners at the very ends are at the ground's height.
        for face in &made.faces {
            for t in triangles(&after, &face.to_bytes()) {
                for p in t {
                    if (p[0] - 20.0).abs() < 0.01 || (p[0] - 100.0).abs() < 0.01 {
                        assert!((p[1] - GROUND).abs() < 0.01, "{p:?}");
                    }
                }
            }
        }
        // And the water is wholly between the ends.
        for f in after.faces.iter().filter(|f| is_water(f)) {
            for p in triangles(&after, f).iter().flatten() {
                assert!(p[0] >= 20.0 - 1.0e-6 && p[0] <= 100.0 + 1.0e-6);
            }
        }
    }

    #[test]
    fn a_bend_the_channel_cannot_follow_is_refused_with_its_place() {
        let image = grid(12);
        // A hairpin: the banks would fold over each other.
        let mut line = stream_line(&[(10.0, 40.0), (60.0, 40.0), (60.0, 46.0), (10.0, 46.0)]);
        for p in &mut line.points {
            p.smooth = false;
        }
        let why = lay(&image, &line, &[]).unwrap_err().0;
        assert!(why.contains("bends too"), "{why}");
        assert!(why.contains("58.0, 40.0"), "{why}");
    }

    #[test]
    fn a_stream_with_no_picture_or_a_bed_too_deep_for_its_width_is_refused() {
        let image = grid(12);
        let mut line = stream_line(&[(5.0, 60.0), (115.0, 60.0)]);
        let mut stream = settings(&line);
        stream.depth = 2500;
        stream.width = 3000;
        line.spec = Spec::Stream(stream);
        assert!(lay(&image, &line, &[]).unwrap_err().0.contains("slope"));
        stream.width = 8000;
        stream.water = Look::default();
        line.spec = Spec::Stream(stream);
        assert!(
            lay(&image, &line, &[])
                .unwrap_err()
                .0
                .contains("water's picture")
        );
    }

    #[test]
    fn a_line_off_the_ground_is_refused_naming_the_place() {
        let image = grid(4);
        let line = stream_line(&[(5.0, 20.0), (80.0, 20.0)]);
        let why = lay(&image, &line, &[]).unwrap_err().0;
        assert!(why.contains("no ground"), "{why}");
    }

    #[test]
    fn a_stream_is_built_the_same_twice_and_its_file_text_reads_back() {
        let image = grid(12);
        let line = stream_line(&[(5.0, 60.0), (60.0, 50.0), (115.0, 62.0)]);
        let a = lay(&image, &line, &[]).unwrap();
        let b = lay(&image, &line, &[]).unwrap();
        assert_eq!(a, b);
        let text = toml::to_string(&super::super::lines::LineText::of(&line)).unwrap();
        assert!(text.contains("kind = \"stream\""), "{text}");
        let again: super::super::lines::LineText = toml::from_str(&text).unwrap();
        assert_eq!(again.into_line(0..0).unwrap().spec, line.spec);
    }

    fn north_road(ford: bool) -> (Line, Road) {
        let road = Road {
            first: RoadSection {
                road: Look {
                    kind: 4,
                    texture: 1,
                    ..Look::default()
                },
                verge: Look {
                    kind: 4,
                    texture: 2,
                    ..Look::default()
                },
                ..RoadSection::default()
            },
            ground: Look {
                kind: 4,
                texture: 3,
                ..Look::default()
            },
            main: true,
            ..Road::default()
        };
        let mut line = Line::new(2, Spec::Road(road));
        line.points = vec![
            LinePoint::new(60_000, 0),
            LinePoint::new(60_000, 60_000),
            LinePoint::new(60_000, 120_000),
        ];
        if ford {
            line.points[1].ford = Some(Ford {
                water: water(),
                ..Ford::default()
            });
        }
        (line, road)
    }

    #[test]
    fn a_stream_meets_a_road_only_at_its_ford_and_stops_short_of_the_ford_s_bank() {
        let image = grid(12);
        let line = stream_line(&[(5.0, 60.0), (115.0, 60.0)]);
        // No ford: the stretch near the road is left out, and told with the road and the place.
        let (road_line, road) = north_road(false);
        let worked = tie_roads(&[(&road_line, road)], &[]).unwrap();
        let refs = [RoadRef {
            label: "Road line 2".to_owned(),
            road: &worked[0],
        }];
        let made = lay(&image, &line, &refs).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(made.warnings.len(), 1, "{:?}", made.warnings);
        let why = &made.warnings[0].message;
        assert!(
            why.contains("Road line 2") && why.contains("no ford") && why.contains("left out"),
            "{why}"
        );
        assert!(
            (30_000..=90_000).contains(&made.warnings[0].place.at[0])
                && (50_000..=70_000).contains(&made.warnings[0].place.at[1]),
            "{:?}",
            made.warnings[0].place
        );
        // A ford at the crossing: the stream is laid in two stretches that stay off the road.
        let (road_line, road) = north_road(true);
        let worked = tie_roads(&[(&road_line, road)], &[]).unwrap();
        let edge = worked[0].built_edge(super::super::road_line::RoadSide::Right, 60.0);
        let refs = [RoadRef {
            label: "Road line 2".to_owned(),
            road: &worked[0],
        }];
        let made = lay(&image, &line, &refs).unwrap();
        let after = applied(&image, &made);
        let near = after
            .faces
            .iter()
            .filter(|f| is_water(f))
            .flat_map(|f| triangles(&after, f))
            .flatten()
            .any(|p| (p[0] - 60.0).abs() < edge + 3.0);
        assert!(!near, "the water reaches the ford's road");
        let beyond = |side: f64| {
            after
                .faces
                .iter()
                .filter(|f| is_water(f))
                .flat_map(|f| triangles(&after, f))
                .flatten()
                .any(|p| (p[0] - 60.0) * side > 1.0)
        };
        assert!(beyond(1.0) && beyond(-1.0), "both stretches are laid");
        // The stretches end at the ford at full width (they are walled up, not closed), the walls
        // facing into the channel.
        let wide = |side: f64| {
            after
                .faces
                .iter()
                .filter(|f| is_water(f))
                .flat_map(|f| triangles(&after, f))
                .flatten()
                .filter(|p| (p[0] - 60.0) * side > 0.0)
                .map(|p| (p[0] - 60.0).abs())
                .fold(f64::MAX, f64::min)
        };
        let (left_end, right_end) = (wide(-1.0), wide(1.0));
        for (side, at) in [(-1.0, left_end), (1.0, right_end)] {
            let zs: Vec<f64> = after
                .faces
                .iter()
                .filter(|f| is_water(f))
                .flat_map(|f| triangles(&after, f))
                .flatten()
                .filter(|p| (p[0] - 60.0) * side > 0.0 && ((p[0] - 60.0).abs() - at).abs() < 0.01)
                .map(|p| p[2])
                .collect();
            let across = zs.iter().copied().fold(f64::MIN, f64::max)
                - zs.iter().copied().fold(f64::MAX, f64::min);
            assert!((across - 4.0).abs() < 0.05, "the end is {across} m wide");
        }
        let mut walls = 0;
        for face in &made.faces {
            for t in triangles(&after, &face.to_bytes()) {
                if t.iter().any(|p| (p[0] - t[0][0]).abs() > 1.0e-4) {
                    continue;
                }
                // A face standing across the line: its normal points into the channel, away from the
                // ford (which lies at x 60).
                let u: [f64; 3] = std::array::from_fn(|k| t[1][k] - t[0][k]);
                let w: [f64; 3] = std::array::from_fn(|k| t[2][k] - t[0][k]);
                let normal_x = u[1] * w[2] - u[2] * w[1];
                if normal_x.abs() < 1.0e-9 {
                    continue;
                }
                walls += 1;
                let side = if t[0][0] < 60.0 { -1.0 } else { 1.0 };
                assert!(normal_x * side > 0.0, "a wall at {} faces away", t[0][0]);
            }
        }
        assert!(walls >= 8, "{walls} wall faces");
    }

    fn bridged_line(points: &[(f64, f64)]) -> Line {
        let mut line = stream_line(points);
        let Spec::Stream(mut stream) = line.spec else {
            unreachable!()
        };
        stream.bridge = Some(Bridge {
            arch: Look {
                kind: 4,
                texture: 11,
                ..Look::default()
            },
            stone: Look {
                kind: 4,
                texture: 12,
                ..Look::default()
            },
            ..Bridge::default()
        });
        line.spec = Spec::Stream(stream);
        line
    }

    fn lay_over_the_road(points: &[(f64, f64)]) -> Result<(CourseImage, Made), EditError> {
        let image = grid(12);
        let line = bridged_line(points);
        let (road_line, road) = north_road(false);
        let worked = tie_roads(&[(&road_line, road)], &[]).unwrap();
        let refs = [RoadRef {
            label: "Road line 2".to_owned(),
            road: &worked[0],
        }];
        let made = lay(&image, &line, &refs)?;
        let after = applied(&image, &made);
        Ok((after, made))
    }

    #[test]
    fn a_stream_passes_under_a_road_as_a_bridge_with_a_wall_and_an_arch_at_each_mouth() {
        let (after, made) = lay_over_the_road(&[(5.0, 40.0), (115.0, 40.0)]).unwrap();
        let (road_line, road) = north_road(false);
        let worked = tie_roads(&[(&road_line, road)], &[]).unwrap();
        let arch: Vec<&AddedFace> = made.faces.iter().filter(|f| f.look.texture == 11).collect();
        assert_eq!(arch.len(), 2, "one arch at each mouth");
        let top = GROUND;
        for face in &arch {
            assert!(face.look.switches & switch::NO_DRIVE != 0);
            let corners = after.corners(&face.to_bytes());
            let xs: Vec<f64> = corners
                .iter()
                .map(|p| f64::from(p[0]) / f64::from(UNIT))
                .collect();
            // Upright in the road's edge, as wide as the water, from the water's level to the road.
            assert!(xs.iter().all(|&x| (x - xs[0]).abs() < 1.0e-3), "{xs:?}");
            let z = 40.0;
            let beyond = worked[0].nearest_built([xs[0], z]).2;
            assert!(
                beyond.abs() < 0.05,
                "the wall at {xs:?} stands {beyond} m from the road's edge"
            );
            let ys: Vec<f64> = corners
                .iter()
                .map(|p| f64::from(p[1]) / f64::from(UNIT))
                .collect();
            let high = ys.iter().copied().fold(f64::MIN, f64::max);
            let low = ys.iter().copied().fold(f64::MAX, f64::min);
            // It reaches the road's surface and no further: no gap under the road, none of it on it.
            assert!(
                (high - top).abs() < 0.001,
                "the arch reaches the road: {high}"
            );
            assert!(((high - low) - 1.5).abs() < 0.01, "headroom {}", high - low);
            let zs: Vec<f64> = corners
                .iter()
                .map(|p| f64::from(p[2]) / f64::from(UNIT))
                .collect();
            let wide = zs.iter().copied().fold(f64::MIN, f64::max)
                - zs.iter().copied().fold(f64::MAX, f64::min);
            assert!((wide - 4.0).abs() < 0.01, "as wide as the water: {wide}");
        }
        // Stone either side of each arch and along the channel's sides under the road, none of it
        // driven on.
        let stone: Vec<&AddedFace> = made.faces.iter().filter(|f| f.look.texture == 12).collect();
        assert!(stone.len() > 4, "{} stone faces", stone.len());
        assert!(
            stone
                .iter()
                .all(|f| f.look.switches & switch::NO_DRIVE != 0)
        );
        // Under the road the water lies the headroom below it, and what lies there is not driven on.
        let covered: Vec<&AddedFace> = made
            .faces
            .iter()
            .filter(|f| {
                // The test's ground (texture 7) stands for the road's own faces.
                ![7, 11, 12].contains(&f.look.texture)
                    && after.corners(&f.to_bytes()).iter().all(|p| {
                        worked[0]
                            .nearest_built([
                                f64::from(p[0]) / f64::from(UNIT),
                                f64::from(p[2]) / f64::from(UNIT),
                            ])
                            .2
                            <= 1.0e-3
                    })
            })
            .collect();
        assert!(!covered.is_empty());
        for f in &covered {
            assert!(
                f.look.switches & switch::NO_DRIVE != 0,
                "a face under the road is driven on: {:?} at {:?}",
                f.look,
                after.corners(&f.to_bytes())
            );
        }
        let water_under = covered
            .iter()
            .filter(|f| is_water(&f.to_bytes()))
            .flat_map(|f| after.corners(&f.to_bytes()))
            .map(|p| f64::from(p[1]) / f64::from(UNIT))
            .fold(f64::MIN, f64::max);
        assert!(
            water_under <= top - 1.5 + 0.01,
            "the water is at {water_under}"
        );
        // The ground the road stands on is not cut away: nothing taken lies wholly inside the road.
        for gone in &made.replaces {
            let corners = after_corners(&grid(12), *gone);
            assert!(
                corners
                    .iter()
                    .any(|&x| worked[0].nearest_built([x, 40.0]).2 > 0.0),
                "face {gone} of the road's width was cut"
            );
        }
    }

    fn after_corners(image: &CourseImage, face: u32) -> Vec<f64> {
        image
            .corners(&image.faces[face as usize])
            .iter()
            .map(|p| f64::from(p[0]) / f64::from(UNIT))
            .collect()
    }

    #[test]
    fn a_bridge_is_refused_where_it_does_not_fit_naming_how_far_off_it_is_and_a_stream_beginning_on_the_road_is_told()
     {
        // Across the road at an angle.
        let why = lay_over_the_road(&[(5.0, 5.0), (115.0, 75.0)])
            .unwrap_err()
            .0;
        assert!(
            why.contains("degrees off square") && why.contains("Road line 2"),
            "{why}"
        );
        // Beginning on the road: built without a bridge there, and told where it begins.
        let (_, made) =
            lay_over_the_road(&[(60.0, 40.0), (115.0, 40.0)]).unwrap_or_else(|e| panic!("{e}"));
        let begins: Vec<&Warning> = made
            .warnings
            .iter()
            .filter(|w| w.message.contains("begins on Road line 2"))
            .collect();
        assert_eq!(begins.len(), 1, "{:?}", made.warnings);
        assert_eq!(begins[0].place.at, [60_000, 40_000]);
        // Too near the line's end: 7 m from the road's built edge (its verge's edge, 8 m from its
        // middle), told with what the edge is made of and how far to move the first point, and
        // marked where the stream meets the edge.
        let why = lay_over_the_road(&[(45.0, 40.0), (115.0, 40.0)]).unwrap_err();
        let text = &why.0;
        assert!(
            text.contains("passes under Road line 2 40 m along it")
                && text.contains("only 7.0 m of stream")
                && text.contains("each side of the road")
                && text.contains("8.0 m from the road's middle (asphalt 4.0 m, verge 4.0 m)")
                && text.contains("move the stream's first point 3.0 m further from the road"),
            "{text}"
        );
        assert_eq!(why.place().map(|p| p.at), Some([52_000, 40_000]));
        // The same at the line's other end.
        let why = lay_over_the_road(&[(5.0, 40.0), (75.0, 40.0)])
            .unwrap_err()
            .0;
        assert!(
            why.contains("only 7.0 m") && why.contains("the stream's last point"),
            "{why}"
        );
    }

    /// The road line 2 of `north_road` with a side road (line 3) that comes from the north-east and
    /// ends on its middle point, at (60, 60).
    fn north_road_with_a_side_road_ending_on_it() -> Vec<TieRoad> {
        let (main_line, main) = north_road(false);
        let side_road = Road {
            main: false,
            ..main
        };
        let mut side = Line::new(3, Spec::Road(side_road));
        side.points = vec![
            LinePoint::new(110_000, 110_000),
            LinePoint::new(60_000, 60_000),
        ];
        tie_roads(&[(&main_line, main), (&side, side_road)], &[]).unwrap()
    }

    #[test]
    fn a_road_is_built_only_between_the_ends_it_is_laid_to() {
        let worked = north_road_with_a_side_road_ending_on_it();
        // The side road ends on the main road's middle: past it, on the line the side road would go
        // on in, is the main road, then nothing of the side road.
        let past = worked[1].nearest_built([22.5, 22.5]).2;
        assert!(past > 40.0, "{past}");
        let beside = worked[1].nearest_built([85.0, 85.0]).2;
        assert!(beside < -7.0, "{beside}");
        // The main road is laid on past its last point (its run-out), not for ever.
        assert!(worked[0].nearest_built([60.0, 122.0]).2 < 0.0);
        assert!(worked[0].nearest_built([60.0, 620.0]).2 > 300.0);
    }

    #[test]
    fn a_stream_past_the_end_of_a_side_road_passes_no_bridge_under_it() {
        // The stream crosses the line the side road would go on in, 40 m past its end, square to
        // it, and stops 10 m short of the main road's verge; it has 9 m and 6 m each side of where
        // the side road's built width would be, so a bridge there would be refused for want of
        // room (the stage editor did that, naming the side road).
        let image = grid(12);
        let line = bridged_line(&[(20.0, 44.0), (42.0, 22.0)]);
        let worked = north_road_with_a_side_road_ending_on_it();
        let refs = [
            RoadRef {
                label: "Road line 2".to_owned(),
                road: &worked[0],
            },
            RoadRef {
                label: "Secondary road line 3".to_owned(),
                road: &worked[1],
            },
        ];
        let made = lay(&image, &line, &refs).unwrap_or_else(|e| panic!("{e}"));
        assert!(
            made.faces.iter().all(|f| f.look.texture != 11),
            "no bridge's arch"
        );
        assert!(made.warnings.is_empty(), "{:?}", made.warnings);
        assert!(!made.faces.is_empty());
    }

    #[test]
    fn a_crossing_inside_a_slanting_junction_s_zone_is_built_and_warned_of_naming_it_and_the_real_gap()
     {
        let image = grid(12);
        let line = bridged_line(&[(5.0, 60.0), (115.0, 60.0)]);
        let (main_line, main) = north_road(false);
        // A side road leaving the main road's middle point slantwise, 45 degrees.
        let mut side = Line::new(
            3,
            Spec::Road(Road {
                main: false,
                ..main
            }),
        );
        side.points = vec![
            LinePoint::new(60_000, 60_000),
            LinePoint::new(110_000, 110_000),
        ];
        let side_road = Road {
            main: false,
            ..main
        };
        let worked = tie_roads(&[(&main_line, main), (&side, side_road)], &[]).unwrap();
        let zones = worked[0].cut_zones();
        let (from, to, junction) = zones[0];
        assert!(junction && from < 60.0 && to > 60.0, "{zones:?}");
        // (The stream crosses the main road only: the side road is not in the way.)
        let refs = [RoadRef {
            label: "Road line 2".to_owned(),
            road: &worked[0],
        }];
        let made = lay(&image, &line, &refs).unwrap_or_else(|e| panic!("{e}"));
        // The crossing is 60 m along the road, inside the zone: the gap is 0, the zone's own stretch
        // is named, not the crossing's distance from its middle. The bridge is built all the same,
        // and the warning is at the crossing.
        assert_eq!(made.warnings.len(), 1, "{:?}", made.warnings);
        let warning = &made.warnings[0];
        let why = &warning.message;
        assert!(
            why.contains("a junction of the road that takes")
                && why.contains(&format!("{from:.1} to {to:.1} m of it"))
                && why.contains("is 0.0 m from"),
            "{why}"
        );
        assert!(
            (55_000..=65_000).contains(&warning.place.at[1])
                || (55_000..=65_000).contains(&warning.place.at[0]),
            "{:?}",
            warning.place
        );
        assert!(!made.faces.is_empty());
    }

    /// The texture of each face of `made` that is none of the water's (the water is a second picture).
    fn dry_textures(made: &Made) -> Vec<u16> {
        made.faces
            .iter()
            .filter(|f| f.look.texture != 0)
            .map(|f| f.look.texture)
            .collect()
    }

    #[test]
    fn the_bed_and_the_banks_have_pictures_of_their_own_each_with_a_run_along_the_stream() {
        let image = grid(12);
        let mut line = stream_line(&[(5.0, 60.0), (115.0, 60.0)]);
        let mut stream = settings(&line);
        stream.bed = Look {
            texture: 15,
            ..Look::default()
        };
        stream.banks = Some(Look {
            texture: 17,
            ..Look::default()
        });
        stream.banks_run = RoadRun::new(&[18, 19]).unwrap();
        stream.bed_run = RoadRun::new(&[16]).unwrap();
        line.spec = Spec::Stream(stream);
        assert_eq!(stream.problem(&line.label()), None);
        let made = lay(&image, &line, &[]).unwrap();
        let used = dry_textures(&made);
        for t in [15, 16, 17, 18, 19] {
            assert!(used.contains(&t), "texture {t} is not laid: {used:?}");
        }
        // Each is laid round again: the bed's two pictures alternate cell by cell.
        let bed: Vec<u16> = made
            .faces
            .iter()
            .filter(|f| matches!(f.look.texture, 15 | 16))
            .map(|f| f.look.texture)
            .collect();
        assert!(bed.windows(2).any(|w| w[0] != w[1]));
        // The banks keep the bed's picture out and the bed the banks'.
        let after = applied(&image, &made);
        for f in &made.faces {
            let corners = after.corners(&f.to_bytes());
            let flat_bank = f.look.texture >= 17;
            let low = corners
                .iter()
                .map(|p| f64::from(p[1]) / f64::from(UNIT))
                .fold(f64::MAX, f64::min);
            if flat_bank {
                assert!(low > GROUND - 0.9, "a bank picture lies on the bed: {low}");
            }
        }
    }

    #[test]
    fn a_picture_chosen_for_the_bed_or_banks_lies_along_the_stream_not_across_it() {
        let image = grid(12);
        let mut line = stream_line(&[(5.0, 60.0), (115.0, 60.0)]);
        let mut stream = settings(&line);
        stream.bed = Look {
            texture: 15,
            kind: 3,
            ..Look::default()
        };
        stream.banks = Some(Look {
            texture: 17,
            kind: 5,
            ..Look::default()
        });
        line.spec = Spec::Stream(stream);
        let made = lay(&image, &line, &[]).unwrap();
        let after = applied(&image, &made);
        let mut checked = 0;
        for f in made
            .faces
            .iter()
            .filter(|f| matches!(f.look.texture, 15 | 17))
        {
            let bytes = f.to_bytes();
            let c = after.corners(&bytes);
            let quad = [c[0], c[1], c[2], *c.get(3).unwrap_or(&c[2])];
            let Some((u, _)) = placement::directions_of(Look::of(&bytes).kind & 7, quad) else {
                continue;
            };
            // The stream runs along x: the picture's right is along it, on both sides.
            assert!(
                u[0].abs() > 0.7,
                "a picture lies across: {u:?} {:?}",
                f.look
            );
            checked += 1;
        }
        assert!(checked > 10, "{checked}");
    }

    #[test]
    fn a_stream_made_before_the_banks_had_a_picture_gives_them_the_beds_and_reads_back() {
        let image = grid(12);
        let mut line = stream_line(&[(5.0, 60.0), (115.0, 60.0)]);
        let mut stream = settings(&line);
        stream.bed = Look {
            texture: 15,
            ..Look::default()
        };
        stream.banks = None;
        line.spec = Spec::Stream(stream);
        let text = toml::to_string(&super::super::lines::LineText::of(&line)).unwrap();
        assert!(!text.contains("banks"), "{text}");
        let again: super::super::lines::LineText = toml::from_str(&text).unwrap();
        assert_eq!(again.into_line(0..0).unwrap().spec, line.spec);
        assert_eq!(stream.banks_look().texture, 15);
        let made = lay(&image, &line, &[]).unwrap();
        // (The ground's own pieces, cut by the channel, keep the test ground's texture 7.)
        assert!(dry_textures(&made).iter().all(|&t| t == 15 || t == 7));
        assert!(dry_textures(&made).contains(&15));
    }

    #[test]
    fn a_run_needs_its_first_picture_and_laid_textures_make_the_part_s_run() {
        let mut stream = Stream {
            water: water(),
            ..Stream::default()
        };
        stream.bed_run = RoadRun::new(&[3]).unwrap();
        assert!(
            stream
                .problem("Stream 1")
                .unwrap()
                .contains("first picture")
        );
        let laid = Stream::default()
            .with_textures(StreamPart::Banks, &[4, 5, 6])
            .unwrap();
        assert_eq!(laid.banks.map(|l| l.texture), Some(4));
        assert_eq!(laid.banks_run.more(), &[5, 6]);
        assert!(
            Stream::default()
                .with_textures(StreamPart::Water, &[])
                .is_err()
        );
    }

    #[test]
    fn a_stream_with_no_bank_has_upright_sides_and_a_narrow_bank_is_steeper() {
        let image = grid(12);
        let mut line = stream_line(&[(5.0, 60.0), (115.0, 60.0)]);
        let mut stream = settings(&line);
        for bank in [0, 300] {
            stream.bank = bank;
            line.spec = Spec::Stream(stream);
            assert_eq!(stream.problem(&line.label()), None);
            let made = lay(&image, &line, &[]).unwrap();
            let after = applied(&image, &made);
            // Every face is a real one (no corner repeated, not flat on a line) and, with no bank,
            // the bank faces stand upright.
            let mut upright = 0;
            for f in made.faces.iter().map(AddedFace::to_bytes) {
                for t in triangles(&after, &f) {
                    let flat = plan_area(&t) < 1.0e-9;
                    upright += usize::from(flat);
                    if !flat {
                        assert!(turn(&t) != 0.0);
                    }
                }
            }
            assert_eq!(
                bank == 0,
                upright > 0,
                "bank {bank}: {upright} upright faces"
            );
        }
    }

    #[test]
    fn a_stream_may_be_as_thin_as_its_bed_allows() {
        let image = grid(12);
        let mut line = stream_line(&[(5.0, 60.0), (115.0, 60.0)]);
        let mut stream = settings(&line);
        stream.width = 300;
        stream.bank = 0;
        stream.depth = 100;
        line.spec = Spec::Stream(stream);
        assert_eq!(stream.problem(&line.label()), None);
        lay(&image, &line, &[]).expect("a thin stream is built");
        // A bed whose sloping sides would leave no room is refused with the numbers.
        stream.depth = 250;
        line.spec = Spec::Stream(stream);
        let why = lay(&image, &line, &[]).unwrap_err().0;
        assert!(
            why.contains("0.3 m wide") && why.contains("needs 0.6"),
            "{why}"
        );
        stream.width = 299;
        assert!(stream.limit_problem(&line.label()).is_some());
    }

    #[test]
    fn a_narrow_bank_passes_under_a_road_and_the_bridge_is_still_built() {
        let mut line = bridged_line(&[(5.0, 40.0), (115.0, 40.0)]);
        let Spec::Stream(mut stream) = line.spec else {
            unreachable!()
        };
        for bank in [0, 500, 1000] {
            stream.bank = bank;
            line.spec = Spec::Stream(stream);
            assert_eq!(stream.problem(&line.label()), None);
            let image = grid(12);
            let (road_line, road) = north_road(false);
            let worked = tie_roads(&[(&road_line, road)], &[]).unwrap();
            let refs = [RoadRef {
                label: "Road line 2".to_owned(),
                road: &worked[0],
            }];
            let made = lay(&image, &line, &refs).expect("a narrow bank is built");
            assert_eq!(
                made.faces.iter().filter(|f| f.look.texture == 11).count(),
                2,
                "an arch at each mouth"
            );
        }
    }

    #[test]
    fn a_stream_with_a_bridge_is_built_the_same_twice_and_its_file_text_reads_back() {
        let (_, one) = lay_over_the_road(&[(5.0, 40.0), (115.0, 40.0)]).unwrap();
        let (_, two) = lay_over_the_road(&[(5.0, 40.0), (115.0, 40.0)]).unwrap();
        assert_eq!(one.points, two.points);
        assert_eq!(one.faces, two.faces);
        let line = bridged_line(&[(5.0, 40.0), (115.0, 40.0)]);
        let text = toml::to_string(&super::super::lines::LineText::of(&line)).unwrap();
        assert!(text.contains("headroom"), "{text}");
        let again: super::super::lines::LineText = toml::from_str(&text).unwrap();
        assert_eq!(again.into_line(0..0).unwrap().spec, line.spec);
    }
}
