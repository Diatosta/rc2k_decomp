//! The walls of a stage read as wall presets (the Lines tool's ready-made looks "from the game's
//! stages"): the stacks of upright faces near the road, strung into rows by the feet they share
//! (where several meet, each goes on in the one most like it straight ahead: hedges and tree walls
//! stand foot to foot, with single trees before them), each row cut into the runs whose columns of
//! pictures go round in a pattern, and the runs of one pattern and about one height gathered into a
//! kind of wall that a wall line can lay. Kinds a player cannot tell apart are then made one
//! (`fold`): the same pictures in turn at much the same height, and the broken stretches of a
//! pattern another kind has whole. What is in no kind is counted by why (`Left`).
//!
//! A kind keeps the stage's texture numbers; the caller says what each texture is (the game's
//! picture and its record, or why a preset cannot name it) when the kind is made a preset. What a
//! wall line cannot make is said: as a note when the preset comes near (one-sided faces, pieces of
//! differing lengths, heights that change along the wall, a longer pattern), or as the reason there
//! is no preset.
//! The reading of the files, the stage names and the list are the caller's.

use super::EditError;
use super::build::{PickedBands, bands_of_wall};
use super::describe::flatness;
use super::image::{CourseImage, Point, UNIT, is_drawn};
use super::lines::{LEAST_SPACING, MOST_HEIGHT, MOST_SPACING};
use super::look::{Look, WALL_A, WALL_B};
use super::placement::{FaceAxis, flipped, order_for_listing};
use super::thick_wall::Stands;
use super::wall_columns::laid_as_a_line_lays;
use super::wall_pattern::{LAYERS, MOST_COLUMNS};
use super::wall_preset::{Layer, MOST_NAME, Make, Picture, Preset};
use super::wall_words::{Stuff, UNKNOWN};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

/// How far from the road (metres, on the ground plan) a wall's foot may stand to be one of the
/// walls along it: as far as is looked at over a field or two.
pub const NEAR_ROAD: f64 = 150.0;
/// The lowest a stack of faces is to be a wall (millimetres): a kerb or a step is none.
pub const LEAST_HEIGHT: i32 = 500;
/// How flat a face may be to stand (the height share of its normal): as the editor's own walls.
const UPRIGHT_BELOW: f64 = 0.5;
/// The fewest pieces a run of one pattern is, and the fewest times the pattern goes round in it.
pub const LEAST_PIECES: usize = 3;
pub const LEAST_ROUNDS: usize = 2;
/// Of the pieces that meet at one place, two are neighbours in a row when they go on in about one
/// line (the cosine of the turn between them at least this) and their lowest layers differ in height
/// by at most this share.
const STRAIGHT_ON: f64 = 0.5;
const NEIGHBOUR_HEIGHT_SLACK: f64 = 0.35;
/// The longest pattern looked for: those past `MOST_COLUMNS` are found to be told of, not laid.
pub const LONGEST_PATTERN: usize = 8;
/// How much (a share of the kind's) a layer's height may differ for a run to be of the kind.
const KIND_HEIGHT_SLACK: f64 = 0.15;
/// How much a layer's heights may spread along a kind (the standard deviation as a share of the
/// mean) before the preset, laid at the mean, is told to be near only. (The pieces' lengths spread
/// as the ground and the bends have them: a wall line lays its posts along its own line.)
const SPREAD_SLACK: f64 = 0.25;
/// The fewest pieces a kind of wall is, in all its runs, to be listed (about a hundred metres);
/// twice as many when it stands only in rows shorter than `LONG_ROW` (gateposts, bits of railing).
pub const LEAST_LISTED: usize = 12;
const LEAST_LISTED_SHORT: usize = 2 * LEAST_LISTED;
const LONG_ROW: usize = 6;
/// Two kinds of the same pictures in turn look the same when each layer's heights differ by at most
/// this share of the higher, or this many millimetres. The game stretches one hedge or fence over
/// the ground's bumps by as much within one run, and the next heights it builds the same pictures
/// at are half as high again or more.
const ALIKE_HEIGHT_SLACK: f64 = 0.25;
const ALIKE_HEIGHT_MM: f64 = 300.0;
/// A kind all of whose pictures are another's, layer by layer, is that one with its order broken (a
/// column left out or twice, a crown over the other foot) when it has less than this share of the
/// other's pieces; with more it is a look of its own.
const BROKEN_SHARE: f64 = 0.25;
/// The share (per cent) of a kind's pieces from which what they have otherwise is told, and a height
/// some of its runs have counts for the heights it is named by.
const TOLD_FROM: usize = 5;
/// Heights and lengths are rounded to this (millimetres): the game's walls are built in sixteenths
/// of a metre.
const ROUNDING: f64 = 62.5;

/// A column of pictures of a wall: from the ground up, the stage's texture and the order that lays
/// it as a wall line's faces lay theirs.
pub type Column = Vec<(u16, u8)>;

/// A stack of upright faces standing on the ground: one piece of a wall.
#[derive(Clone, Debug)]
struct Piece {
    bands: PickedBands,
    /// Its foot's two places (the points' own).
    ends: [Point; 2],
    /// Whether every face is drawn from both sides.
    two_sided: bool,
    /// Whether the ground beside its foot is a wall for the car.
    solid: bool,
}

impl Piece {
    /// Each layer's height, in millimetres.
    fn heights(&self) -> Vec<f64> {
        std::iter::once(self.bands.height)
            .chain(self.bands.more.iter().map(|b| b.height))
            .map(|m| m * 1000.0)
            .collect()
    }

    /// The length of its foot, in millimetres.
    fn length(&self) -> f64 {
        let d = |k: usize| f64::from(self.ends[1][k]) - f64::from(self.ends[0][k]);
        (d(0) * d(0) + d(2) * d(2)).sqrt() / f64::from(UNIT) * 1000.0
    }

    /// The middle of its foot on the ground plan, in metres.
    fn middle(&self) -> [f64; 2] {
        let m = |k: usize| {
            (f64::from(self.ends[0][k]) + f64::from(self.ends[1][k])) / 2.0 / f64::from(UNIT)
        };
        [m(0), m(2)]
    }
}

/// A kind of wall of a stage: one pattern of columns, its layers about one height.
#[derive(Clone, Debug, PartialEq)]
pub struct WallKind {
    /// One round of the pattern, in the stage's textures.
    pub round: Vec<Column>,
    /// Each layer's height (millimetres), the runs' mean, rounded.
    pub heights: Vec<i32>,
    /// The pieces' mean length (millimetres), rounded: the post spacing.
    pub spacing: i32,
    /// The lowest and highest each layer is (millimetres) in the runs of the looks made one with it.
    pub reach: Vec<[i32; 2]>,
    /// How many pieces of the stage are of the kind, in how many runs, and how long they are
    /// together (millimetres).
    pub pieces: usize,
    pub runs: usize,
    pub length: i64,
    /// Whether most of its pieces are walls for the car.
    pub solid: bool,
    /// The share of its pieces drawn from one side only (in per cent).
    pub one_sided: usize,
    /// The most spread of a layer's heights (a share of the mean).
    pub height_spread: f64,
    /// Its stacks had more layers than a wall line makes (the highest are not in `round`).
    pub cut: bool,
    /// The share of its pieces (per cent) that lack an upper layer of the pattern, and that have
    /// another picture than the pattern's in one.
    pub lacking: usize,
    pub varied: usize,
    /// The share of its pieces (per cent) in runs that have its columns in another order.
    pub broken: usize,
    /// Where one of its pieces stands: the middle of its foot (metres: x, height, z).
    pub at: [f64; 3],
}

/// What a stage's walls came to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StageWalls {
    pub kinds: Vec<WallKind>,
    /// The pieces (or, for `Left::NotFour`, the faces) in no kind's run, by why.
    pub left: BTreeMap<Left, usize>,
}

impl StageWalls {
    /// The pieces of walls no look of the list has the pictures of.
    pub fn loose(&self) -> usize {
        [Left::Few, Left::Mixed]
            .iter()
            .filter_map(|l| self.left.get(l))
            .sum()
    }
}

/// Why an upright face of the course is in no listed kind of wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Left {
    /// Its look is a listed one: a stretch too short or too broken to be a run of it.
    Listed,
    /// It stands alone, no other piece beside it: a single tree, a post, a sign.
    Alone,
    /// A row whose pictures are no listed look's and go round in no pattern.
    Mixed,
    /// It is of a pattern the stage has too few pieces of (`LEAST_LISTED`).
    Few,
    /// It has no picture: an edge of the course that is not seen.
    NoPicture,
    /// It is lower than `LEAST_HEIGHT`.
    Low,
    /// It is further than `NEAR_ROAD` from the road.
    Far,
    /// It has not four corners, two over two.
    NotFour,
}

impl Left {
    pub const ALL: [Left; 8] = [
        Left::Listed,
        Left::Alone,
        Left::Mixed,
        Left::Few,
        Left::NoPicture,
        Left::Low,
        Left::Far,
        Left::NotFour,
    ];

    /// The reason in a few words, for a table.
    pub fn label(self) -> &'static str {
        match self {
            Left::Listed => "short or broken stretch of a listed look",
            Left::Alone => "stands alone (single trees, posts)",
            Left::Mixed => "a row of mixed pictures in no order",
            Left::Few => "a look of too few pieces",
            Left::NoPicture => "no picture (not seen)",
            Left::Low => "lower than half a metre",
            Left::Far => "far from the road",
            Left::NotFour => "not four corners, two over two",
        }
    }
}

/// How near a kind of wall a preset comes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Fit {
    /// The preset lays the wall as the stage has it.
    #[serde(rename = "exact")]
    Exact,
    /// It lays it near: what differs.
    #[serde(rename = "near")]
    Near(Vec<String>),
    /// A wall line cannot lay it: why.
    #[serde(rename = "none")]
    No(String),
}

/// The places along the road (metres, on the ground plan) a wall's foot is measured from.
pub fn road_places(image: &CourseImage) -> Vec<[f64; 2]> {
    super::road_scan::route_faces(image)
        .into_iter()
        .filter_map(|f| {
            let corners = image.corners(image.faces.get(f as usize)?);
            (!corners.is_empty()).then(|| {
                let n = corners.len() as f64;
                [
                    corners.iter().map(|p| f64::from(p[0])).sum::<f64>() / n / f64::from(UNIT),
                    corners.iter().map(|p| f64::from(p[2])).sum::<f64>() / n / f64::from(UNIT),
                ]
            })
        })
        .collect()
}

/// Whether a place is within `NEAR_ROAD` of one of `places`, by a grid of the places.
struct Near {
    cells: HashMap<(i64, i64), Vec<[f64; 2]>>,
}

impl Near {
    fn new(places: &[[f64; 2]]) -> Self {
        let mut cells: HashMap<(i64, i64), Vec<[f64; 2]>> = HashMap::new();
        for &p in places {
            cells.entry(Self::cell(p)).or_default().push(p);
        }
        Self { cells }
    }

    fn cell(p: [f64; 2]) -> (i64, i64) {
        (
            (p[0] / NEAR_ROAD).floor() as i64,
            (p[1] / NEAR_ROAD).floor() as i64,
        )
    }

    fn near(&self, p: [f64; 2]) -> bool {
        let (cx, cz) = Self::cell(p);
        (cx - 1..=cx + 1).any(|x| {
            (cz - 1..=cz + 1).any(|z| {
                self.cells.get(&(x, z)).is_some_and(|ps| {
                    ps.iter().any(|q| {
                        (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2) <= NEAR_ROAD * NEAR_ROAD
                    })
                })
            })
        })
    }
}

/// The pieces of wall of the course: every stack of upright faces (four corners, at least
/// `LEAST_HEIGHT` high) whose foot stands within `NEAR_ROAD` of `road`; two pieces back to back
/// (one face for each side, of the same pictures) are one piece drawn from both sides; a hedge and
/// the trees over it on one foot are two. The upright faces that are none are counted in `left`.
fn pieces(
    image: &CourseImage,
    road: &[[f64; 2]],
    same: SameTexture,
    left: &mut BTreeMap<Left, usize>,
) -> Vec<Piece> {
    let mut leave = |why: Left| *left.entry(why).or_default() += 1;
    let users = image.point_users();
    let places = Places::new(image);
    let near = Near::new(road);
    let mut seen = vec![false; image.faces.len()];
    let mut out: Vec<Piece> = Vec::new();
    let pictures = |piece: &Piece| -> Vec<u16> {
        let texture = |&f: &u32| same(Look::of(&image.faces[f as usize]).texture);
        piece.bands.faces.iter().map(texture).collect()
    };
    let mut by_foot: HashMap<([Point; 2], Vec<u16>), usize> = HashMap::new();
    for (n, bytes) in image.faces.iter().enumerate() {
        if seen[n] || !is_drawn(bytes) || flatness(image, bytes).is_none_or(|f| f > UPRIGHT_BELOW) {
            continue;
        }
        let Ok(bands) = bands_of_wall(image, &users, n as u32) else {
            leave(Left::NotFour);
            continue;
        };
        // A stack is met from each of its faces: it is taken once, from the first.
        let first_seen = bands.faces.iter().any(|&f| seen[f as usize]);
        for &f in &bands.faces {
            seen[f as usize] = true;
        }
        if first_seen {
            continue;
        }
        if (bands.height * 1000.0).round() < f64::from(LEAST_HEIGHT) {
            leave(Left::Low);
            continue;
        }
        let mut ends = bands.foot.map(|p| image.points[p as usize]);
        if ends[0][0] == ends[1][0] && ends[0][2] == ends[1][2] {
            leave(Left::NotFour);
            continue;
        }
        ends.sort_unstable();
        let piece = Piece {
            two_sided: bands
                .faces
                .iter()
                .all(|&f| image.faces[f as usize][0] & super::build::TWO_SIDED != 0),
            solid: walled_foot(image, &users, &places, &bands),
            ends,
            bands,
        };
        if !near.near(piece.middle()) {
            leave(Left::Far);
            continue;
        }
        let foot = (piece.ends, pictures(&piece));
        match by_foot.get(&foot) {
            // The other side of a piece already found: the wall is drawn from both sides.
            Some(&k) => out[k].two_sided = true,
            None => {
                by_foot.insert(foot, out.len());
                out.push(piece);
            }
        }
    }
    out
}

/// The points of the course by place: a wall's foot and the ground under it may have points of
/// their own at one place.
struct Places(HashMap<Point, Vec<u32>>);

impl Places {
    fn new(image: &CourseImage) -> Self {
        let mut map: HashMap<Point, Vec<u32>> = HashMap::new();
        for (n, &p) in image.points.iter().enumerate() {
            map.entry(p).or_default().push(n as u32);
        }
        Self(map)
    }

    /// The faces with a corner at `place`.
    fn faces_at<'a>(
        &'a self,
        users: &'a super::image::PointUsers,
        place: Point,
    ) -> impl Iterator<Item = u32> + 'a {
        self.0
            .get(&place)
            .into_iter()
            .flatten()
            .flat_map(move |&p| users.of(p).iter().copied())
    }
}

/// Whether the ground the piece stands on is a wall for the car there: a face (not the piece's own)
/// with corners at both ends of the foot has the wall bits.
fn walled_foot(
    image: &CourseImage,
    users: &super::image::PointUsers,
    places: &Places,
    bands: &PickedBands,
) -> bool {
    let [a, b] = bands.foot.map(|p| image.points[p as usize]);
    let at_b: Vec<u32> = places.faces_at(users, b).collect();
    places.faces_at(users, a).any(|g| {
        at_b.contains(&g)
            && !bands.faces.contains(&g)
            && image
                .faces
                .get(g as usize)
                .is_some_and(|f| is_drawn(f) && Look::of(f).switches & (WALL_A | WALL_B) != 0)
    })
}

/// The pieces that go on into each other at the place `end` where the feet of `here` meet, in
/// pairs. Two alone always do (but for two on one foot, which stand behind each other). Of more,
/// those that carry on in about one line, drawn from the same sides and about as high, the pair
/// that does so best first: a hedge before a tree wall goes on as the hedge, the tree wall as the
/// tree wall, and the single tree standing across them with neither.
fn neighbours(pieces: &[Piece], here: &[usize], end: Point) -> Vec<(usize, usize)> {
    if let &[a, b] = here {
        let one_foot = pieces[a].ends == pieces[b].ends;
        return if one_foot { Vec::new() } else { vec![(a, b)] };
    }
    // The direction a piece leaves the place in, on the ground plan.
    let away = |n: usize| {
        let ends = pieces[n].ends;
        let to = if ends[0] == end { ends[1] } else { ends[0] };
        let d = [0, 2].map(|k| f64::from(to[k]) - f64::from(end[k]));
        let long = (d[0] * d[0] + d[1] * d[1]).sqrt();
        d.map(|v| v / long)
    };
    let mut pairs: Vec<(f64, usize, usize)> = Vec::new();
    for (k, &a) in here.iter().enumerate() {
        for &b in &here[k + 1..] {
            let (p, q) = (&pieces[a], &pieces[b]);
            let (low, high) = (
                p.bands.height.min(q.bands.height),
                p.bands.height.max(q.bands.height),
            );
            let (u, v) = (away(a), away(b));
            let straight = -(u[0] * v[0] + u[1] * v[1]);
            let differs = (high - low) / high;
            if p.two_sided == q.two_sided
                && differs <= NEIGHBOUR_HEIGHT_SLACK
                && straight >= STRAIGHT_ON
            {
                pairs.push((straight - differs, a, b));
            }
        }
    }
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut taken: Vec<usize> = Vec::new();
    let mut out = Vec::new();
    for (_, a, b) in pairs {
        if !taken.contains(&a) && !taken.contains(&b) {
            taken.extend([a, b]);
            out.push((a, b));
        }
    }
    out
}

/// The pieces strung into rows, each going on at its ends into its neighbour there (`neighbours`).
/// Each row in order from one end (a ring from any piece).
fn rows(pieces: &[Piece]) -> Vec<Vec<usize>> {
    let mut at: HashMap<Point, Vec<usize>> = HashMap::new();
    for (n, p) in pieces.iter().enumerate() {
        for end in p.ends {
            at.entry(end).or_default().push(n);
        }
    }
    let mut after: HashMap<(usize, Point), usize> = HashMap::new();
    for (&end, here) in &at {
        for (a, b) in neighbours(pieces, here, end) {
            after.insert((a, end), b);
            after.insert((b, end), a);
        }
    }
    let next = |n: usize, end: Point| after.get(&(n, end)).copied();
    let mut done = vec![false; pieces.len()];
    let mut out = Vec::new();
    let walk = |start: usize, from: Option<Point>, done: &mut Vec<bool>| {
        let mut row = vec![start];
        done[start] = true;
        let mut here = start;
        let mut came = from;
        loop {
            let ends = pieces[here].ends;
            let out_end = match came {
                Some(c) if ends[0] == c => ends[1],
                Some(_) => ends[0],
                None => ends[1],
            };
            match next(here, out_end) {
                Some(m) if !done[m] => {
                    done[m] = true;
                    row.push(m);
                    came = Some(out_end);
                    here = m;
                }
                _ => return row,
            }
        }
    };
    // From the ends of open rows first, then round the rings left.
    for n in 0..pieces.len() {
        if done[n] {
            continue;
        }
        let ends = pieces[n].ends;
        if let Some(open) = ends.iter().find(|&&e| next(n, e).is_none()) {
            out.push(walk(n, Some(*open), &mut done));
        }
    }
    for n in 0..pieces.len() {
        if !done[n] {
            out.push(walk(n, None, &mut done));
        }
    }
    out
}

/// The columns of a row, each piece's pictures laid as a wall line walked along the row lays them;
/// `None` for a piece whose faces give no such way or have no picture. A picture the stage's table
/// has several times is one (`same` gives the number that stands for it).
fn columns(
    image: &CourseImage,
    pieces: &[Piece],
    row: &[usize],
    same: SameTexture,
) -> Vec<Option<Column>> {
    let mid: Vec<[f64; 2]> = row.iter().map(|&n| pieces[n].middle()).collect();
    row.iter()
        .enumerate()
        .map(|(k, &n)| {
            let piece = &pieces[n];
            let way = if row.len() == 1 {
                let e = piece.ends;
                [
                    f64::from(e[1][0]) - f64::from(e[0][0]),
                    f64::from(e[1][2]) - f64::from(e[0][2]),
                ]
            } else {
                let (a, b) = (mid[k.saturating_sub(1)], mid[(k + 1).min(mid.len() - 1)]);
                [b[0] - a[0], b[1] - a[1]]
            };
            piece
                .bands
                .faces
                .iter()
                .map(|&f| {
                    let look = Look::of(&image.faces[f as usize]);
                    // A face with no picture is no wall's.
                    if look.texture == 0 {
                        return None;
                    }
                    let order = laid_as_a_line_lays(image, f, way, look.kind & 7).ok()?;
                    Some((same(look.texture), order))
                })
                .collect()
        })
        .collect()
}

/// The number that stands for every texture of the stage's table with the same picture laid the same
/// way.
pub type SameTexture<'a> = &'a dyn Fn(u16) -> u16;

/// A stretch of a row whose columns go round in a pattern.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub at: usize,
    pub pieces: usize,
    pub period: usize,
}

/// The stretches of `columns` that go round in a pattern of 1 to `LONGEST_PATTERN` columns at least
/// `LEAST_ROUNDS` times and over at least `LEAST_PIECES` pieces, each as long as the pattern holds
/// (whole rounds); the shortest pattern of the longest stretch is taken.
pub fn find_runs(columns: &[Option<Column>]) -> Vec<Run> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < columns.len() {
        let mut best: Option<(usize, usize)> = None;
        for period in 1..=LONGEST_PATTERN.min(columns.len() - at) {
            let round = &columns[at..at + period];
            if round.iter().any(Option::is_none) {
                break;
            }
            // A wall line's columns have one number of layers.
            if round
                .iter()
                .any(|c| c.as_ref().map(Vec::len) != round[0].as_ref().map(Vec::len))
            {
                break;
            }
            // Not the repeat of a shorter pattern.
            if (1..period)
                .filter(|d| period % d == 0)
                .any(|d| (0..period).all(|i| round[i] == round[(i + d) % period]))
            {
                continue;
            }
            let mut end = at;
            while end + period < columns.len() && columns[end] == columns[end + period] {
                end += 1;
            }
            let whole = (end + period - at) / period * period;
            if whole / period >= LEAST_ROUNDS
                && whole >= LEAST_PIECES
                && best.is_none_or(|(_, w)| whole > w)
            {
                best = Some((period, whole));
            }
        }
        match best {
            Some((period, whole)) => {
                out.push(Run {
                    at,
                    pieces: whole,
                    period,
                });
                at += whole;
            }
            None => at += 1,
        }
    }
    out
}

/// The order that lays a picture as `order` does on a face walked the other way (its left and
/// right corners change places).
fn walked_back(order: u8) -> u8 {
    order_for_listing(order, [1, 0, 3, 2]).unwrap_or(order)
}

/// The column as a wall walked the other way has it.
fn column_back(column: &Column) -> Column {
    column.iter().map(|&(t, o)| (t, walked_back(o))).collect()
}

/// The same pattern however it is met: of its turns, and the turns of it walked the other way
/// (columns in the other order, each picture turned to match), the least.
pub fn first_turn(round: &[Column]) -> Vec<Column> {
    let back: Vec<Column> = round.iter().rev().map(column_back).collect();
    [round.to_vec(), back]
        .iter()
        .flat_map(|r| {
            (0..r.len()).map(move |s| (0..r.len()).map(|k| r[(s + k) % r.len()].clone()).collect())
        })
        .min()
        .unwrap_or_default()
}

/// The walls along the road of the course: its kinds, those that line the most of it first.
pub fn scan(image: &CourseImage, same: SameTexture) -> StageWalls {
    scan_near(image, &road_places(image), same)
}

/// The walls whose feet stand within `NEAR_ROAD` of `road` (places on the ground plan, metres).
pub fn scan_near(image: &CourseImage, road: &[[f64; 2]], same: SameTexture) -> StageWalls {
    let mut left = BTreeMap::new();
    let pieces = pieces(image, road, same, &mut left);
    let mut found: Vec<Gathered> = Vec::new();
    // The pieces in no run: each one's column and whether it stands in a row of its own.
    let mut loose: Vec<(Option<Column>, bool)> = Vec::new();
    for row in rows(&pieces) {
        let columns = columns(image, &pieces, &row, same);
        let covered = gather_row(&mut found, &pieces, &row, &columns);
        loose.extend(
            columns
                .into_iter()
                .zip(covered)
                .filter(|(_, covered)| !covered)
                .map(|(column, _)| (column, row.len() == 1)),
        );
    }
    let mut kinds = Vec::new();
    for look in fold(by_height(found, &pieces)) {
        let count = look.pieces();
        let least = if look.host.long_row {
            LEAST_LISTED
        } else {
            LEAST_LISTED_SHORT
        };
        if count < least {
            *left.entry(Left::Few).or_default() += count;
        } else {
            kinds.push(look.kind(&pieces));
        }
    }
    kinds.sort_by_key(|k| std::cmp::Reverse(k.length));
    let listed = Listed::of(&kinds);
    for (column, alone) in loose {
        let why = match column {
            None => Left::NoPicture,
            Some(c) if listed.has(&c) => Left::Listed,
            Some(_) if alone => Left::Alone,
            Some(_) => Left::Mixed,
        };
        *left.entry(why).or_default() += 1;
    }
    StageWalls { kinds, left }
}

/// The columns of the listed kinds, met from either end, with those that lack upper layers.
struct Listed(std::collections::HashSet<Column>);

impl Listed {
    fn of(kinds: &[WallKind]) -> Self {
        Self(
            kinds
                .iter()
                .flat_map(|k| k.round.iter())
                .flat_map(|c| [c.clone(), column_back(c)])
                .flat_map(|c| (1..=c.len()).map(move |n| c[..n].to_vec()))
                .collect(),
        )
    }

    fn has(&self, column: &Column) -> bool {
        self.0.contains(column)
    }
}

/// The runs of one pattern found in a stage.
struct Gathered {
    round: Vec<Column>,
    cut: bool,
    runs: Vec<Members>,
}

/// A run's pieces, how many of them lack layers of the pattern and how many have other pictures in
/// them, and whether it is of a long row.
struct Members {
    pieces: Vec<usize>,
    lacking: usize,
    varied: usize,
    long_row: bool,
}

/// The runs of the row put with the others of their patterns: first those whose whole columns go
/// round, then, in what is left, those whose lowest layer does while the layers above come and go
/// (the game's hedges and tree walls have crowns on some pieces only, and of a few pictures). Which
/// pieces of the row are in one.
fn gather_row(
    found: &mut Vec<Gathered>,
    pieces: &[Piece],
    row: &[usize],
    columns: &[Option<Column>],
) -> Vec<bool> {
    let mut covered = vec![false; row.len()];
    for run in find_runs(columns) {
        let stretch = run.at..run.at + run.pieces;
        covered[stretch.clone()].fill(true);
        let round: Vec<Column> = columns[run.at..run.at + run.period]
            .iter()
            .map(|c| c.clone().unwrap_or_default())
            .collect();
        let whole = Whole {
            round,
            lacking: 0,
            varied: 0,
        };
        gather(found, pieces, whole, &row[stretch], row.len());
    }
    let mut at = 0;
    while at < row.len() {
        if covered[at] {
            at += 1;
            continue;
        }
        let end = (at..row.len()).find(|&k| covered[k]).unwrap_or(row.len());
        let lowest: Vec<Option<Column>> = columns[at..end]
            .iter()
            .map(|c| c.as_ref().and_then(|c| c.first()).map(|&cell| vec![cell]))
            .collect();
        for run in find_runs(&lowest) {
            let stretch = at + run.at..at + run.at + run.pieces;
            if let Some(whole) = whole_round(&columns[stretch.clone()], run.period) {
                covered[stretch.clone()].fill(true);
                gather(found, pieces, whole, &row[stretch], row.len());
            }
        }
        at = end;
    }
    covered
}

/// The run of `members` (pieces of a row of `row` pieces) with the pattern `whole` kept with the
/// others of its pattern.
fn gather(
    found: &mut Vec<Gathered>,
    pieces: &[Piece],
    whole: Whole,
    members: &[usize],
    row: usize,
) {
    let cut = members.iter().any(|&n| pieces[n].bands.cut);
    let round = first_turn(&whole.round);
    let run = Members {
        pieces: members.to_vec(),
        lacking: whole.lacking,
        varied: whole.varied,
        long_row: row >= LONG_ROW,
    };
    match found.iter_mut().find(|g| g.round == round && g.cut == cut) {
        Some(g) => g.runs.push(run),
        None => found.push(Gathered {
            round,
            cut,
            runs: vec![run],
        }),
    }
}

/// The runs of one pattern that are about one height.
struct Group {
    round: Vec<Column>,
    cut: bool,
    /// Each layer's mean height, in millimetres.
    heights: Vec<f64>,
    pieces: Vec<usize>,
    runs: usize,
    lacking: usize,
    varied: usize,
    /// Whether some run of it is of a long row.
    long_row: bool,
}

/// The runs of each pattern by height: each joins the first group its layers are near, the longest
/// runs first.
fn by_height(found: Vec<Gathered>, pieces: &[Piece]) -> Vec<Group> {
    let mut out: Vec<Group> = Vec::new();
    for g in found {
        let from = out.len();
        let layers = g.round.first().map_or(0, Vec::len);
        let mut runs = g.runs;
        runs.sort_by_key(|r| std::cmp::Reverse(r.pieces.len()));
        for run in runs {
            let heights = layer_heights(&run.pieces, pieces, layers);
            let near = |group: &&mut Group| {
                group
                    .heights
                    .iter()
                    .zip(&heights)
                    .all(|(a, b)| (a - b).abs() <= KIND_HEIGHT_SLACK * a.max(*b))
            };
            match out[from..].iter_mut().find(near) {
                Some(group) => {
                    group.pieces.extend(run.pieces);
                    group.runs += 1;
                    group.lacking += run.lacking;
                    group.varied += run.varied;
                    group.long_row |= run.long_row;
                }
                None => out.push(Group {
                    round: g.round.clone(),
                    cut: g.cut,
                    heights,
                    pieces: run.pieces,
                    runs: 1,
                    lacking: run.lacking,
                    varied: run.varied,
                    long_row: run.long_row,
                }),
            }
        }
        for group in &mut out[from..] {
            group.heights = layer_heights(&group.pieces, pieces, layers);
        }
    }
    out
}

/// The mean height of each of the first `layers` layers of the pieces `members`, in millimetres.
fn layer_heights(members: &[usize], pieces: &[Piece], layers: usize) -> Vec<f64> {
    (0..layers)
        .map(|l| layer_height(members.iter().map(|&n| &pieces[n]), l).0)
        .collect()
}

/// The groups a player sees as one wall: the one the stage has the most of, whose settings are the
/// look's, and the others.
struct Folded {
    host: Group,
    /// The groups of the same pictures in the same order, at other heights.
    alike: Vec<Group>,
    /// The groups that have the host's columns in another order.
    broken: Vec<Group>,
}

impl Folded {
    fn pieces(&self) -> usize {
        self.all().map(|g| g.pieces.len()).sum()
    }

    fn all(&self) -> impl Iterator<Item = &Group> {
        std::iter::once(&self.host)
            .chain(&self.alike)
            .chain(&self.broken)
    }

    /// The kind of wall it is, measured by the host's pieces and counted by them all.
    fn kind(self, pieces: &[Piece]) -> WallKind {
        let of = |g: &Group| g.pieces.iter().map(|&n| &pieces[n]).collect::<Vec<_>>();
        let count = self.pieces();
        let share = |n: usize, of: usize| n * 100 / of.max(1);
        let host = &self.host;
        let mut kind = kind_of(host.round.clone(), host.cut, &of(host));
        kind.lacking = share(host.lacking, host.pieces.len());
        kind.varied = share(host.varied, host.pieces.len());
        kind.broken = share(self.broken.iter().map(|g| g.pieces.len()).sum(), count);
        for g in self
            .alike
            .iter()
            .filter(|g| share(g.pieces.len(), count) >= TOLD_FROM)
        {
            for (reach, &height) in kind.reach.iter_mut().zip(&g.heights) {
                let height = rounded(height).max(1);
                *reach = [reach[0].min(height), reach[1].max(height)];
            }
        }
        kind.pieces = count;
        kind.runs = self.all().map(|g| g.runs).sum();
        kind.length = self
            .all()
            .flat_map(of)
            .map(|p| p.length().round() as i64)
            .sum();
        kind
    }
}

/// Whether walls of the layers `a` and `b` high look the same height.
fn alike_height(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .all(|(a, b)| (a - b).abs() <= (ALIKE_HEIGHT_SLACK * a.max(*b)).max(ALIKE_HEIGHT_MM))
}

/// The groups that look the same made one, those with the most pieces first: a group joins the one of
/// its own pattern nearest in height among those alike, or the one whose order it has broken
/// (`BROKEN_SHARE`).
fn fold(mut groups: Vec<Group>) -> Vec<Folded> {
    groups.sort_by_key(|g| std::cmp::Reverse(g.pieces.len()));
    let mut out: Vec<Folded> = Vec::new();
    for g in groups {
        let near = |f: &Folded| f.host.cut == g.cut && alike_height(&f.host.heights, &g.heights);
        let apart = |f: &Folded| -> f64 {
            f.host
                .heights
                .iter()
                .zip(&g.heights)
                .map(|(a, b)| (a - b).abs())
                .sum()
        };
        let same = (0..out.len())
            .filter(|&k| out[k].host.round == g.round && near(&out[k]))
            .min_by(|&a, &b| apart(&out[a]).total_cmp(&apart(&out[b])));
        if let Some(k) = same {
            out[k].alike.push(g);
            continue;
        }
        let whole = (0..out.len()).find(|&k| {
            let host = &out[k].host;
            // Every picture one the host has in that layer, whichever stand over each other.
            let has = |c: &Column| {
                (0..c.len()).all(|l| host.round.iter().any(|h| h.get(l) == Some(&c[l])))
            };
            near(&out[k])
                && (g.pieces.len() as f64) < BROKEN_SHARE * host.pieces.len() as f64
                && (g.round.iter().all(has) || g.round.iter().all(|c| has(&column_back(c))))
        });
        match whole {
            Some(k) => out[k].broken.push(g),
            None => out.push(Folded {
                host: g,
                alike: Vec::new(),
                broken: Vec::new(),
            }),
        }
    }
    out
}

/// A pattern made whole from pieces some of which lack its upper layers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Whole {
    pub round: Vec<Column>,
    /// How many pieces lack a layer of it, and how many have another picture than it in one.
    pub lacking: usize,
    pub varied: usize,
}

/// The pattern of `period` columns of `columns` (whose lowest layers go round in it), each column's
/// layers those of its pieces with the most layers, each layer's picture the one most of them have;
/// none when some column has no piece with all of them.
pub fn whole_round(columns: &[Option<Column>], period: usize) -> Option<Whole> {
    let layers = columns.iter().flatten().map(Vec::len).max()?;
    let mut round: Vec<Column> = Vec::with_capacity(period);
    for phase in 0..period {
        let mine: Vec<&Column> = columns
            .iter()
            .skip(phase)
            .step_by(period)
            .flatten()
            .collect();
        let mut column = Vec::with_capacity(layers);
        for layer in 0..layers {
            let mut counts: Vec<((u16, u8), usize)> = Vec::new();
            for cell in mine.iter().filter_map(|c| c.get(layer)) {
                match counts.iter_mut().find(|(c, _)| c == cell) {
                    Some((_, n)) => *n += 1,
                    None => counts.push((*cell, 1)),
                }
            }
            // The most common, the first met of those as common.
            let best = counts.iter().rev().max_by_key(|(_, n)| *n)?.0;
            column.push(best);
        }
        round.push(column);
    }
    let mut lacking = 0;
    let mut varied = 0;
    for (k, column) in columns.iter().enumerate() {
        let want = &round[k % period];
        let have = column.as_deref().unwrap_or_default();
        if have.len() < layers {
            lacking += 1;
        }
        if have.iter().zip(want).any(|(a, b)| a != b) {
            varied += 1;
        }
    }
    Some(Whole {
        round,
        lacking,
        varied,
    })
}

/// The mean height of `layer` of the pieces that have it, and its spread.
fn layer_height<'a>(pieces: impl Iterator<Item = &'a Piece> + Clone, layer: usize) -> (f64, f64) {
    let heights: Vec<f64> = pieces
        .filter_map(|p| p.heights().get(layer).copied())
        .collect();
    mean_spread(heights.iter().copied())
}

/// The mean and the spread (standard deviation over the mean) of `values`.
fn mean_spread(values: impl Iterator<Item = f64> + Clone) -> (f64, f64) {
    let n = values.clone().count().max(1) as f64;
    let mean = values.clone().sum::<f64>() / n;
    let variance = values.map(|v| (v - mean).powi(2)).sum::<f64>() / n;
    (
        mean,
        if mean > 0.0 {
            variance.sqrt() / mean
        } else {
            0.0
        },
    )
}

fn rounded(mm: f64) -> i32 {
    ((mm / ROUNDING).round() * ROUNDING).round() as i32
}

/// The kind of the pieces `pieces` with the pattern `round`, its counts of runs and lengths and what
/// some of them have otherwise left to the caller.
fn kind_of(round: Vec<Column>, cut: bool, pieces: &[&Piece]) -> WallKind {
    let layers = round.first().map_or(0, Vec::len);
    let (length, _) = mean_spread(pieces.iter().map(|p| p.length()));
    let mut heights = Vec::with_capacity(layers);
    let mut height_spread: f64 = 0.0;
    for l in 0..layers {
        let (mean, spread) = layer_height(pieces.iter().copied(), l);
        heights.push(rounded(mean).max(1));
        height_spread = height_spread.max(spread);
    }
    let count = pieces.len().max(1);
    WallKind {
        round,
        reach: heights.iter().map(|&h| [h, h]).collect(),
        heights,
        spacing: rounded(length),
        pieces: pieces.len(),
        runs: 0,
        length: 0,
        solid: pieces.iter().filter(|p| p.solid).count() * 2 >= count,
        one_sided: pieces.iter().filter(|p| !p.two_sided).count() * 100 / count,
        height_spread,
        cut,
        lacking: 0,
        varied: 0,
        broken: 0,
        at: pieces.first().map_or([0.0; 3], |p| {
            let [x, z] = p.middle();
            [x, f64::from(p.ends[0][1]) / f64::from(UNIT), z]
        }),
    }
}

/// What a picture of the stage is, for a preset: the game's (with its record), or why a preset
/// cannot name it.
pub type PictureOf<'a> = &'a dyn Fn(u16) -> Result<Picture, String>;

/// Millimetres as metres to a tenth, a whole number without its ".0".
fn metres(mm: i64) -> String {
    let text = format!("{:.1}", mm as f64 / 1000.0);
    text.strip_suffix(".0").map(str::to_owned).unwrap_or(text)
}

/// The columns a wall line lays for a pattern: the pattern itself when it is one of `MOST_COLUMNS`
/// at most. Of a longer one, each different column in the order they come, the places left over given
/// to those that come most (with more different ones than places, the first of them).
fn columns_laid(round: &[Column]) -> Vec<Column> {
    if round.len() <= MOST_COLUMNS {
        return round.to_vec();
    }
    // Each different column, how often the pattern has it and how many places it is given.
    let mut shares: Vec<(&Column, usize, usize)> = Vec::new();
    for column in round {
        match shares.iter_mut().find(|(c, ..)| *c == column) {
            Some((_, times, _)) => *times += 1,
            None => shares.push((column, 1, 1)),
        }
    }
    shares.truncate(MOST_COLUMNS);
    for _ in shares.len()..MOST_COLUMNS {
        // The one furthest below its share; the first of equals.
        let most = (0..shares.len()).rev().max_by(|&a, &b| {
            let owed = |k: usize| shares[k].1 as f64 / shares[k].2 as f64;
            owed(a).total_cmp(&owed(b))
        });
        if let Some(k) = most {
            shares[k].2 += 1;
        }
    }
    shares
        .into_iter()
        .flat_map(|(column, _, places)| std::iter::repeat_n(column.clone(), places))
        .collect()
}

/// What tells a kind's name (as it is so far) from another's of the same stuff and height, said only
/// where it does.
type Telling<'a> = &'a dyn Fn(&WallKind, &str) -> String;

/// The names a list gives the kinds of a stage, one each: what the wall is of and how high ("Hedge
/// 1.9+0.6 m", "Fence 1.2 to 1.5 m"). Where two would have one name, the number of the game's
/// picture is said too, then the part of the picture, then the number of columns, then whether the
/// picture is turned or mirrored; kinds none of that tells apart are numbered. `picture_kind` says
/// a texture's kind.
pub fn names(kinds: &[WallKind], picture_kind: &dyn Fn(u16) -> Option<u32>) -> Vec<String> {
    let mut out: Vec<String> = kinds
        .iter()
        .map(|k| {
            let word = k
                .main_cell()
                .and_then(|(t, _)| picture_kind(t))
                .and_then(Stuff::of)
                .map_or(UNKNOWN, Stuff::word);
            format!("{word} {} m", k.heights_said())
        })
        .collect();
    let picture = |k: &WallKind, _: &str| {
        k.main_cell()
            .and_then(|(t, _)| picture_kind(t))
            .map(|kind| format!(", pic {}", kind / 16))
            .unwrap_or_default()
    };
    // A picture of the game holds up to sixteen parts, each a texture kind: "b" is the second.
    let part = |k: &WallKind, name: &str| {
        let Some(kind) = k.main_cell().and_then(|(t, _)| picture_kind(t)) else {
            return String::new();
        };
        let letter = char::from(b'a' + (kind % 16) as u8);
        if name.contains(", pic ") {
            letter.to_string()
        } else {
            format!(", pic {}{letter}", kind / 16)
        }
    };
    let columns = |k: &WallKind, _: &str| match k.round.len() {
        1 => String::new(),
        n => format!(" x{n}"),
    };
    let lies = |k: &WallKind, _: &str| match k.main_cell().map_or(0, |(_, order)| order) {
        0 => String::new(),
        o if o == flipped(0, FaceAxis::Side) => " mirrored".to_owned(),
        _ => " turned".to_owned(),
    };
    let telling: [Telling; 4] = [&picture, &part, &columns, &lies];
    for tell in telling {
        for group in namesakes(&out) {
            let said: Vec<String> = group.iter().map(|&n| tell(&kinds[n], &out[n])).collect();
            if said.windows(2).any(|w| w[0] != w[1]) {
                for (&n, more) in group.iter().zip(&said) {
                    out[n].push_str(more);
                }
            }
        }
    }
    for group in namesakes(&out) {
        for (nth, &n) in group.iter().enumerate().skip(1) {
            out[n].push_str(&format!(" #{}", nth + 1));
        }
    }
    out
}

/// The places of the names that are one, a group each.
fn namesakes(names: &[String]) -> Vec<Vec<usize>> {
    let mut groups: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (n, name) in names.iter().enumerate() {
        groups.entry(name).or_default().push(n);
    }
    groups.into_values().filter(|g| g.len() > 1).collect()
}

impl WallKind {
    /// The picture of its tallest layer in its first column: what the wall is mostly of.
    fn main_cell(&self) -> Option<(u16, u8)> {
        let tallest = (0..self.heights.len())
            .rev()
            .max_by_key(|&l| self.heights[l])?;
        self.round.first()?.get(tallest).copied()
    }

    /// How high it is, in metres: its layers ("1.9+0.6"), or from the lowest of its walls to the
    /// highest where they differ ("1.2 to 1.5").
    fn heights_said(&self) -> String {
        let sum = |end: usize| metres(self.reach.iter().map(|r| i64::from(r[end])).sum());
        let (low, high) = (sum(0), sum(1));
        if low == high {
            let layers: Vec<String> = self.heights.iter().map(|&h| metres(h.into())).collect();
            layers.join("+")
        } else {
            format!("{low} to {high}")
        }
    }

    /// The kind as a preset called `name`, and how near it comes; the reason when a wall line cannot
    /// lay it.
    pub fn preset(&self, name: &str, picture_of: PictureOf) -> (Option<Preset>, Fit) {
        let no = |why: String| (None, Fit::No(why));
        if self.cut {
            return no(format!("its stacks have more than {LAYERS} layers"));
        }
        let total: i64 = self.heights.iter().map(|&h| i64::from(h)).sum();
        if total >= i64::from(MOST_HEIGHT) {
            return no(format!(
                "it is {:.1} m high, a wall line less than {:.0} m",
                total as f64 / 1000.0,
                f64::from(MOST_HEIGHT) / 1000.0
            ));
        }
        let round = columns_laid(&self.round);
        let mut layers = Vec::with_capacity(self.heights.len());
        for (l, &height) in self.heights.iter().enumerate() {
            let mut columns = Vec::with_capacity(round.len());
            for column in &round {
                let (texture, order) = column[l];
                match picture_of(texture) {
                    Ok(picture) => columns.push(picture.with_order(order)),
                    Err(why) => return no(why),
                }
            }
            layers.push(Layer { height, columns });
        }
        let mut near = Vec::new();
        if self.round.len() > MOST_COLUMNS {
            near.push(format!(
                "its pattern is {} columns long, a wall line's {MOST_COLUMNS} at most: laid with the pictures in about their shares",
                self.round.len()
            ));
        }
        if self.reach.iter().any(|[low, high]| low != high) {
            near.push(format!(
                "it stands {} m high, laid {} m",
                self.heights_said(),
                metres(total)
            ));
        }
        let spacing = self.spacing.clamp(LEAST_SPACING, MOST_SPACING);
        if spacing != self.spacing {
            near.push(format!(
                "its pieces are {:.2} m long, posts are laid {:.2} m apart",
                f64::from(self.spacing) / 1000.0,
                f64::from(spacing) / 1000.0
            ));
        }
        if self.height_spread > SPREAD_SLACK {
            near.push(format!(
                "its height changes along it (by {:.0}%), laid at the mean",
                self.height_spread * 100.0
            ));
        }
        if self.lacking >= TOLD_FROM {
            near.push(format!(
                "the game leaves its upper layers off {}% of its pieces, laid on every piece",
                self.lacking
            ));
        }
        if self.varied >= TOLD_FROM {
            near.push(format!(
                "{}% of its pieces have other pictures (the game mixes a few), the most common laid",
                self.varied
            ));
        }
        if self.broken >= TOLD_FROM {
            near.push(format!(
                "{}% of its pieces have the columns in another order",
                self.broken
            ));
        }
        // The game's walls are one face towards the road: a kind most of whose pieces are is laid
        // so, and the pieces drawn from both sides (back to back, or marked two-sided) are told.
        let one_sided = self.one_sided * 2 > 100;
        if one_sided && 100 - self.one_sided >= TOLD_FROM {
            near.push(format!(
                "{}% of it is drawn from both sides, laid drawn from one",
                100 - self.one_sided
            ));
        } else if !one_sided && self.one_sided >= TOLD_FROM {
            near.push(format!(
                "{}% of it is drawn from one side only, laid drawn from both",
                self.one_sided
            ));
        }
        let preset = Preset {
            name: name.to_owned(),
            make: Make::of(0, Stands::Centred, layers.len()),
            spacing,
            thickness: 0,
            stands: Stands::Centred,
            solid: self.solid,
            one_sided,
            top: None,
            layers,
            board: None,
        };
        if let Err(why) = preset.check() {
            return no(why.0);
        }
        let fit = if near.is_empty() {
            Fit::Exact
        } else {
            Fit::Near(near)
        };
        (Some(preset), fit)
    }
}

/// A preset's name: the stage's name, cut to the room `words` leave, then the words, and ` n`
/// after for the n-th of one name.
pub fn fit_name(stage: &str, words: &str, n: usize) -> String {
    let after = if n > 1 {
        format!(" {n}")
    } else {
        String::new()
    };
    // What tells the names apart stays whole, whatever the words are.
    let words: String = words
        .chars()
        .take(MOST_NAME - ": ".len() - after.len())
        .collect();
    let tail = format!(": {words}{after}");
    let room = MOST_NAME.saturating_sub(tail.chars().count());
    let stage: String = stage.chars().take(room).collect();
    let whole = format!("{}{tail}", stage.trim_end());
    whole
        .chars()
        .take(MOST_NAME)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// A kind of wall of one of the game's stages as the list keeps it: the words it is named by (one
/// name in the stage), how much of the stage it is, how near its preset comes, and the preset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub words: String,
    pub pieces: usize,
    pub runs: usize,
    pub fit: Fit,
    /// The preset (named by `words`); none when `fit` says why there is none.
    pub preset: Option<Preset>,
}

/// The walls of one of the game's stages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageEntry {
    pub course: u32,
    pub walls: Vec<Entry>,
    /// The pieces of walls near the road whose look is not listed.
    pub loose: usize,
}

impl StageEntry {
    /// The stage's walls as the list keeps them, each kind's pictures named by `picture_of`.
    pub fn of(course: u32, found: &StageWalls, picture_of: PictureOf) -> Self {
        let names = names(&found.kinds, &|t| picture_of(t).ok().and_then(|p| p.kind()));
        let walls = found
            .kinds
            .iter()
            .zip(names)
            .map(|(kind, words)| {
                let (preset, fit) = kind.preset(&words, picture_of);
                Entry {
                    words,
                    pieces: kind.pieces,
                    runs: kind.runs,
                    fit,
                    preset,
                }
            })
            .collect();
        Self {
            course,
            walls,
            loose: found.loose(),
        }
    }

    /// How many of its kinds a preset lays as they are, near, and not at all.
    pub fn counts(&self) -> [usize; 3] {
        let mut out = [0; 3];
        for e in &self.walls {
            out[match e.fit {
                Fit::Exact => 0,
                Fit::Near(_) => 1,
                Fit::No(_) => 2,
            }] += 1;
        }
        out
    }
}

/// The cache file's format.
pub const FORMAT: u32 = 3;
/// The most bytes the cache file may be, and walls it may hold.
pub const MOST_BYTES: usize = 1 << 21;
pub const MOST_WALLS: usize = 4096;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CacheText {
    format: u32,
    /// What the game's files were when the walls were read from them (`install_key`).
    install: String,
    #[serde(default)]
    stage: Vec<StageText>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StageText {
    course: u32,
    loose: usize,
    #[serde(default)]
    wall: Vec<EntryText>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct EntryText {
    words: String,
    pieces: usize,
    runs: usize,
    fit: Fit,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    preset: Option<super::wall_preset::PresetText>,
}

/// The cache file's text: the stages' walls read from the files whose key is `install`.
pub fn cache_text(install: u64, stages: &[StageEntry]) -> Result<String, EditError> {
    let text = CacheText {
        format: FORMAT,
        install: format!("{install:016x}"),
        stage: stages
            .iter()
            .map(|s| StageText {
                course: s.course,
                loose: s.loose,
                wall: s
                    .walls
                    .iter()
                    .map(|e| EntryText {
                        words: e.words.clone(),
                        pieces: e.pieces,
                        runs: e.runs,
                        fit: e.fit.clone(),
                        preset: e.preset.as_ref().map(super::wall_preset::preset_text),
                    })
                    .collect(),
            })
            .collect(),
    };
    let body = toml::to_string(&text)
        .map_err(|e| EditError::new(format!("the walls cannot be written as text: {e}")))?;
    Ok(format!(
        "# The wall presets the stage editor read from the game's stages (made again when the \
         game's files change; deleting it is harmless).\n{body}"
    ))
}

/// The stages' walls a cache file's text keeps, when they were read from the files whose key is
/// `install`; none when the files have changed since or the file is of another format. Refused when
/// the text is not one this program writes.
pub fn read_cache(text: &str, install: u64) -> Result<Option<Vec<StageEntry>>, EditError> {
    if text.len() > MOST_BYTES {
        return Err(EditError::new("the walls' cache file is too large"));
    }
    let file: CacheText = toml::from_str(text).map_err(|e| {
        EditError::new(format!(
            "the walls' cache file: {}",
            crate::mods::toml_error::located(&e, text)
        ))
    })?;
    if file.format != FORMAT || file.install != format!("{install:016x}") {
        return Ok(None);
    }
    if file.stage.iter().map(|s| s.wall.len()).sum::<usize>() > MOST_WALLS {
        return Err(EditError::new(format!(
            "the walls' cache file has more than {MOST_WALLS} walls"
        )));
    }
    let mut out = Vec::with_capacity(file.stage.len());
    for stage in file.stage {
        let mut walls = Vec::with_capacity(stage.wall.len());
        for e in stage.wall {
            let preset = e.preset.map(super::wall_preset::read_preset).transpose()?;
            if preset.is_some() == matches!(e.fit, Fit::No(_)) {
                return Err(EditError::new(format!(
                    "the walls' cache file: \"{}\" of stage {} has a preset and no fit, or the other way",
                    e.words, stage.course
                )));
            }
            walls.push(Entry {
                words: e.words,
                pieces: e.pieces,
                runs: e.runs,
                fit: e.fit,
                preset,
            });
        }
        out.push(StageEntry {
            course: stage.course,
            walls,
            loose: stage.loose,
        });
    }
    Ok(Some(out))
}

#[cfg(test)]
mod tests;
