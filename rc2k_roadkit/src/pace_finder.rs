//! Co-driver calls suggested from a route's shape: the bends, how sharp each is, the crests, and
//! the places a builder knows of (junctions, fords, bridges) and the finish, as notes a modder
//! reviews before taking them.
//!
//! The route is the course's checkpoints in the order driven, each one's ground point. Its
//! measures are the game's own: the way along is the sum of the links' lengths across the ground,
//! the heading of each checkpoint that of the link leaving it, in the game's turn units (a whole
//! turn is 2^32). A bend becomes an `auto` corner from a checkpoint before its first turning one
//! to one after its last (`PAD`, as the game's stages place theirs): the game grades it itself as
//! the stage loads (from the heading at the note's end less the one before its start, over the
//! note's length), so the grade the finder tells (`grade`, the game's rule) is the one the
//! co-driver says, and the note stays right when the road is moved a little. A sharp short turn
//! is a square corner, a turn round a hairpin (`SQUARE_TURN_DEG`, `HAIRPIN_TURN_DEG`).
//!
//! How a bend is found: each checkpoint's turn (its heading less the one before) is spread over a
//! short reach of road (`SMOOTH_M`) to read the road's curvature in degrees a metre. A bend is a
//! stretch turning one way at `ENTER_DEG_M` or more somewhere and at `HOLD_DEG_M` or more all
//! along, with the straight ends that do not turn taken off; two bends the same way with less than
//! `MERGE_M` between them are one. A bend that turns less than `LEAST_TURN_DEG` in all is not
//! called.
//!
//! The constants were checked against the game's own 36 stages (both ways): the shares of the
//! calls the finder makes on their routes against the calls the game's stages have, and how many
//! of the game's corners it finds, at the grade the game gives them (an ignored test of the game,
//! `race::pace_suggest_check`).
//!
//! Pure: no file, no platform, `std` used only for `Vec` and `String` (so a program built for
//! wasm uses it as the game does).

use crate::portable::atan2;

/// One metre in the route's measures (16.16).
pub const UNIT: f64 = 65536.0;
/// A whole turn in the game's heading units.
const WHOLE_TURN: f64 = 4_294_967_296.0;
/// A half turn in the game's heading units.
const HALF_TURN: f64 = 2_147_483_648.0;

/// The reach of road, in metres each way, a checkpoint's turn is spread over to read the
/// curvature (the route's checkpoints are about 8 m apart).
pub const SMOOTH_M: f64 = 10.0;
/// The curvature, degrees a metre, somewhere in a stretch that makes it a bend.
pub const ENTER_DEG_M: f64 = 0.3;
/// The curvature, degrees a metre, a bend keeps all along (the same way).
pub const HOLD_DEG_M: f64 = 0.12;
/// The turn, degrees, of a checkpoint at a bend's ends below which it is taken off the bend (the
/// straight before and after it).
pub const END_TURN_DEG: f64 = 1.5;
/// Two bends the same way with less than this between them, in metres, are one.
pub const MERGE_M: f64 = 8.0;
/// The least turn of a bend that is called, in degrees.
pub const LEAST_TURN_DEG: f64 = 12.0;

/// The checkpoints of road a note runs on before a bend's first turning checkpoint and after its
/// last (the game's stages start and end their corners a checkpoint outside the turn).
pub const PAD: usize = 1;

/// A turn of at least this, degrees, in at most `SQUARE_M` metres is a square corner.
pub const SQUARE_TURN_DEG: f64 = 75.0;
/// The longest square corner (from its first turning checkpoint to its last), metres.
pub const SQUARE_M: f64 = 40.0;
/// A turn of at least this, degrees, is a hairpin, within `HAIRPIN_M` metres.
pub const HAIRPIN_TURN_DEG: f64 = 115.0;
/// The longest hairpin, metres (a longer turn round is a long corner the game grades).
pub const HAIRPIN_M: f64 = 110.0;
/// A turn of at least this, degrees, is a tight hairpin, within `HAIRPIN_M` metres.
pub const TIGHT_HAIRPIN_TURN_DEG: f64 = 145.0;

/// The shortest bend that may tighten or open, metres.
pub const CHANGING_M: f64 = 50.0;
/// A bend tightens when its second half turns this many times what its first half does.
pub const TIGHTENS_RATIO: f64 = 3.0;
/// A bend opens when its first half turns this many times what its second half does (the
/// game's stages seldom say it).
pub const OPENS_RATIO: f64 = 6.0;

/// The reach of road each side of a crest its grades are read over, metres.
pub const CREST_REACH_M: f64 = 20.0;
/// The fall in grade over a crest (the grade before less the grade after) that makes it called.
pub const CREST_FALL: f64 = 0.1;
/// How far before a crest's top its call starts, metres (the game's stages call it about three
/// checkpoints before).
pub const CREST_LEAD_M: f64 = 24.0;
/// The fall in grade over a crest that makes it a jump.
pub const JUMP_FALL: f64 = 0.3;

/// The game's grading of an `auto` corner (`race::pace::corner`): the turn x 60 over the length
/// (at least 60 m), graded at these quotients (degrees a metre 0.3, 0.6, 0.9, 1.2).
const GRADE_STEPS: [u64; 4] = [0xCCC, 0x1998, 0x2664, 0x3330];
/// The note length the game grades over at least (16.16).
const LEAST_GRADED: u32 = 0x3C_0000;
/// A note this long or longer is a long corner (16.16; 120 m).
const LONG: u32 = 0x78_0000;

/// The side a corner turns to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Side::Left => "left",
            Side::Right => "right",
        }
    }

    /// What a right-hand call's code adds to the left-hand one's.
    fn code_offset(self) -> u8 {
        match self {
            Side::Left => 0,
            Side::Right => 0x10,
        }
    }
}

/// The game's grade of an `auto` corner from the note's length (16.16 metres) and its turn (the
/// heading at its end less the heading before its start, in the game's units): the side, the grade
/// (1 the gentlest .. 5) and whether it is long. The game's own integer rule.
pub fn grade(length: u32, turn: u32) -> (Side, u8, bool) {
    // The game's tests are on the sign of the difference, as here.
    let long = (length.wrapping_sub(LONG) as i32) >= 0;
    let length = if (length.wrapping_sub(LEAST_GRADED) as i32) < 0 {
        LEAST_GRADED
    } else {
        length
    };
    let side = if (turn as i32) >= 0 {
        Side::Right
    } else {
        Side::Left
    };
    let size = if (turn as i32) < 0 {
        turn.wrapping_neg()
    } else {
        turn
    };
    let quotient = u64::from(size) * 60 / u64::from(length);
    let grade = 1 + GRADE_STEPS.iter().filter(|&&s| quotient > s).count() as u8;
    (side, grade, long)
}

/// A thing a builder knows is on the road (its own data; the route's shape does not show it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thing {
    /// Another road meets this one.
    Junction,
    /// The road runs through water.
    Water,
    /// The road crosses a bridge.
    Bridge,
}

impl Thing {
    fn name(self) -> &'static str {
        match self {
            Thing::Junction => "a junction",
            Thing::Water => "a ford",
            Thing::Bridge => "a bridge",
        }
    }
}

/// A thing on the road and where it is: metres from the start line along the route, from `at` to
/// `to` (the same for a thing at one place).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feature {
    pub at: f64,
    pub to: f64,
    pub thing: Thing,
}

/// A phrase the co-driver says, of those the finder suggests.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Phrase {
    /// A bend the game grades itself (`auto`); the grade and "long" it will give.
    Bend {
        side: Side,
        grade: u8,
        long: bool,
    },
    Square(Side),
    Hairpin(Side),
    TightHairpin(Side),
    Tightens,
    Opens,
    OverCrest,
    Jump,
    /// At a corner that turns into another road.
    Junction,
    PastJunction,
    ThroughWater,
    OverBridge,
    /// "Over, finish, to stop".
    Finish,
}

/// The codes of the words (the game's: the same in every language).
mod code {
    pub const AUTO: u8 = 0x63;
    pub const SQUARE: u8 = 0x06;
    pub const HAIRPIN: u8 = 0x07;
    pub const TIGHT_HAIRPIN: u8 = 0x08;
    pub const FINISH: u8 = 0x2F;
    pub const OPENS: u8 = 0x30;
    pub const TIGHTENS: u8 = 0x32;
    pub const OVER: u8 = 0x34;
    pub const THROUGH: u8 = 0x36;
    pub const PAST: u8 = 0x37;
    pub const CREST: u8 = 0x41;
    pub const JUMP: u8 = 0x42;
    pub const JUNCTION: u8 = 0x44;
    pub const WATER: u8 = 0x45;
    pub const BRIDGE: u8 = 0x47;
}

impl Phrase {
    /// The codes the phrase makes in a route's slots (a bend is the game's `auto` corner).
    pub fn codes(self) -> Vec<u8> {
        match self {
            Phrase::Bend { .. } => vec![code::AUTO],
            Phrase::Square(side) => vec![code::SQUARE + side.code_offset()],
            Phrase::Hairpin(side) => vec![code::HAIRPIN + side.code_offset()],
            Phrase::TightHairpin(side) => vec![code::TIGHT_HAIRPIN + side.code_offset()],
            Phrase::Tightens => vec![code::TIGHTENS],
            Phrase::Opens => vec![code::OPENS],
            Phrase::OverCrest => vec![code::OVER, code::CREST],
            Phrase::Jump => vec![code::JUMP],
            Phrase::Junction => vec![code::JUNCTION],
            Phrase::PastJunction => vec![code::PAST, code::JUNCTION],
            Phrase::ThroughWater => vec![code::THROUGH, code::WATER],
            Phrase::OverBridge => vec![code::OVER, code::BRIDGE],
            Phrase::Finish => vec![code::FINISH],
        }
    }

    /// Whether it is a corner (one a note, first).
    pub fn is_corner(self) -> bool {
        matches!(
            self,
            Phrase::Bend { .. } | Phrase::Square(_) | Phrase::Hairpin(_) | Phrase::TightHairpin(_)
        )
    }
}

/// What made a suggestion, for the list a modder reviews.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Bend,
    Square,
    Hairpin,
    TightHairpin,
    Crest,
    Jump,
    Junction,
    Water,
    Bridge,
    Finish,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Bend => "bend",
            Kind::Square => "square corner",
            Kind::Hairpin => "hairpin",
            Kind::TightHairpin => "tight hairpin",
            Kind::Crest => "crest",
            Kind::Jump => "jump",
            Kind::Junction => "junction",
            Kind::Water => "ford",
            Kind::Bridge => "bridge",
            Kind::Finish => "finish",
        }
    }
}

/// A suggested note: where it is (metres from the start line along the route; its end, when it
/// runs on past its words), what is said, what made it and why, in words.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub at: f64,
    pub to: Option<f64>,
    pub phrases: Vec<Phrase>,
    pub kind: Kind,
    pub reason: String,
    /// The checkpoints the note starts and ends at.
    pub checkpoints: (usize, usize),
}

impl Suggestion {
    /// The codes of its phrases, in order (without the note's end).
    pub fn codes(&self) -> Vec<u8> {
        self.phrases.iter().flat_map(|p| p.codes()).collect()
    }
}

/// A route as the finder reads it.
#[derive(Clone, Copy, Debug)]
pub struct Route<'a> {
    /// Each checkpoint's ground point (x, height, z; 16.16 metres), in the order driven.
    pub points: &'a [[i32; 3]],
    /// The start line's checkpoint.
    pub start: usize,
    /// The finish line's checkpoint, when the route has one after the start.
    pub finish: Option<usize>,
}

/// The first checkpoint after the start line a note may begin at (the game's walk starts two
/// checkpoints after it).
const FIRST_AFTER_START: usize = 2;

/// The length of a link across the ground, as the game measures it (16.16, rounded ties to even).
fn link_length(a: [i32; 3], b: [i32; 3]) -> u32 {
    const PAST_I32: f64 = 2_147_483_648.0;
    let dx = f64::from(b[0].wrapping_sub(a[0]));
    let dz = f64::from(b[2].wrapping_sub(a[2]));
    let root = (dx * dx + dz * dz).sqrt().round_ties_even();
    if root < PAST_I32 {
        root as u32
    } else {
        0x8000_0000
    }
}

/// The heading of the link from `a` to `b`, in the game's units (0 along z, a half turn 2^31).
fn heading(a: [i32; 3], b: [i32; 3]) -> u32 {
    let dx = f64::from(b[0].wrapping_sub(a[0]));
    let dz = f64::from(b[2].wrapping_sub(a[2]));
    let turns = atan2(dx, dz) / core::f64::consts::PI * HALF_TURN;
    turns.round_ties_even() as i64 as u32
}

/// Degrees of a turn in the game's units.
fn degrees(turn: i32) -> f64 {
    f64::from(turn) * 360.0 / WHOLE_TURN
}

/// The route's measures.
struct Shape {
    /// Way along from the first checkpoint (16.16).
    distance: Vec<u32>,
    /// Heading of the link leaving each checkpoint (the last repeats the one before).
    heading: Vec<u32>,
    /// Each checkpoint's turn, in degrees (its heading less the one before; 0 at the first).
    turn: Vec<f64>,
    /// Height, metres.
    height: Vec<f64>,
}

impl Shape {
    fn of(points: &[[i32; 3]]) -> Shape {
        let n = points.len();
        let mut distance = Vec::with_capacity(n);
        let mut sum = 0u32;
        for k in 0..n {
            if k > 0 {
                sum = sum.wrapping_add(link_length(points[k - 1], points[k]));
            }
            distance.push(sum);
        }
        let mut heading: Vec<u32> = (0..n.saturating_sub(1))
            .map(|k| self::heading(points[k], points[k + 1]))
            .collect();
        if let Some(&last) = heading.last() {
            heading.push(last);
        } else if n == 1 {
            heading.push(0);
        }
        let turn = (0..n)
            .map(|k| {
                if k == 0 {
                    0.0
                } else {
                    degrees(heading[k].wrapping_sub(heading[k - 1]) as i32)
                }
            })
            .collect();
        let height = points.iter().map(|p| f64::from(p[1]) / UNIT).collect();
        Shape {
            distance,
            heading,
            turn,
            height,
        }
    }

    /// Metres from checkpoint `a` to `b`.
    fn metres(&self, a: usize, b: usize) -> f64 {
        f64::from(self.distance[b].wrapping_sub(self.distance[a])) / UNIT
    }

    /// The curvature at each checkpoint, degrees a metre (right positive): the turns within
    /// `SMOOTH_M` of it, over twice that.
    fn curvature(&self) -> Vec<f64> {
        let n = self.turn.len();
        let (mut lo, mut hi) = (0usize, 0usize);
        let mut sum = 0.0;
        let mut out = Vec::with_capacity(n);
        for k in 0..n {
            while hi < n && self.metres_abs(k, hi) <= SMOOTH_M {
                sum += self.turn[hi];
                hi += 1;
            }
            while lo < k && self.metres_abs(lo, k) > SMOOTH_M {
                sum -= self.turn[lo];
                lo += 1;
            }
            out.push(sum / (2.0 * SMOOTH_M));
        }
        out
    }

    fn metres_abs(&self, a: usize, b: usize) -> f64 {
        if a <= b {
            self.metres(a, b)
        } else {
            self.metres(b, a)
        }
    }

    /// The game's grade of a note from checkpoint `a` (its first slot) to `b`.
    fn grade(&self, a: usize, b: usize) -> (Side, u8, bool) {
        let length = self.distance[b].wrapping_sub(self.distance[a]);
        let before = a.saturating_sub(1);
        grade(length, self.heading[b].wrapping_sub(self.heading[before]))
    }

    /// The turn from before checkpoint `a` to after `b`, degrees (right positive).
    fn turn_over(&self, a: usize, b: usize) -> f64 {
        self.turn[a..=b].iter().sum()
    }
}

/// A bend found: its first and last turning checkpoints.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bend {
    from: usize,
    to: usize,
}

/// The bends of a route between checkpoints `first` and `last` (both in).
fn bends(shape: &Shape, first: usize, last: usize) -> Vec<Bend> {
    let curve = shape.curvature();
    let sign = |c: f64| {
        if c >= HOLD_DEG_M {
            1
        } else if c <= -HOLD_DEG_M {
            -1
        } else {
            0
        }
    };
    let mut found: Vec<(Bend, i32)> = Vec::new();
    let mut k = first;
    while k <= last {
        let s = sign(curve[k]);
        if s == 0 {
            k += 1;
            continue;
        }
        let from = k;
        let mut peak = 0.0f64;
        while k <= last && sign(curve[k]) == s {
            peak = peak.max(curve[k].abs());
            k += 1;
        }
        let to = k - 1;
        if peak < ENTER_DEG_M {
            continue;
        }
        // The straight ends taken off: checkpoints that turn little, or the other way.
        let turns = |j: usize| f64::from(s) * shape.turn[j] >= END_TURN_DEG;
        let Some(a) = (from..=to).find(|&j| turns(j)) else {
            continue;
        };
        let b = (a..=to).rev().find(|&j| turns(j)).unwrap_or(a);
        match found.last_mut() {
            Some((last_bend, last_sign))
                if *last_sign == s && shape.metres(last_bend.to, a) < MERGE_M =>
            {
                last_bend.to = b;
            }
            _ => found.push((Bend { from: a, to: b }, s)),
        }
    }
    found
        .into_iter()
        .map(|(b, _)| b)
        .filter(|b| shape.turn_over(b.from, b.to).abs() >= LEAST_TURN_DEG)
        .collect()
}

/// The crests of a route between `first` and `last`: each top's checkpoint and the fall in grade
/// over it.
fn crests(shape: &Shape, first: usize, last: usize) -> Vec<(usize, f64)> {
    let n = shape.height.len();
    let mut out: Vec<(usize, f64)> = Vec::new();
    for k in first.max(1)..=last.min(n.saturating_sub(2)) {
        // The checkpoints `CREST_REACH_M` before and after.
        let before = (0..k).rev().find(|&j| shape.metres(j, k) >= CREST_REACH_M);
        let after = (k + 1..n).find(|&j| shape.metres(k, j) >= CREST_REACH_M);
        let (Some(b), Some(a)) = (before, after) else {
            continue;
        };
        let top = shape.height[k];
        if (b..=a).any(|j| shape.height[j] > top) {
            continue;
        }
        let rise = (top - shape.height[b]) / shape.metres(b, k);
        let fall = (top - shape.height[a]) / shape.metres(k, a);
        let change = rise + fall;
        if change < CREST_FALL {
            continue;
        }
        // One call a crest: a flat top holds the first checkpoint.
        if let Some(last) = out.last()
            && shape.metres(last.0, k) < CREST_REACH_M
        {
            continue;
        }
        out.push((k, change));
    }
    out
}

/// Metres to whole millimetres, never past them (so the place lands on its checkpoint again).
fn floor_mm(metres: f64) -> f64 {
    (metres * 1000.0).floor() / 1000.0
}

/// The calls suggested for a route, in the order driven (no two start at one checkpoint; each
/// ends no later than the next starts). `features` are the things a builder knows are on the
/// road, in metres from the start line.
pub fn suggest(route: &Route, features: &[Feature]) -> Vec<Suggestion> {
    let n = route.points.len();
    let first = route.start + FIRST_AFTER_START;
    if n < 2 || first >= n {
        return Vec::new();
    }
    let shape = Shape::of(route.points);
    // Nothing is called past the finish (the finish itself is called at it), nor at the last
    // checkpoint (a note's end must come after its words).
    let last = route
        .finish
        .map_or(n - 2, |f| f.saturating_sub(1).min(n - 2));
    if last < first {
        return Vec::new();
    }
    let metres = |k: usize| floor_mm(shape.metres(route.start, k));
    let checkpoint_at = |m: f64| -> usize {
        let units = (m * UNIT).round() as u64;
        (route.start..n)
            .find(|&k| {
                u64::from(shape.distance[k].wrapping_sub(shape.distance[route.start])) >= units
            })
            .unwrap_or(n - 1)
    };
    let mut out: Vec<Suggestion> = Vec::new();
    let found = bends(&shape, first, last);
    for (i, &bend) in found.iter().enumerate() {
        // The note runs `PAD` checkpoints on each side of the turn, never into the bend before or
        // after.
        let floor = if i > 0 { found[i - 1].to } else { first };
        let ceiling = found.get(i + 1).map_or(last, |b| b.from);
        let from = bend.from.saturating_sub(PAD).max(floor).min(bend.from);
        let to = (bend.to + PAD).min(ceiling).max(bend.to);
        let note = Bend { from, to };
        out.push(bend_note(&shape, bend, note, metres(from), metres(to)));
    }
    // Crests: inside a corner, said after it; elsewhere a note of their own.
    for (top, change) in crests(&shape, first, last) {
        let k = (first..=top)
            .rev()
            .find(|&j| shape.metres(j, top) >= CREST_LEAD_M)
            .unwrap_or(first.min(top));
        let jump = change >= JUMP_FALL;
        let what = format!(
            "the grade falls by {:.0} % over the top{}",
            change * 100.0,
            if jump {
                format!(" ({:.0} % or more: a jump)", JUMP_FALL * 100.0)
            } else {
                String::new()
            }
        );
        let phrase = if jump {
            Phrase::Jump
        } else {
            Phrase::OverCrest
        };
        if let Some(s) = out
            .iter_mut()
            .find(|s| s.checkpoints.0 <= top && k <= s.checkpoints.1)
        {
            s.phrases.push(phrase);
            s.reason.push_str(&format!(
                "; {} in it: {what}",
                if jump { "a jump" } else { "a crest" }
            ));
            continue;
        }
        out.push(Suggestion {
            at: metres(k),
            to: None,
            phrases: vec![phrase],
            kind: if jump { Kind::Jump } else { Kind::Crest },
            reason: format!(
                "{} at {:.0} m, called {CREST_LEAD_M:.0} m before it: {what}",
                if jump { "a jump" } else { "a crest" },
                metres(top)
            ),
            checkpoints: (k, k),
        });
    }
    out.sort_by_key(|s| s.checkpoints.0);
    // The builder's things: in a corner, said in it; elsewhere a note of their own at the thing.
    for feature in features {
        let (a, b) = (
            checkpoint_at(feature.at),
            checkpoint_at(feature.to.max(feature.at)),
        );
        if a < first || a > last {
            continue;
        }
        let inside = out
            .iter()
            .position(|s| s.checkpoints.0 <= b && a <= s.checkpoints.1);
        let at_corner = inside.filter(|&i| out[i].phrases[0].is_corner());
        let phrase = match (feature.thing, at_corner) {
            (Thing::Junction, Some(i)) if matches!(out[i].kind, Kind::Square) => Phrase::Junction,
            (Thing::Junction, _) => Phrase::PastJunction,
            (Thing::Water, _) => Phrase::ThroughWater,
            (Thing::Bridge, _) => Phrase::OverBridge,
        };
        if let Some(i) = inside {
            if !out[i].phrases.contains(&phrase) {
                out[i].phrases.push(phrase);
                out[i].reason.push_str(&format!(
                    "; {} in it at {:.0} m",
                    feature.thing.name(),
                    feature.at
                ));
            }
            continue;
        }
        let k = a;
        out.push(Suggestion {
            at: metres(k),
            to: None,
            phrases: vec![phrase],
            kind: match feature.thing {
                Thing::Junction => Kind::Junction,
                Thing::Water => Kind::Water,
                Thing::Bridge => Kind::Bridge,
            },
            reason: format!(
                "{} at {:.0} m (the road's own data)",
                feature.thing.name(),
                feature.at
            ),
            checkpoints: (k, k),
        });
        out.sort_by_key(|s| s.checkpoints.0);
    }
    if let Some(finish) = route.finish.filter(|&f| f >= first && f < n) {
        out.push(Suggestion {
            at: metres(finish),
            to: None,
            phrases: vec![Phrase::Finish],
            kind: Kind::Finish,
            reason: "the finish line".to_owned(),
            checkpoints: (finish, finish),
        });
    }
    out.sort_by_key(|s| s.checkpoints.0);
    // One note a checkpoint: a later one at a checkpoint already taken is said with the one there.
    let mut kept: Vec<Suggestion> = Vec::with_capacity(out.len());
    for s in out {
        match kept.last_mut() {
            Some(last) if s.checkpoints.0 <= last.checkpoints.1 && !s.phrases[0].is_corner() => {
                for p in s.phrases {
                    if !last.phrases.contains(&p) {
                        last.phrases.push(p);
                    }
                }
                last.reason.push_str(&format!("; with {}", s.reason));
            }
            Some(last) if s.checkpoints.0 < last.checkpoints.1 => {
                // A corner starting inside the note before: that note ends where this starts.
                last.checkpoints.1 = s.checkpoints.0;
                last.to = (last.checkpoints.1 > last.checkpoints.0).then_some(s.at);
                kept.push(s);
            }
            _ => kept.push(s),
        }
    }
    kept
}

/// The note of the bend `bend` (its turning checkpoints) running over `note` (at `at` metres to
/// `to`): the kind of corner from the bend's turn and length, the grade the game gives the note.
fn bend_note(shape: &Shape, bend: Bend, note: Bend, at: f64, to: f64) -> Suggestion {
    let turn = shape.turn_over(bend.from, bend.to);
    let length = shape.metres(bend.from, bend.to);
    let (side, grade, long) = shape.grade(note.from, note.to);
    let size = turn.abs();
    let (head, kind, why) = if size >= HAIRPIN_TURN_DEG && length <= HAIRPIN_M {
        if size >= TIGHT_HAIRPIN_TURN_DEG {
            (
                Phrase::TightHairpin(side),
                Kind::TightHairpin,
                format!(" ({TIGHT_HAIRPIN_TURN_DEG:.0} degrees or more within {HAIRPIN_M:.0} m)"),
            )
        } else {
            (
                Phrase::Hairpin(side),
                Kind::Hairpin,
                format!(" ({HAIRPIN_TURN_DEG:.0} degrees or more within {HAIRPIN_M:.0} m)"),
            )
        }
    } else if size >= SQUARE_TURN_DEG && length <= SQUARE_M {
        (
            Phrase::Square(side),
            Kind::Square,
            format!(" ({SQUARE_TURN_DEG:.0} degrees or more within {SQUARE_M:.0} m)"),
        )
    } else {
        (
            Phrase::Bend { side, grade, long },
            Kind::Bend,
            format!(
                ": the game grades it {} {grade}{}",
                side.name(),
                if long { ", long" } else { "" }
            ),
        )
    };
    let mut phrases = vec![head];
    let mut reason = format!(
        "{} {}, {size:.0} degrees over {length:.0} m{why}",
        kind.name(),
        side.name()
    );
    if kind == Kind::Bend && length >= CHANGING_M {
        let mid = shape.distance[bend.from]
            .wrapping_add(shape.distance[bend.to].wrapping_sub(shape.distance[bend.from]) / 2);
        let split = (bend.from..=bend.to)
            .find(|&k| shape.distance[k] >= mid)
            .unwrap_or(bend.to);
        let early = shape.turn[bend.from..split].iter().sum::<f64>().abs();
        let late = shape.turn[split..=bend.to].iter().sum::<f64>().abs();
        if late >= TIGHTENS_RATIO * early {
            phrases.push(Phrase::Tightens);
            reason.push_str(&format!("; tightens ({early:.0} then {late:.0} degrees)"));
        } else if early >= OPENS_RATIO * late {
            phrases.push(Phrase::Opens);
            reason.push_str(&format!("; opens ({early:.0} then {late:.0} degrees)"));
        }
    }
    Suggestion {
        at,
        to: (note.to > note.from).then_some(to),
        phrases,
        kind,
        reason,
        checkpoints: (note.from, note.to),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One metre in route units.
    const M: f64 = UNIT;

    /// A route of checkpoints `step` metres apart, turning `turns[k]` degrees (right positive)
    /// at checkpoint k, flat unless `heights` says.
    fn route_of(step: f64, turns: &[f64], heights: &[f64]) -> Vec<[i32; 3]> {
        let mut points = Vec::new();
        let (mut x, mut z) = (0.0f64, 0.0f64);
        for k in 0..turns.len() {
            let y = heights.get(k).copied().unwrap_or(0.0);
            points.push([(x * M) as i32, (y * M) as i32, (z * M) as i32]);
            // The heading is measured from z towards x; right turns add.
            let heading: f64 = turns[..=k].iter().sum::<f64>().to_radians();
            x += step * crate::portable::sin(heading);
            z += step * crate::portable::cos(heading);
        }
        points
    }

    fn straight(n: usize) -> Vec<f64> {
        vec![0.0; n]
    }

    #[test]
    fn the_grade_is_the_games_rule() {
        let turn = |deg: f64| (deg / 360.0 * WHOLE_TURN) as i64 as u32;
        let metres = |m: f64| (m * M) as u32;
        // 0.3 degrees a metre and under is 1; the length is at least 60 m.
        assert_eq!(grade(metres(40.0), turn(18.0)), (Side::Right, 1, false));
        assert_eq!(grade(metres(40.0), turn(19.0)), (Side::Right, 2, false));
        assert_eq!(grade(metres(100.0), turn(-61.0)), (Side::Left, 3, false));
        assert_eq!(grade(metres(100.0), turn(-121.0)), (Side::Left, 5, false));
        assert_eq!(grade(metres(130.0), turn(100.0)), (Side::Right, 3, true));
    }

    #[test]
    fn a_straight_route_has_only_its_finish() {
        let points = route_of(8.0, &straight(100), &[]);
        let route = Route {
            points: &points,
            start: 3,
            finish: Some(90),
        };
        let found = suggest(&route, &[]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].phrases, [Phrase::Finish]);
        assert_eq!(found[0].at, 87.0 * 8.0);
    }

    #[test]
    fn a_bend_is_found_from_its_first_turn_to_its_last_and_graded_as_the_game_grades() {
        // 6 checkpoints turning 8 degrees right each (48 degrees over 40 m) after a straight.
        let mut turns = straight(80);
        for t in &mut turns[30..36] {
            *t = 8.0;
        }
        let points = route_of(8.0, &turns, &[]);
        let route = Route {
            points: &points,
            start: 0,
            finish: None,
        };
        let found = suggest(&route, &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        let s = &found[0];
        // One checkpoint of road each side, as the game's stages place their corners.
        assert_eq!(s.checkpoints, (29, 36));
        assert_eq!(s.kind, Kind::Bend);
        // 48 degrees over 56 m, graded over at least 60 m: 0.8 degrees a metre, grade 3.
        assert_eq!(
            s.phrases,
            [Phrase::Bend {
                side: Side::Right,
                grade: 3,
                long: false
            }]
        );
        assert!(
            (s.at - 232.0).abs() < 0.01 && (s.to.unwrap() - 288.0).abs() < 0.01,
            "{s:?}"
        );
    }

    #[test]
    fn sharp_short_turns_are_square_corners_and_hairpins() {
        let mut turns = straight(120);
        // 80 degrees left in two checkpoints (8 m): square.
        turns[20] = -40.0;
        turns[21] = -40.0;
        // 130 degrees right in five checkpoints: a hairpin.
        for t in &mut turns[50..55] {
            *t = 26.0;
        }
        // 170 degrees left in six: a tight hairpin.
        for t in &mut turns[90..96] {
            *t = -170.0 / 6.0;
        }
        let points = route_of(8.0, &turns, &[]);
        let route = Route {
            points: &points,
            start: 0,
            finish: None,
        };
        let heads: Vec<Phrase> = suggest(&route, &[]).iter().map(|s| s.phrases[0]).collect();
        assert_eq!(
            heads,
            [
                Phrase::Square(Side::Left),
                Phrase::Hairpin(Side::Right),
                Phrase::TightHairpin(Side::Left)
            ]
        );
    }

    #[test]
    fn gentle_wiggles_are_not_called_and_bends_close_together_are_one() {
        let mut turns = straight(100);
        // 1 degree a checkpoint for 5: 5 degrees in all, too little.
        for t in &mut turns[10..15] {
            *t = 1.0;
        }
        // Two right bends with one straight checkpoint (8 m) between: one note.
        for t in &mut turns[40..44] {
            *t = 6.0;
        }
        for t in &mut turns[45..49] {
            *t = 6.0;
        }
        let points = route_of(8.0, &turns, &[]);
        let route = Route {
            points: &points,
            start: 0,
            finish: None,
        };
        let found = suggest(&route, &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].checkpoints, (39, 49));
    }

    #[test]
    fn a_bend_that_turns_more_at_its_end_tightens() {
        let mut turns = straight(100);
        for (k, t) in turns[30..40].iter_mut().enumerate() {
            *t = if k < 5 { 2.0 } else { 9.0 };
        }
        let points = route_of(8.0, &turns, &[]);
        let route = Route {
            points: &points,
            start: 0,
            finish: None,
        };
        let found = suggest(&route, &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].phrases[1], Phrase::Tightens, "{found:?}");
    }

    #[test]
    fn crests_and_jumps_from_the_heights() {
        let n = 120;
        let mut heights = vec![0.0; n];
        // A gentle crest at 30 (rise and fall 10 % over 24 m each side), a sharp one at 80.
        for (k, h) in heights.iter_mut().enumerate() {
            let d = (k as f64 - 30.0).abs() * 8.0;
            if d < 40.0 {
                *h += 4.0 - d * 0.1;
            }
            let d = (k as f64 - 80.0).abs() * 8.0;
            if d < 24.0 {
                *h += 6.0 - d * 0.25;
            }
        }
        let points = route_of(8.0, &straight(n), &heights);
        let route = Route {
            points: &points,
            start: 0,
            finish: None,
        };
        let found: Vec<(usize, Vec<Phrase>)> = suggest(&route, &[])
            .into_iter()
            .map(|s| (s.checkpoints.0, s.phrases))
            .collect();
        assert_eq!(
            found,
            // Each called three checkpoints (24 m) before its top.
            [(27, vec![Phrase::OverCrest]), (77, vec![Phrase::Jump])]
        );
    }

    #[test]
    fn the_builders_things_join_the_corner_they_are_in_or_stand_alone() {
        let mut turns = straight(100);
        turns[20] = 45.0;
        turns[21] = 45.0;
        let points = route_of(8.0, &turns, &[]);
        let route = Route {
            points: &points,
            start: 0,
            finish: None,
        };
        let features = [
            Feature {
                at: 162.0,
                to: 166.0,
                thing: Thing::Junction,
            },
            Feature {
                at: 400.0,
                to: 420.0,
                thing: Thing::Water,
            },
            Feature {
                at: 600.0,
                to: 600.0,
                thing: Thing::Junction,
            },
        ];
        let found: Vec<Vec<Phrase>> = suggest(&route, &features)
            .into_iter()
            .map(|s| s.phrases)
            .collect();
        assert_eq!(
            found,
            [
                vec![Phrase::Square(Side::Right), Phrase::Junction],
                vec![Phrase::ThroughWater],
                vec![Phrase::PastJunction]
            ]
        );
    }

    #[test]
    fn nothing_starts_before_the_games_walk_or_after_the_finish() {
        let mut turns = straight(60);
        turns[3] = 40.0;
        turns[50] = 40.0;
        let points = route_of(8.0, &turns, &[]);
        let route = Route {
            points: &points,
            start: 2,
            finish: Some(45),
        };
        let found = suggest(&route, &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].kind, Kind::Finish);
    }

    #[test]
    fn the_codes_are_the_games() {
        assert_eq!(Phrase::Square(Side::Right).codes(), [0x16]);
        assert_eq!(Phrase::TightHairpin(Side::Left).codes(), [0x08]);
        assert_eq!(Phrase::OverCrest.codes(), [0x34, 0x41]);
        assert_eq!(Phrase::PastJunction.codes(), [0x37, 0x44]);
        assert_eq!(
            Phrase::Bend {
                side: Side::Left,
                grade: 2,
                long: true
            }
            .codes(),
            [0x63]
        );
    }
}
