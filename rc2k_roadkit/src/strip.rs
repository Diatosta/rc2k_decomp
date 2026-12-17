//! A stage's own ground beside its route, row by row: the faces across the road of a clean stretch
//! near one of the route's ends, each with its place across, what it is (by the game's record of
//! its picture's surfaces) and its style. A road laid on from the stage takes each of its faces'
//! styles from the stage's face at the same place across, in the stage's own order along the road,
//! so that nothing about the stage's look is guessed.

use super::course::{
    CourseImage, FACE, UNIT, dword, is_geometry, is_ground, set_second_opacity, switches,
};
use super::profile::{
    End, Nearby, RoutePoint, Style, TWO_SIDED, corner_pattern, distances, pattern_place, plan,
    route, steepness,
};
use std::collections::BTreeMap;

/// How far, in metres, a face of a stage's row may begin before the road's edge strip's far
/// side, or end beyond the level ground's, and still be the face of the level ground beyond
/// the strip (`Strip::has_verge_face`).
const VERGE_FACE_OFF: f64 = 1.0;
/// How far beyond the road's edge, in metres, the face beside the road is looked for in the
/// end's last row (`Strip::end_edge`).
const END_EDGE_IN: f64 = 0.5;
/// How much wider or narrower than the rows' usual one, in metres, the face beside the road in
/// the end's last row may be for the road's edge strip to begin as it (`Strip::end_edge`).
const END_EDGE_OFF: f64 = 1.5;
/// The metres of route one row of a strip covers (a built road's rows are as long).
pub const ROW: f64 = 8.0;
/// How far beside the route the strip's faces lie, in metres.
const REACH: f64 = 60.0;
/// How far in from the route's end the clean stretch is looked for, in metres.
const SEARCH: f64 = 2100.0;
/// The fewest and the most rows of a stretch.
const LEAST_ROWS: usize = 12;
const MOST_ROWS: usize = 48;
/// The fewest rows a stretch that goes round without a seam has.
const LEAST_LOOP: usize = 8;
/// The share of the faces under the route that a surface has for it to be one of the road's.
const ROAD_SURFACE_SHARE: f64 = 0.15;
/// How much wider or narrower than the stage's usual road a row's road may be, as factors.
const ROAD_WIDTH: (f64, f64) = (0.6, 1.6);
/// Beyond the road's edge by this many metres, a clean row has no road surface.
const BESIDE: f64 = 1.5;
/// How far out each side a clean row has ground, in metres.
const LEAST_GROUND: f64 = 3.0;
/// The most the route may turn along one row of a clean stretch, as the sine of the turn (4, 8
/// and 16 degrees), tried in turn until a stretch is found; the last accepts any bend.
const BENDS: [f64; 4] = [0.0698, 0.1392, 0.2756, f64::MAX];
/// What a turn of a quarter or more counts as among `BENDS`.
const SHARP: f64 = 2.0;
/// The share of the faces well beside the road that have a road surface from which the surfaces
/// do not tell the land from the road (a stage all of snow).
const LAND_TELLS_SHARE: f64 = 0.3;
/// A face the car does not drive on lies flat enough to be land from this share of its normal's
/// length that is height.
const LYING: f64 = 0.5;
/// The share of a face of the land that the stage's face there must cover for its picture to be
/// taken.
const STRIP_COVERS: f64 = 0.5;
/// Where a face holds the lights of its four corners.
const CORNER_LIGHTS: std::ops::Range<usize> = 0x14..0x18;
/// How far under the road's edge strip a face of the rim's picture reaches at least for the
/// strip to show it, and how far past the land's face it may end, in metres.
const RIM_UNDER: f64 = 0.1;
/// How far before a stage's wall a face of its land begins at least to be land before the wall,
/// in metres (a face that begins at the wall's foot lies behind it).
const BEFORE_WALL: f64 = 0.5;
/// How far beyond the road's edge land begins that takes no picture of the road's rim, in metres.
const RIM_CLEAR: f64 = 0.5;
/// A face's look (its picture and the one laid over it) that fewer than this share of a strip's
/// rows have at a place across is a one-off there (a puddle, a patch, a lone tile of another
/// verge): replayed all along a road it would be a pattern of them.
const ONE_OFF_SHARE: f64 = 0.15;
/// The fault of a row that holds a picture few of the stage's rows near the end have on or near
/// the road (a field beside it for a few rows, a patch): replayed all along a road it would be a
/// pattern of them. Rows with it are taken only where the stage gives no stretch without.
const RARE_PICTURE: &str = "a picture few rows have";
/// The share of the rows looked at that hold a picture, under which it is rare, and how far
/// beyond the road's usual edge the pictures are counted, in metres.
const RARE_SHARE: f64 = 0.2;
const RARE_REACH: f64 = 12.0;
/// The fault of a row whose ground ends at its road's edges.
const NO_GROUND: &str = "no ground beside the road";
/// Where a face holds the picture laid over its own (none: 0).
const SECOND_PICTURE: usize = 0x21;
/// How far from a face's edge a place across may lie to still take the face, in metres.
const NEAR_CELL: f64 = 2.0;
/// A face stands (a wall's, a fence's) up to this share of its normal's length that is height:
/// the stages' walls, fences and hedges stand upright or lean a little (a hedge on a bank). A
/// steeper slope than the land lies at (`LYING`) that leans more is a hillside or a cliff, the
/// land itself: stood up as a wall it was a sheet of grass against the sky.
const STANDING: f64 = 0.25;
/// The least a standing face rises and the least it runs along the route (a tree's picture stood
/// before a wall is narrower), in metres.
const STANDING_LEAST: (f64, f64) = (0.8, 6.0);
/// The least a standing face runs along the route to be a wall's where it goes on from a wall's
/// face (`WALL_TOUCH`), in metres, and how near an end of its foot lies to an end of that face's.
const SHORT_WALL: f64 = 2.0;
const WALL_TOUCH: f64 = 0.5;
/// How far beside the route a row's walls are looked for, in metres.
const WALL_REACH: f64 = 30.0;
/// How far beside the route the walls beside the end's last row are looked for (`end_walls`):
/// a wood a stage ends in may stand well back from its road, and it goes on into the join.
const END_WALL_REACH: f64 = 60.0;
/// Faces within this many metres of the nearest one's distance are of one wall's stack.
const STACK_BAND: f64 = 1.5;
/// The share of its own height a face of a stack may begin under the top of the face below it,
/// and the metres it may begin over it.
const STACK_LAP: (f64, f64) = (0.3, 1.5);
/// The most faces of a stack and the most walls one behind another that a row keeps per side.
/// A wall is the side's usual one within this many metres, or this share, of the distance most
/// rows have it at, and no more than this many times taller or lower than most.
const USUAL_PLACE: (f64, f64) = (3.0, 0.35);
const USUAL_HEIGHT: f64 = 1.5;
/// The most a wall's distance from the route changes from one row to the next, in metres.
const WALL_TURN: f64 = 1.5;
/// A wall runs along the road: its foot moves no more across the route than this share of what
/// it runs along it.
const ALONG_ROAD: f64 = 0.5;
/// How far from a wall's top, in metres, a lying face's height may be to be the wall's cap.
const CAP_OFF: f64 = 1.0;
pub const MOST_TIERS: usize = 6;
pub const MOST_STACKS: usize = 2;

/// The surfaces of a stage's pictures: for each entry of its texture table the four surface kinds
/// of the picture's quarters, as the game's records give them (none for an entry with no record).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Surfaces(Vec<Option<[u8; 4]>>);

impl Surfaces {
    /// The surfaces by table entry.
    pub fn new(by_entry: Vec<Option<[u8; 4]>>) -> Self {
        Self(by_entry)
    }

    fn of(&self, face: &[u8; FACE]) -> Option<[u8; 4]> {
        self.of_entry(face[1])
    }

    /// The surfaces of the quarters of the picture of table entry `entry`, where known.
    pub fn of_entry(&self, entry: u8) -> Option<[u8; 4]> {
        self.0.get(usize::from(entry)).copied().flatten()
    }
}

/// What a ground face is, by its picture's surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    /// Every quarter of the picture has one of the road's surfaces.
    Road,
    /// Some quarters have: the road's edge.
    Edge,
    /// None has: land.
    Land,
}

/// How far behind a see-through wall the dense layer given it stands, in metres
/// (`Strip::back_see_through`).
const LAYER_BEHIND: f64 = 6.0;

/// A face of a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    /// The metres left of the route (negative to its right) the face lies between.
    pub across: (f64, f64),
    pub ground: Ground,
    /// Whether the car drives on the face (land beyond a stage's walls is often not driven on).
    pub driven: bool,
    pub style: Style,
}

/// One face of a wall's stack: how tall it stands and its style.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tier {
    pub height: f64,
    pub style: Style,
}

/// A wall as it stands beside one row: its faces one over another, from its foot up.
#[derive(Clone, Debug, PartialEq)]
pub struct Stack {
    /// Its foot's metres from the route.
    pub distance: f64,
    pub tiers: Vec<Tier>,
    /// The face that lies from this wall's top to the top of the wall behind it, where the
    /// stage has one (a hedge's top between its two sides).
    pub cap: Option<Style>,
}

impl Stack {
    /// How tall the whole stack stands.
    pub fn height(&self) -> f64 {
        self.tiers.iter().map(|t| t.height).sum()
    }

    /// Whether `other` is the same wall going on: as many faces from the foot up, each about
    /// as tall (the pictures may be others: a wall's cycle of them).
    pub fn goes_on_as(&self, other: &Self) -> bool {
        self.tiers.len() == other.tiers.len()
            && (self.tiers.iter().zip(&other.tiers)).all(|(a, b)| {
                a.height <= b.height * USUAL_HEIGHT && b.height <= a.height * USUAL_HEIGHT
            })
    }
}

/// A face that stands beside a row.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Standing {
    left: bool,
    /// Its foot's metres from the route, its lowest and its highest point's height.
    distance: f64,
    lowest: f64,
    highest: f64,
    /// Whether it is drawn from one side only and shows its back to the route.
    back: bool,
    style: Style,
}

/// A standing face shorter than a wall's faces are: its row and whether it stands within
/// `WALL_REACH`, what it is, and the places of its foot's two ends.
struct Short {
    key: (i64, bool),
    stood: Standing,
    ends: [(f64, f64); 2],
}

/// A face that lies beside a row, not driven on and not the land's (a hedge's top).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Lying {
    left: bool,
    /// The metres from the route its near and its far edge lie at, and its height.
    across: (f64, f64),
    height: f64,
    style: Style,
}

/// Whether an upright face shows its back to the route: the face's corners, two above and two
/// below them, as metres along the route, left of it and up. A face drawn from one side only
/// that does (the back of a wood's wall, seen from the land behind) is not seen from the road.
fn turned_away(along: [f64; 4], lefts: [f64; 4], heights: [f64; 4]) -> bool {
    // The corners in order round the face, and the share of its normal that points left.
    const ROUND: [usize; 4] = [0, 1, 3, 2];
    let leftward: f64 = (0..4)
        .map(|k| {
            let (a, b) = (ROUND[k], ROUND[(k + 1) % 4]);
            (heights[a] - heights[b]) * (along[a] + along[b])
        })
        .sum();
    // As the game winds its faces, one is seen from the side this normal points away from.
    leftward * lefts.iter().sum::<f64>() < 0.0
}

/// How nearly a face's foot and top are as high as another's for the two to be one wall's
/// front and back, in metres.
const BACK_TO_BACK: f64 = 0.5;

/// The walls of one side among `standing`, the nearest the route first: the faces about as far
/// from the route as the nearest are one wall, stacked from the lowest up (a face that stands in
/// another's height is not of the stack: one wall drawn twice), then the next behind it. A face
/// of `lying` that lies from the first wall's top to the second's is the first's cap.
fn stacks(standing: &[Standing], lying: &[Lying], left: bool) -> Vec<Stack> {
    let mut faces: Vec<&Standing> = standing.iter().filter(|s| s.left == left).collect();
    faces.sort_by(|a, b| a.distance.total_cmp(&b.distance));
    let mut out: Vec<Stack> = Vec::new();
    let mut first_top = f64::MIN;
    while let Some(nearest) = faces.first().map(|s| s.distance) {
        let (mut here, rest): (Vec<&Standing>, Vec<&Standing>) = faces
            .into_iter()
            .partition(|s| s.distance <= nearest + STACK_BAND);
        faces = rest;
        // Of a wall's two faces back to back, the one seen from the road is the wall.
        let fronts: Vec<(f64, f64)> = (here.iter())
            .filter(|s| !s.back)
            .map(|s| (s.lowest, s.highest))
            .collect();
        here.retain(|s| {
            !s.back
                || !fronts.iter().any(|&(lowest, highest)| {
                    (lowest - s.lowest).abs() <= BACK_TO_BACK
                        && (highest - s.highest).abs() <= BACK_TO_BACK
                })
        });
        here.sort_by(|a, b| a.lowest.total_cmp(&b.lowest));
        let mut tiers: Vec<Tier> = Vec::new();
        let mut top = f64::MIN;
        for s in here {
            let height = s.highest - s.lowest;
            let stacked = s.lowest >= top - STACK_LAP.0 * height && s.lowest <= top + STACK_LAP.1;
            if (tiers.is_empty() || stacked) && tiers.len() < MOST_TIERS {
                top = s.highest;
                tiers.push(Tier {
                    height,
                    style: s.style,
                });
            }
        }
        if out.is_empty() {
            first_top = top;
        }
        out.push(Stack {
            distance: nearest,
            tiers,
            cap: None,
        });
        if out.len() == MOST_STACKS {
            break;
        }
    }
    if let [wall, behind] = &mut out[..] {
        wall.cap = lying
            .iter()
            .find(|l| {
                l.left == left
                    && (l.across.0 - wall.distance).abs() <= STACK_BAND
                    && (l.across.1 - behind.distance).abs() <= STACK_BAND
                    && (l.height - first_top).abs() <= CAP_OFF
            })
            .map(|l| l.style);
    }
    out
}

/// A wall as tall as a usual one is that wall where it stands within this many times the usual
/// distance of it (and its share of it).
const WANDERS: f64 = 2.0;
/// The most rows a wall's cycle of pictures is looked for over.
const MOST_CYCLE: usize = 8;

/// How many rows a wall's pictures take to come round: the fewest rows (two at the least,
/// `MOST_CYCLE` at the most) such that every two rows of `pictures` that many rows, or a
/// multiple of them, apart hold the same pictures, where the rows that hold any (a row where
/// the wall was not seen holds none) do not all hold the same. None: one picture all along, or
/// no order that comes round.
fn cycle_of(pictures: &[Option<Vec<u8>>]) -> Option<usize> {
    let seen: Vec<(usize, &Vec<u8>)> = (pictures.iter().enumerate())
        .filter_map(|(k, p)| Some((k, p.as_ref()?)))
        .collect();
    if seen.windows(2).all(|pair| pair[0].1 == pair[1].1) {
        return None;
    }
    (2..=MOST_CYCLE).find(|&cycle| {
        (seen.iter().enumerate()).all(|(at, (j, a))| {
            (seen[at + 1..].iter()).all(|(k, b)| (k - j) % cycle != 0 || a == b)
        })
    })
}

/// The walls of each row of a side made alike: a side has as many walls one behind another as
/// most of its rows have (none: the side is open), each about as far from the route and as tall
/// as it usually is there. A row keeps each of its own walls that is such a one; for one it has
/// not (a gate, a face longer than a row, a hedge that runs off between two fields, a clump of
/// trees, a wall with fewer or more faces one over another than most rows' has: a tree wall
/// whose crowns were not seen) it takes the wall of the nearest row that has it, at the same
/// place of the wall's cycle of pictures where it has one.
fn walls_alike(rows: Vec<Vec<Stack>>) -> Vec<Vec<Stack>> {
    let n = rows.len();
    let count = (0..=MOST_STACKS)
        .max_by_key(|&count| (rows.iter().filter(|r| r.len() == count).count(), count))
        .unwrap_or(0);
    let middle = |of: &dyn Fn(&Stack) -> f64, k: usize| {
        let mut values: Vec<f64> = (rows.iter().filter(|r| r.len() == count))
            .map(|r| of(&r[k]))
            .collect();
        values.sort_by(f64::total_cmp);
        values[values.len() / 2]
    };
    // How many faces one over another wall `k` has beside most rows.
    let faces = |k: usize| {
        (1..=MOST_TIERS)
            .max_by_key(|&tiers| {
                let rows = rows.iter().filter(|r| r.len() == count);
                (rows.filter(|r| r[k].tiers.len() == tiers).count(), tiers)
            })
            .unwrap_or(1)
    };
    let usual: Vec<(f64, f64, usize)> = (0..count)
        .map(|k| {
            (
                middle(&|s| s.distance, k),
                middle(&Stack::height, k),
                faces(k),
            )
        })
        .collect();
    // Each row's own wall for each of the usual ones: the first of its walls that stands about
    // where that one usually does, about as tall and of as many faces; else one as tall and of
    // as many faces that stands nearer or farther (a line of trees that wanders from the road),
    // moved to the nearest place the usual one stands at.
    let reach = |distance: f64| USUAL_PLACE.0.max(USUAL_PLACE.1 * distance);
    let as_tall = |stack: &Stack, &(_, height, faces): &(f64, f64, usize)| {
        stack.height() <= height * USUAL_HEIGHT
            && stack.height() >= height / USUAL_HEIGHT
            && stack.tiers.len() == faces
    };
    let own: Vec<Vec<Option<Stack>>> = (usual.iter())
        .map(|wall| {
            let distance = wall.0;
            let near = |stack: &&Stack| (stack.distance - distance).abs() <= reach(distance);
            let wandered = |stack: &&Stack| {
                stack.distance >= distance / WANDERS && stack.distance <= distance * WANDERS
            };
            (rows.iter())
                .map(|row| {
                    let mut like = row.iter().filter(|stack| as_tall(stack, wall));
                    let found = like.clone().find(near).or_else(|| like.find(wandered))?;
                    let mut stack = found.clone();
                    stack.distance = (stack.distance)
                        .clamp(distance - reach(distance), distance + reach(distance));
                    Some(stack)
                })
                .collect()
        })
        .collect();
    // A row that has not the wall takes it from a row that has, and from one at the same place
    // of the wall's cycle of pictures where the rows that have it show one (`cycle_of`): a hedge
    // drawn in two pictures by turns goes on in both, not in the nearest row's alone.
    let filled: Vec<Vec<Option<Stack>>> = (own.iter())
        .map(|seen| {
            let pictures: Vec<Option<Vec<u8>>> = (seen.iter())
                .map(|stack| {
                    Some(
                        stack
                            .as_ref()?
                            .tiers
                            .iter()
                            .map(|t| t.style.texture)
                            .collect(),
                    )
                })
                .collect();
            let cycle = cycle_of(&pictures);
            (0..n)
                .map(|k| {
                    if let Some(stack) = &seen[k] {
                        return Some(stack.clone());
                    }
                    // The rows go round: the nearest counts the way round too.
                    let apart = |j: &usize| ((j + n - k) % n).min((k + n - j) % n);
                    let in_step = |j: &usize| cycle.is_some_and(|c| j.abs_diff(k) % c == 0);
                    (0..n)
                        .filter(|&j| seen[j].is_some())
                        .min_by_key(|j| (!in_step(j), apart(j), *j))
                        .and_then(|j| seen[j].clone())
                })
                .collect()
        })
        .collect();
    let mut alike: Vec<Vec<Stack>> = (0..n)
        .map(|k| {
            (filled.iter())
                .map(|wall| wall[k].clone())
                .collect::<Option<Vec<Stack>>>()
                .unwrap_or_default()
        })
        .collect();
    // A wall's place changes little from one row to the next (where a row took another's wall,
    // a line of trees wanders, or the rows go round, it would jump): each of a row's walls stands
    // within `WALL_TURN` of the same wall of the row before, twice round so that the first row
    // meets the last.
    for wall in 0..count {
        for k in 0..2 * n {
            let before = alike[(k + n - 1) % n].get(wall).map(|s| s.distance);
            let (Some(before), Some(stack)) = (before, alike[k % n].get_mut(wall)) else {
                break;
            };
            stack.distance = (stack.distance).clamp(before - WALL_TURN, before + WALL_TURN);
        }
    }
    // The wall behind never stands before the one in front of it.
    for row in &mut alike {
        for wall in 1..row.len() {
            row[wall].distance = row[wall].distance.max(row[wall - 1].distance);
        }
    }
    // A wall that has its cap beside most rows has it beside all: a row whose cap was not seen
    // (a face longer than a row) takes the nearest row's.
    let capped: Vec<(usize, Style)> = (alike.iter().enumerate())
        .filter_map(|(k, row)| Some((k, row.first()?.cap?)))
        .collect();
    if capped.len() * 2 >= n {
        for (k, row) in alike.iter_mut().enumerate() {
            let apart = |j: usize| ((j + n - k) % n).min((k + n - j) % n);
            if let Some(wall) = row.first_mut().filter(|wall| wall.cap.is_none()) {
                wall.cap = (capped.iter())
                    .min_by_key(|(j, _)| (apart(*j), *j))
                    .map(|&(_, style)| style);
            }
        }
    } else {
        for wall in alike.iter_mut().filter_map(|row| row.first_mut()) {
            wall.cap = None;
        }
    }
    // A wall's faces are lit as most faces of their picture are along the side: one under a
    // lamp or in a tree's shade, replayed, would be a pattern of bright or dark faces.
    let mut by_picture: BTreeMap<u8, Vec<Style>> = BTreeMap::new();
    for tier in alike.iter().flatten().flat_map(|stack| &stack.tiers) {
        by_picture
            .entry(tier.style.texture)
            .or_default()
            .push(tier.style);
    }
    for styles in by_picture.values_mut() {
        styles.sort_by_key(|style| style.light);
    }
    for tier in (alike.iter_mut().flatten()).flat_map(|stack| &mut stack.tiers) {
        let styles = &by_picture[&tier.style.texture];
        tier.style = styles[styles.len() / 2];
    }
    alike
}

/// The rows of a stage's clean stretch, in the order they are driven.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Strip {
    rows: Vec<Vec<Cell>>,
    /// The walls beside each row, on the left and on the right (`walls`): none where the strip
    /// has none measured or the side is open.
    walls: [Vec<Vec<Stack>>; 2],
    /// The walls beside the row nearest the route's end, as that row has them, on the left and
    /// on the right (`end_walls`).
    at_end: [Vec<Stack>; 2],
    /// How high over the route each of `at_end`'s walls has its foot, in metres.
    end_feet: [Vec<f64>; 2],
    /// The ground of the row nearest the route's end, as that row has it (`end_style`).
    end_row: Vec<Cell>,
    /// Whether the pictures' surfaces tell the land from the road.
    land_tells: bool,
    /// How many of the stage's rows looked at, in the stretch or not, hold each look of the
    /// stretch's (a picture and the one laid over it): what the stage's ground usually looks
    /// like. A look is named by a face that has it: its row and its place in the row.
    held: Vec<(usize, usize, usize)>,
    /// Whether the rows go round with no seam (the row after the last is like the first).
    pub seamless: bool,
    /// How many metres from the route's end the stretch begins.
    pub from_end: f64,
    /// How many of the rows looked at had each fault (`Rows::fault`; a bend is none).
    pub faults: BTreeMap<&'static str, usize>,
}

impl Strip {
    /// How many rows the strip has (none: the stage gave no clean stretch).
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// A strip of the given rows (the first the nearest the stage's start), whose surfaces tell
    /// its land from its road.
    pub fn of_rows(rows: Vec<Vec<Cell>>) -> Self {
        Self {
            rows,
            land_tells: true,
            seamless: true,
            ..Self::default()
        }
    }

    /// The strip in words, for the report.
    pub fn describe(&self) -> String {
        if self.rows.is_empty() {
            let faults: Vec<String> = self
                .faults
                .iter()
                .map(|(fault, rows)| format!("{rows} rows with {fault}"))
                .collect();
            return format!("no strip of its own ground ({})", faults.join("; "));
        }
        let stacks = |stacks: Option<&Vec<Stack>>| match stacks {
            Some(first) if !first.is_empty() => {
                let heights: Vec<String> = first
                    .iter()
                    .map(|s| {
                        let cap = if s.cap.is_some() { " with a top" } else { "" };
                        format!("{:.1} m at {:.1} m{cap}", s.height(), s.distance)
                    })
                    .collect();
                heights.join(" and ")
            }
            _ => "none".to_string(),
        };
        let walls = |side: usize| stacks(self.walls[side].first());
        let at_end = |side: usize| stacks(Some(&self.at_end[side]));
        format!(
            "its own ground in {} rows from {:.0} m in{}; its walls there, left {}, right {}; beside its last row, left {}, right {}",
            self.rows.len(),
            self.from_end,
            if self.seamless {
                ", going round with no seam"
            } else {
                ""
            },
            walls(0),
            walls(1),
            at_end(0),
            at_end(1)
        )
    }

    /// Every style of the strip.
    pub fn styles_mut(&mut self) -> impl Iterator<Item = &mut Style> {
        let beside = self.walls.iter_mut().flatten().flatten();
        let walls = beside
            .chain(self.at_end.iter_mut().flatten())
            .flat_map(|stack| {
                (stack.tiers.iter_mut().map(|t| &mut t.style)).chain(stack.cap.as_mut())
            });
        self.rows
            .iter_mut()
            .flatten()
            .chain(self.end_row.iter_mut())
            .map(|c| &mut c.style)
            .chain(walls)
    }

    /// The stage's walls beside row `row` (the rows go round) on a side, the nearest the route
    /// first: none where the stage's side is open or no walls were measured.
    pub fn walls(&self, row: usize, left: bool) -> &[Stack] {
        let side = &self.walls[usize::from(!left)];
        if side.is_empty() {
            return &[];
        }
        &side[row % side.len()]
    }

    /// The walls the stage has beside the last row of its route at the end the strip was
    /// measured for, the nearest the road first: what its walls end as at a join, which the
    /// strip's own rows (taken from where the road is usual) may not have.
    pub fn end_walls(&self, left: bool) -> &[Stack] {
        &self.at_end[usize::from(!left)]
    }

    /// How high over the route's own height there each of `end_walls` has its foot, in metres:
    /// a wall on a bank stands above the road.
    pub fn end_wall_feet(&self, left: bool) -> &[f64] {
        &self.end_feet[usize::from(!left)]
    }

    /// The style of the stage's ground between `across.0` and `across.1` metres left of the
    /// route in the last row of its route at the end the strip was measured for, of the kind
    /// `want`: the face of that kind that covers the most of the place and lies on it or within
    /// `NEAR_CELL` of it. What the stage's ground ends as at a join, which the strip's own rows
    /// (taken from where the road is usual) may not have: a yard, a patch of mud, a finish laid
    /// in another surface. None where that row has no such face there.
    pub fn end_style(&self, across: (f64, f64), want: Want) -> Option<Style> {
        let (lo, hi) = (across.0.min(across.1), across.0.max(across.1));
        let left = (lo + hi) / 2.0;
        let gap = |c: &Cell| (c.across.0 - hi).max(lo - c.across.1).max(0.0);
        let uncovered = |c: &Cell| (hi - lo) - (c.across.1.min(hi) - c.across.0.max(lo)).max(0.0);
        let wanted = |c: &Cell| match want {
            // What lies at the place, driven on or not; beside it never the road alone.
            Want::Any => gap(c) == 0.0 || (c.driven && c.ground != Ground::Road),
            Want::Road => c.driven && c.ground != Ground::Land,
            Want::Land => {
                (c.across.0 + c.across.1) * left > 0.0
                    && (c.ground == Ground::Land || (!self.land_tells && c.ground != Ground::Edge))
            }
        };
        (self.end_row.iter())
            .filter(|c| wanted(c) && gap(c) <= NEAR_CELL)
            .min_by(|a, b| {
                (uncovered(a), gap(a))
                    .partial_cmp(&(uncovered(b), gap(b)))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|c| c.style)
    }

    /// How far from the route, on a side, the face beside the road reaches in the last row of
    /// the stage's route (the face that lies `END_EDGE_IN` metres beyond `road` metres from the
    /// route and not under the route itself, whatever its picture's surface): a stage may have
    /// one face from its road's edge up a bank to its fence, and a road that goes on from it
    /// begins with that face. Only where the strip's rows usually have such a face about as
    /// wide (the middle one of the rows' within `END_EDGE_OFF`): the road's edge strip is laid
    /// in the rows' pictures, and a last row unlike them (a bank the stage ends at) is not a
    /// place for those. None where that row has no such face, or the rows have another.
    pub fn end_edge(&self, left: bool, road: f64) -> Option<f64> {
        let at = if left { 1.0 } else { -1.0 } * (road + END_EDGE_IN);
        let holds = |c: &Cell, place: f64| {
            c.across.0.min(c.across.1) <= place && place <= c.across.0.max(c.across.1)
        };
        let reach = |cells: &[Cell]| {
            (cells.iter())
                .filter(|c| holds(c, at) && !holds(c, 0.0))
                .map(|c| c.across.0.abs().max(c.across.1.abs()))
                .reduce(f64::max)
        };
        let at_end = reach(&self.end_row)?;
        let mut usual: Vec<f64> = self.rows.iter().filter_map(|row| reach(row)).collect();
        usual.sort_by(f64::total_cmp);
        let usual = *usual.get(usual.len() / 2)?;
        ((at_end - usual).abs() <= END_EDGE_OFF).then_some(at_end)
    }

    /// Whether the stage's rows have a face of their own over the level ground beyond the
    /// road's edge strip on a side: in half the rows or more, a face that begins no more than
    /// `VERGE_FACE_OFF` metres before `edge` metres from the route and ends no more than that
    /// far beyond `ground`. Where they have none (the face beyond the edge strip runs on up a
    /// bank, in one picture), a road's land beyond its edge strip is not cut in two at the end
    /// of its level ground: the stage's picture would lie there twice across. True for a strip
    /// with no rows.
    pub fn has_verge_face(&self, left: bool, edge: f64, ground: f64) -> bool {
        let sign = if left { 1.0 } else { -1.0 };
        let over_verge = |c: &Cell| {
            let (near, far) = (sign * c.across.0, sign * c.across.1);
            let (near, far) = (near.min(far), near.max(far));
            near >= edge - VERGE_FACE_OFF && far > edge && far <= ground + VERGE_FACE_OFF
        };
        let with = (self.rows.iter())
            .filter(|row| row.iter().any(over_verge))
            .count();
        2 * with >= self.rows.len()
    }

    /// Stands `layer` (a stage's dense layer of trees, its faces from the foot up) behind every
    /// wall of the strip that is see-through, taller than `least` and has no wall behind it, on
    /// each side and beside the end's last row: what lies beyond a see-through wall shows
    /// between its trunks, and the stages stand their dense layer behind such a wall.
    pub fn back_see_through(&mut self, layer: &[Tier], least: f64) {
        if layer.is_empty() {
            return;
        }
        let rows = self.walls.iter_mut().flatten();
        for stacks in rows.chain(self.at_end.iter_mut()) {
            let [wall] = stacks.as_slice() else {
                continue;
            };
            let see_through =
                (wall.tiers.first()).is_some_and(|tier| tier.style.kind & TWO_SIDED != 0);
            if see_through && wall.height() > least {
                let distance = wall.distance + LAYER_BEHIND;
                stacks.push(Stack {
                    distance,
                    tiers: layer.to_vec(),
                    cap: None,
                });
            }
        }
    }

    /// The wall among the strip's (either side's, and those beside the end's last row) whose
    /// lowest face has picture `texture`, the one nearest `height` tall: how the stage stacks
    /// a wall of that picture, face over face.
    pub fn stack_like(&self, texture: u8, height: f64) -> Option<&Stack> {
        let rows = self.walls.iter().flatten();
        rows.chain(self.at_end.iter())
            .flatten()
            .filter(|s| s.tiers.first().is_some_and(|t| t.style.texture == texture))
            .min_by(|a, b| {
                (a.height() - height)
                    .abs()
                    .total_cmp(&(b.height() - height).abs())
            })
    }

    /// The strip with `cells` as the ground of the end's last row (`end_style`).
    pub fn with_end_row(mut self, cells: Vec<Cell>) -> Self {
        self.end_row = cells;
        self
    }

    /// The strip with `walls` as what stands beside the end's last row (`end_walls`).
    pub fn with_end_walls(mut self, walls: [Vec<Stack>; 2]) -> Self {
        self.end_feet = [0, 1].map(|side| vec![0.0; walls[side].len()]);
        self.at_end = walls;
        self
    }

    /// The most faces any of the strip's walls is stacked of.
    pub fn most_tiers(&self) -> usize {
        let stacks = self.walls.iter().flatten().flatten();
        stacks.map(|s| s.tiers.len()).max().unwrap_or(0)
    }

    /// The farthest from the route any of the strip's walls nearest the road stands, in metres.
    pub fn wall_reach(&self) -> f64 {
        let nearest = self.walls.iter().flatten().filter_map(|row| row.first());
        nearest.map(|s| s.distance).fold(0.0, f64::max)
    }

    /// The strip with the given walls beside its rows on the left and on the right, one list of
    /// stacks per row.
    pub fn with_walls(mut self, walls: [Vec<Vec<Stack>>; 2]) -> Self {
        self.walls = walls;
        self
    }

    fn row(&self, row: usize) -> &[Cell] {
        &self.rows[row % self.rows.len()]
    }

    /// The land's usual style between `across.0` and `across.1` metres left of the route,
    /// beside a road whose ground reaches `edge` metres from the route: the picture most rows
    /// lay there (`land_beyond` of each row), as a row that has no other picture over it lays
    /// it where one does. Where two stages' looks fade into each other a face's two pictures
    /// are theirs, and a row's own blend of two of its stage's pictures cannot be shown: the
    /// rows' looks laid without their blends would meet in straight seams across the road.
    pub fn usual_land(&self, across: (f64, f64), edge: f64) -> Option<Style> {
        self.usual(|row| self.land_beyond(row, across, edge))
    }

    /// The usual style of the ground of the kind `want` between `across.0` and `across.1`
    /// metres left of the route (`style_over` of each row), as `usual_land` is the land's.
    pub fn usual_over(&self, across: (f64, f64), want: Want) -> Option<Style> {
        self.usual(|row| self.style_over(row, across, want))
    }

    /// The light the stage's land usually has `left` metres left of the route (negative: to its
    /// right): the middle one of the lights of the rows' land faces that lie there, driven on
    /// or not (the land behind a stage's wall is lit by its own rules: a forest's floor). None
    /// where no row has land there.
    pub fn usual_light(&self, left: f64) -> Option<u8> {
        let mut lights: Vec<u8> = (self.rows.iter())
            .filter_map(|row| {
                Self::cell_in(row, left, |c| {
                    c.ground == Ground::Land && (c.across.0 + c.across.1) * left > 0.0
                })
            })
            .map(|c| c.style.light)
            .collect();
        lights.sort_unstable();
        lights.get(lights.len() / 2).copied()
    }

    /// The lights the stage's ground usually has on the two sides of its face `left` metres
    /// left of the route (the road's edge strip: bright where it meets the road, in shade at
    /// the trees' feet): the right side's and the left side's, each the middle one of the
    /// rows' faces there. None where no row has ground there.
    pub fn usual_lights(&self, left: f64) -> Option<[u8; 2]> {
        let mut sides = [Vec::new(), Vec::new()];
        for row in &self.rows {
            let Some(cell) = Self::cell_in(row, left, |c| c.driven) else {
                continue;
            };
            let mut sums = [(0u32, 0u32); 2];
            for k in 0..4 {
                let side = &mut sums[pattern_place(cell.style.pattern, k).1];
                side.0 += u32::from(cell.style.template[CORNER_LIGHTS.start + k]);
                side.1 += 1;
            }
            if sums.iter().all(|s| s.1 > 0) {
                for (side, sum) in sides.iter_mut().zip(sums) {
                    side.push((sum.0 / sum.1) as u8);
                }
            }
        }
        let middle = |mut lights: Vec<u8>| {
            lights.sort_unstable();
            lights.get(lights.len() / 2).copied()
        };
        let [right, left] = sides;
        Some([middle(right)?, middle(left)?])
    }

    /// The style most rows have by `of` (a row's style at a place): that of the picture most
    /// rows have, from a row that lays no other picture over it where one does.
    fn usual(&self, of: impl Fn(usize) -> Option<Style>) -> Option<Style> {
        let mut seen: BTreeMap<u8, (usize, Style)> = BTreeMap::new();
        for style in (0..self.len()).filter_map(of) {
            let entry = seen.entry(style.texture).or_insert((0, style));
            entry.0 += 1;
            if entry.1.template[SECOND_PICTURE] != 0 && style.template[SECOND_PICTURE] == 0 {
                entry.1 = style;
            }
        }
        (seen.into_values())
            .max_by_key(|&(rows, style)| (rows, std::cmp::Reverse(style.texture)))
            .map(|(_, style)| tiled(style))
    }

    /// The cell of `cells` that `left` lies in (the narrowest of several), or the nearest within
    /// `NEAR_CELL`, among those `keep` takes.
    fn cell_in(cells: &[Cell], left: f64, keep: impl Fn(&Cell) -> bool) -> Option<&Cell> {
        let gap = |c: &Cell| (c.across.0 - left).max(left - c.across.1).max(0.0);
        cells
            .iter()
            .filter(|c| keep(c) && gap(c) <= NEAR_CELL)
            .min_by(|a, b| {
                (gap(a), a.across.1 - a.across.0)
                    .partial_cmp(&(gap(b), b.across.1 - b.across.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
    }

    /// The style of the stage's ground `left` metres left of the route in row `row`
    /// (`style_over` of that one place).
    pub fn style_at(&self, row: usize, left: f64, want: Want) -> Option<Style> {
        self.style_over(row, (left, left), want)
    }

    /// The style of the stage's ground between `across.0` and `across.1` metres left of the route
    /// in row `row` (the rows go round), of the kind `want`: the face of that kind that covers the
    /// most of it (a narrow face's picture is not stretched over a wide one where a wider face
    /// lies there too), or the nearest of that kind on the same side of the route; from the row
    /// before or after where the row has none.
    pub fn style_over(&self, row: usize, across: (f64, f64), want: Want) -> Option<Style> {
        self.style_from(row, across, want, None)
    }

    /// The style of the stage's land for the land between `across.0` and `across.1` metres left
    /// of the route in row `row`, beside a road whose ground reaches `edge` metres from the
    /// route there: `style_over` of that place, of the land, but clear of the road's edge never
    /// in a picture the stage lays only right beside its road (`rim_pictures`), and never a
    /// face the stage has behind its own wall (where it has no land before its wall, the look
    /// its ground nearest the place has at its far side: its road's edge runs to the wall).
    pub fn land_beyond(&self, row: usize, across: (f64, f64), edge: f64) -> Option<Style> {
        self.style_from(row, across, Want::Land, Some(edge))
    }

    /// The pictures of the land on one side that the stage lays only as the land right beside
    /// its road, in rows that have other land beyond (none where the side has no other picture).
    fn rim_pictures(&self, left: bool) -> Vec<u8> {
        let mut first = Vec::new();
        let mut beyond = Vec::new();
        for row in &self.rows {
            let mut land: Vec<&Cell> = (row.iter())
                .filter(|c| c.ground == Ground::Land && (c.across.0 + c.across.1 > 0.0) == left)
                .collect();
            land.sort_by(|a, b| {
                let near = |c: &Cell| c.across.0.abs().min(c.across.1.abs());
                near(a).total_cmp(&near(b))
            });
            if let Some((rim, rest)) = land.split_first() {
                first.push(rim.style.texture);
                beyond.extend(rest.iter().map(|c| c.style.texture));
            }
        }
        first.retain(|t| !beyond.contains(t));
        first.dedup();
        if beyond.is_empty() { Vec::new() } else { first }
    }

    /// `style_over`, beside a road whose ground reaches `edge` metres where given (`land_beyond`).
    fn style_from(
        &self,
        row: usize,
        across: (f64, f64),
        want: Want,
        edge: Option<f64>,
    ) -> Option<Style> {
        if self.rows.is_empty() {
            return None;
        }
        let n = self.rows.len();
        let (lo, hi) = (across.0.min(across.1), across.0.max(across.1));
        let left = (lo + hi) / 2.0;
        // Land clear of the road's edge is never in a picture the stage lays only as the land
        // right beside its road (a kerb's, the road's rim drawn in it): such a face may be wide
        // in some rows, and the land farther out would take it tile by tile.
        // Nor is the land that begins at the road's edge, where the face of that picture lies
        // under the road's edge strip too and ends within the land's face: the strip shows it
        // already, and the land beside would show the kerb's line a second time (`shown`;
        // not where the row has no other land before its wall).
        let rims = match edge {
            Some(_) if want == Want::Land => self.rim_pictures(left > 0.0),
            _ => Vec::new(),
        };
        let is_rim = |c: &Cell, shown: bool| {
            let Some(edge) = edge.filter(|_| rims.contains(&c.style.texture)) else {
                return false;
            };
            let (near, far) = (c.across.0.abs(), c.across.1.abs());
            let (near, far) = (near.min(far), near.max(far));
            lo.abs().min(hi.abs()) > edge + RIM_CLEAR
                || (shown && near < edge - RIM_UNDER && far <= lo.abs().max(hi.abs()) + RIM_UNDER)
        };
        // The land beside a built road lies before the road's wall: it takes no face the stage
        // has behind its own wall of that row (a forest's floor, lit and pictured as what lies
        // under the trees).
        let before_wall = |r: usize, c: &Cell| {
            let wall = (edge.filter(|_| want == Want::Land))
                .and_then(|_| self.walls(r, left > 0.0).first());
            wall.is_none_or(|wall| {
                c.across.0.abs().min(c.across.1.abs()) < wall.distance - BEFORE_WALL
            })
        };
        // Never a face of the road's surface where the surfaces tell the two apart.
        let is_land = |c: &Cell, shown: bool| {
            (c.across.0 + c.across.1) * left > 0.0
                && (c.ground == Ground::Land || (!self.land_tells && c.ground != Ground::Edge))
                && !is_rim(c, shown)
        };
        let near_rows = [row, row + 1, row + n - 1];
        let shown = want == Want::Land
            && near_rows.into_iter().any(|r| {
                let mut cells = self.row(r).iter();
                cells.any(|c| is_land(c, true) && before_wall(r, c))
            });
        let wanted = |c: &Cell| match want {
            Want::Any => c.driven,
            Want::Road => c.driven && c.ground != Ground::Land,
            Want::Land => is_land(c, shown),
        };
        let in_row = |r: usize| match want {
            // The face that lies at the place, driven on or not (a stage may keep the car off
            // its verge); where none does, the nearest one driven on, but never a face of the
            // road alone: the road's edge strip beside a road in the road's own picture is a
            // second lane.
            Want::Any => Self::cell_in(self.row(r), left, |c| {
                c.across.0 <= left && left <= c.across.1
            })
            .or_else(|| {
                Self::cell_in(self.row(r), left, |c| wanted(c) && c.ground != Ground::Road)
            }),
            Want::Road | Want::Land => {
                let gap = |c: &Cell| (c.across.0 - left).max(left - c.across.1).max(0.0);
                let uncovered =
                    |c: &Cell| (hi - lo) - (c.across.1.min(hi) - c.across.0.max(lo)).max(0.0);
                let cells = self.row(r).iter();
                cells
                    .filter(|c| wanted(c) && before_wall(r, c))
                    .min_by(|a, b| {
                        (uncovered(a), gap(a), a.across.1 - a.across.0)
                            .partial_cmp(&(uncovered(b), gap(b), b.across.1 - b.across.0))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
            }
        };
        let Some(found) = near_rows.into_iter().find_map(in_row) else {
            // A stage with no land before its wall: its road's edge runs to the wall, and the
            // built road's land beyond its own edge strip goes on in the look the stage's edge
            // has at its far side (the picture laid over it as opaque as it is there all over:
            // snow that fades into a forest's floor is the floor from there on).
            if edge.is_some()
                && want == Want::Land
                && !self.walls(row, left > 0.0).is_empty()
                && rims.is_empty()
            {
                let gap = |c: &Cell| (c.across.0 - left).max(left - c.across.1).max(0.0);
                return (self.row(row).iter())
                    .filter(|c| {
                        c.driven && (c.across.0 + c.across.1) * left > 0.0 && before_wall(row, c)
                    })
                    .min_by(|a, b| gap(a).total_cmp(&gap(b)))
                    .map(|c| far_side_look(&c.style, left > 0.0));
            }
            // (Rows with the rim's picture alone: the side's open land.)
            return (!rims.is_empty())
                .then(|| self.open_land(left > 0.0))
                .flatten();
        };
        // A look few rows have at this place is a one-off of the stage's: the row takes the
        // stretch's look there that most of the stage's rows hold (a stretch of a dozen rows may
        // hold a puddle's picture as often as the plain road's), from the nearest row that has
        // it (the rows go round).
        let there: Vec<(usize, &Cell)> = (0..n).filter_map(|r| Some((r, in_row(r)?))).collect();
        let rows_with = |wanted: (u8, u8)| there.iter().filter(|(_, c)| look(c) == wanted).count();
        // So is a transition along the road (the picture laid over the face graded from where
        // the face begins to where it ends: grass that turns to mud over one row), however
        // many rows of the stretch hold it: the stage lays it once, between what lies before
        // it and what lies after, and replayed it would come round with every lap of the rows.
        let lasting: Vec<(usize, &Cell)> = (there.iter().copied())
            .filter(|(_, c)| !graded(&c.style).1)
            .collect();
        let along = graded(&found.style).1;
        let found = if along && lasting.is_empty() {
            return Some(tiled(found.style));
        } else if along || (rows_with(look(found)) as f64) < there.len() as f64 * ONE_OFF_SHARE {
            let there = if along { &lasting } else { &there };
            let commonest = there
                .iter()
                .map(|(_, c)| look(c))
                // (The same picture with nothing odd laid over it, where rows enough have it.)
                .max_by_key(|&l| {
                    let rows = rows_with(l);
                    let same_picture = l.0 == found.style.texture
                        && rows as f64 >= there.len() as f64 * ONE_OFF_SHARE;
                    let in_stage = (self.held.iter())
                        .find(|&&(r, c, _)| look(&self.rows[r][c]) == l)
                        .map_or(0, |held| held.2);
                    (same_picture, in_stage, rows, l)
                })
                .unwrap_or(look(found));
            let apart = |r: usize| ((r + n - row % n) % n).min((row % n + n - r) % n);
            there
                .iter()
                .filter(|(_, c)| look(c) == commonest)
                .min_by_key(|(r, _)| (apart(*r), *r))
                .map_or(found, |(_, c)| c)
        } else {
            found
        };
        // Land much wider than the stage's face there is the open land's: a strip's picture
        // (a ditch's, a bank's) laid over a wide verge is not the stage's look.
        let covered = (found.across.1.min(hi) - found.across.0.max(lo)).max(0.0);
        if want == Want::Land
            && covered < (hi - lo) * STRIP_COVERS
            && let Some(open) = self.open_land(left > 0.0)
        {
            return Some(open);
        }
        Some(found.style)
    }

    /// The picture most of the stage's land on one side of its road is laid in (by the metres
    /// across its faces cover over all the rows): the open land's, not that of a narrow strip
    /// along the road. None where that side has no land.
    pub fn open_land(&self, on_left: bool) -> Option<Style> {
        let mut widths: Vec<(Style, f64)> = Vec::new();
        let land = self
            .rows
            .iter()
            .flatten()
            .filter(|c| c.ground == Ground::Land && (c.across.0 + c.across.1 > 0.0) == on_left);
        for cell in land {
            let alike = |s: &Style| {
                s.texture == cell.style.texture
                    && s.pattern == cell.style.pattern
                    && graded(s).0 == graded(&cell.style).0
            };
            match widths.iter_mut().find(|(s, _)| alike(s)) {
                Some((_, width)) => *width += cell.across.1 - cell.across.0,
                None => widths.push((cell.style, cell.across.1 - cell.across.0)),
            }
        }
        // The land's own look is one that is no transition between two pictures (a field's
        // edge fading into the next field is wide too); a side that has only such faces gives
        // their own picture alone.
        let plain = |graded_ones: bool| {
            (widths.iter())
                .filter(|(style, _)| graded(style).0 == graded_ones)
                .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
                .map(|(style, _)| tiled(*style))
        };
        plain(false).or_else(|| plain(true))
    }
}

/// A picture laid over a face's own is graded where its opacity at the face's corners differs
/// by more than this: the face is then a transition from its own picture to the other, which the
/// stage lays once, where the two meet.
const GRADED: u8 = 64;

/// Whether the picture laid over a face of `style` is graded at all (`GRADED`), and whether it
/// is graded along the road (its mean opacity at the corners where the face begins against the
/// corners where it ends).
fn graded(style: &Style) -> (bool, bool) {
    if style.template[SECOND_PICTURE] == 0 {
        return (false, false);
    }
    let opacity = &style.template[SECOND_OPACITY];
    let (least, most) =
        (opacity.iter()).fold((u8::MAX, u8::MIN), |(l, m), &o| (l.min(o), m.max(o)));
    let mut ends = [0i32; 2];
    for k in 0..4 {
        ends[pattern_place(style.pattern, k).0] += i32::from(opacity[k]);
    }
    (
        most - least > GRADED,
        (ends[0] - ends[1]).abs() > 2 * i32::from(GRADED),
    )
}

/// `style` as it is laid face beside face (the land out to the backdrop, a face wider than the
/// stage's, a place where the rows' usual look is wanted): a transition between two pictures
/// (`graded`) is never laid so, a tile of it beside the next would show the change again and
/// again; the face's own picture is laid alone, or, where the face has none of its own (the
/// picture laid over it is all it shows), that one whole.
fn tiled(mut style: Style) -> Style {
    if !graded(&style).0 {
        return style;
    }
    if style.texture == 0 {
        set_second_opacity(&mut style.template, [u8::MAX; 4]);
    } else {
        style.template[0x20] = 0;
        style.template[SECOND_PICTURE] = 0;
        set_second_opacity(&mut style.template, [0; 4]);
    }
    style
}

/// A face's style with the picture laid over it as opaque at every corner as it is on the
/// face's side away from the route (`left`: the face lies left of the route).
fn far_side_look(style: &Style, left: bool) -> Style {
    let mut style = *style;
    let far: Vec<u8> = (0..4)
        .filter(|&k| (pattern_place(style.pattern, k).1 == 1) == left)
        .map(|k| style.template[SECOND_OPACITY.start + k])
        .collect();
    if style.template[SECOND_PICTURE] != 0
        && let Some(&opacity) = far.iter().max()
    {
        set_second_opacity(&mut style.template, [opacity; 4]);
    }
    style
}

/// Where a face holds how opaque the picture laid over it is at its four corners.
const SECOND_OPACITY: std::ops::Range<usize> = 0x22..0x26;

/// A face's look: its picture and the one laid over it (none: 0).
fn look(c: &Cell) -> (u8, u8) {
    (c.style.texture, c.style.template[SECOND_PICTURE])
}

/// Which of a row's faces a place across takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    /// The face there, whatever it is (the road's edge).
    Any,
    /// A face of the road's surface, or of its edge.
    Road,
    /// A face of the land.
    Land,
}

/// A row as it is judged: its cells, how far the road reaches each side, and how much the route
/// turns along it.
struct Judged {
    cells: Vec<Cell>,
    /// The faces that stand beside the row.
    standing: Vec<Standing>,
    /// The faces that stand farther from it than a row's walls are looked for.
    standing_far: Vec<Standing>,
    /// The faces that lie beside the row and are not ground (hedges' tops).
    lying: Vec<Lying>,
    /// The road's reach to the left and to the right of the route; none where the route's middle
    /// lies on no road face.
    road: Option<(f64, f64)>,
    bend: f64,
    from_end: f64,
    /// The route's height at the row's middle.
    height: f64,
}

impl Judged {
    /// The cell under the route's middle and its picture: what tells one row from another.
    fn mark(&self) -> Option<(u8, u8)> {
        Strip::cell_in(&self.cells, 0.0, |c| c.across.0 <= 0.0 && c.across.1 >= 0.0)
            .map(|c| (c.style.kind, c.style.texture))
    }
}

/// The surfaces a share of the faces under the route's points have.
fn road_surfaces(image: &CourseImage, chain: &[usize], surfaces: &Surfaces) -> Vec<u8> {
    let mut counts: BTreeMap<u8, usize> = BTreeMap::new();
    let mut all = 0usize;
    for &marker in chain {
        let n = dword(&image.faces[marker], 0x3C) as usize;
        let Some(cells) = image
            .faces
            .get(n)
            .filter(|f| is_geometry(f))
            .and_then(|f| surfaces.of(f))
        else {
            continue;
        };
        for cell in cells {
            *counts.entry(cell & 0xF).or_default() += 1;
            all += 1;
        }
    }
    counts
        .into_iter()
        .filter(|&(_, n)| n as f64 >= all as f64 * ROAD_SURFACE_SHARE)
        .map(|(surface, _)| surface)
        .collect()
}

/// The road's reach each side of the route in a row: the faces of the road's surface (or its
/// edge's) that follow one another outward from the face under the route's middle.
fn road_reach(cells: &[Cell]) -> Option<(f64, f64)> {
    let on_road = |c: &&Cell| c.driven && c.ground != Ground::Land;
    let middle = cells
        .iter()
        .filter(on_road)
        .find(|c| c.across.0 <= 0.0 && c.across.1 >= 0.0)?;
    let (mut right, mut left) = middle.across;
    // Faces that touch the reach so far widen it, until none does.
    loop {
        let before = (right, left);
        for c in cells.iter().filter(on_road) {
            if c.across.0 <= left + 0.1 && c.across.1 >= right - 0.1 {
                right = right.min(c.across.0);
                left = left.max(c.across.1);
            }
        }
        if before == (right, left) {
            return Some((left, -right));
        }
    }
}

/// The strip of the route `chain` of `image` at its `end`: the clean stretch nearest the end. A
/// clean row has the road's surface under the route, a road about as wide as the stage's usual, no
/// road surface beside the road (a junction, an apron), ground both sides and little bend. Empty
/// where the stage's surfaces are not known or no stretch is found.
pub fn measure(image: &CourseImage, chain: &[usize], end: End, surfaces: &Surfaces) -> Strip {
    let Some(rows) = Rows::judge(image, chain, end, surfaces) else {
        return Strip::default();
    };
    rows.strip(end)
}

/// A stage's rows near an end, judged.
struct Rows {
    judged: Vec<(i64, Judged)>,
    /// Half the usual width of the stage's road.
    usual: f64,
    land_tells: bool,
    /// How many rows hold each look (`Strip::held`).
    looks: BTreeMap<(u8, u8), usize>,
    /// The pictures few rows have on or near the road (`RARE_PICTURE`).
    rare: Vec<u8>,
}

impl Rows {
    /// Whether a face lies on the road or within `RARE_REACH` of its usual edge.
    fn near_road(usual: f64, c: &Cell) -> bool {
        c.across.0.abs().min(c.across.1.abs()) <= usual + RARE_REACH
            || c.across.0 * c.across.1 <= 0.0
    }

    /// The rows of ground within `SEARCH` metres of `end`; none where the stage's surfaces are not
    /// known or the route lies on no road.
    fn judge(image: &CourseImage, chain: &[usize], end: End, surfaces: &Surfaces) -> Option<Self> {
        let road_kinds = road_surfaces(image, chain, surfaces);
        if road_kinds.is_empty() || chain.len() < 2 {
            return None;
        }
        let all = route(image, chain);
        let cum = distances(&all);
        let length = cum[cum.len() - 1];
        let from_end = |along: f64| match end {
            End::Start => along,
            End::Finish => length - along,
        };
        let near: Vec<usize> = (0..all.len())
            .filter(|&i| from_end(cum[i]) <= SEARCH + REACH)
            .collect();
        let nearby = Nearby::new(&all, near.iter().copied(), REACH);
        let ground_of = |face: &[u8; FACE]| {
            let cells = surfaces.of(face)?;
            let road = cells
                .iter()
                .filter(|c| road_kinds.contains(&(*c & 0xF)))
                .count();
            Some(match road {
                4 => Ground::Road,
                0 => Ground::Land,
                _ => Ground::Edge,
            })
        };
        let mut rows: BTreeMap<i64, Vec<Cell>> = BTreeMap::new();
        let mut standing: BTreeMap<i64, Vec<Standing>> = BTreeMap::new();
        // (Those beyond `WALL_REACH`, which only the end's last row keeps.)
        let mut standing_far: BTreeMap<i64, Vec<Standing>> = BTreeMap::new();
        let mut lying: BTreeMap<i64, Vec<Lying>> = BTreeMap::new();
        // The standing faces as they are met: those as long as a wall's faces (with their row
        // and whether they stand within `WALL_REACH`) and the places of their feet's ends, and
        // the shorter ones with the ends of their own.
        let mut stood_long: Vec<((i64, bool), Standing)> = Vec::new();
        let mut wall_ends: Vec<(f64, f64)> = Vec::new();
        let mut stood_short: Vec<Short> = Vec::new();
        for face in image.faces.iter().filter(|f| is_geometry(f)) {
            let corners: [[i32; 3]; 4] = std::array::from_fn(|k| image.corner(face, k));
            let places = corners.map(plan);
            let centre = (
                places.iter().map(|p| p.0).sum::<f64>() / 4.0,
                places.iter().map(|p| p.1).sum::<f64>() / 4.0,
            );
            let Some((i, _)) = nearby.nearest(centre, REACH) else {
                continue;
            };
            let r: &RoutePoint = &all[i];
            let along_of =
                |q: (f64, f64)| (q.0 - r.place.0) * r.tangent.0 + (q.1 - r.place.1) * r.tangent.1;
            let left_of =
                |q: (f64, f64)| -(q.0 - r.place.0) * r.tangent.1 + (q.1 - r.place.1) * r.tangent.0;
            let (along, lefts) = (places.map(along_of), places.map(left_of));
            // A face whose picture runs the road's way: a quad, wound as the ground is.
            let wound = (places[1].0 - places[0].0) * (places[2].1 - places[0].1)
                - (places[1].1 - places[0].1) * (places[2].0 - places[0].0)
                < 0.0;
            // Land the car does not drive on counts where it lies flat and its picture has a
            // surface of the land's (a hedge's top lies flat too, and has none).
            let driven = is_ground(face);
            let heights = corners.map(|c| f64::from(c[1]) / f64::from(UNIT));
            let (lowest, highest) = heights
                .iter()
                .fold((f64::MAX, f64::MIN), |(l, h), &v| (l.min(v), h.max(v)));
            let span = along.iter().fold(f64::MIN, |m, &a| m.max(a))
                - along.iter().fold(f64::MAX, |m, &a| m.min(a));
            let one_side = lefts.iter().all(|&l| l > 0.0) || lefts.iter().all(|&l| l < 0.0);
            if !driven
                && one_side
                && steepness(&corners) < STANDING
                && highest - lowest > STANDING_LEAST.0
                && span >= SHORT_WALL
                && let Some(pattern) = corner_pattern(along, heights)
            {
                // The foot: the two lowest corners.
                let mut by_height: [usize; 4] = [0, 1, 2, 3];
                by_height.sort_by(|&a, &b| heights[a].total_cmp(&heights[b]));
                let foot = [lefts[by_height[0]].abs(), lefts[by_height[1]].abs()];
                let distance = (foot[0] + foot[1]) / 2.0;
                if distance <= END_WALL_REACH && (foot[0] - foot[1]).abs() <= span * ALONG_ROAD {
                    let at = cum[i] + along_of(centre);
                    let stood = Standing {
                        left: lefts[0] > 0.0,
                        distance,
                        lowest,
                        highest,
                        back: face[0] & TWO_SIDED == 0 && turned_away(along, lefts, heights),
                        style: Style {
                            kind: face[0],
                            texture: face[1],
                            switches: switches(face),
                            light: (face[0x14..0x18].iter().map(|&b| u32::from(b)).sum::<u32>() / 4)
                                as u8,
                            template: *face,
                            pattern,
                        },
                    };
                    let key = ((at / ROW).floor() as i64, distance <= WALL_REACH);
                    let ends = [places[by_height[0]], places[by_height[1]]];
                    if span >= STANDING_LEAST.1 {
                        wall_ends.extend(ends);
                        stood_long.push((key, stood));
                    } else {
                        stood_short.push(Short { key, stood, ends });
                    }
                }
                continue;
            }
            let scenery = || {
                steepness(&corners) > LYING
                    && surfaces
                        .of(face)
                        .is_some_and(|cells| cells.iter().all(|c| c & 0xF != 0))
                    && ground_of(face) == Some(Ground::Land)
            };
            if !driven && !scenery() {
                // A face that lies there all the same may be a hedge's top.
                if steepness(&corners) > LYING
                    && one_side
                    && let Some(pattern) = corner_pattern(along, lefts)
                {
                    let reach = lefts.iter().fold((f64::MAX, f64::MIN), |(l, h), &v| {
                        (l.min(v.abs()), h.max(v.abs()))
                    });
                    let at = cum[i] + along_of(centre);
                    lying
                        .entry((at / ROW).floor() as i64)
                        .or_default()
                        .push(Lying {
                            left: lefts[0] > 0.0,
                            across: reach,
                            height: heights.iter().sum::<f64>() / 4.0,
                            style: Style {
                                kind: face[0],
                                texture: face[1],
                                switches: switches(face),
                                light: (face[0x14..0x18].iter().map(|&b| u32::from(b)).sum::<u32>()
                                    / 4) as u8,
                                template: *face,
                                pattern,
                            },
                        });
                }
                continue;
            }
            let (Some(pattern), true, Some(ground)) =
                (corner_pattern(along, lefts), wound, ground_of(face))
            else {
                continue;
            };
            let light = (face[0x14..0x18].iter().map(|&b| u32::from(b)).sum::<u32>() / 4) as u8;
            let across = lefts
                .iter()
                .fold((f64::MAX, f64::MIN), |(l, h), &v| (l.min(v), h.max(v)));
            let at = cum[i] + along_of(centre);
            rows.entry((at / ROW).floor() as i64)
                .or_default()
                .push(Cell {
                    across,
                    ground,
                    driven,
                    style: Style {
                        kind: face[0],
                        texture: face[1],
                        switches: switches(face),
                        light,
                        template: *face,
                        pattern,
                    },
                });
        }
        // A face shorter than a wall's is a wall's where it goes on from one: an end of its
        // foot is an end of a wall face's foot (a wall's last face before a gap, one a join's
        // line cut short); a tree's picture stood before a wall touches none.
        let goes_on = |ends: &[(f64, f64); 2]| {
            ends.iter().any(|e| {
                wall_ends
                    .iter()
                    .any(|w| crate::maths::hypot(e.0 - w.0, e.1 - w.1) <= WALL_TOUCH)
            })
        };
        let joined = (stood_short.iter())
            .filter(|short| goes_on(&short.ends))
            .map(|short| (short.key, short.stood));
        for ((row, near), stood) in stood_long.iter().copied().chain(joined) {
            let beside = if near {
                &mut standing
            } else {
                &mut standing_far
            };
            beside.entry(row).or_default().push(stood);
        }
        // Each row judged, in the order driven.
        let point = |along: f64| &all[cum.partition_point(|&c| c < along).min(all.len() - 1)];
        let tangent = |along: f64| point(along).tangent;
        let judged: Vec<(i64, Judged)> = rows
            .into_iter()
            .map(|(n, cells)| {
                let (from, to) = (n as f64 * ROW, (n + 1) as f64 * ROW);
                let (a, b) = (tangent(from), tangent(to));
                let (sine, cosine) = (a.0 * b.1 - a.1 * b.0, a.0 * b.0 + a.1 * b.1);
                let judged = Judged {
                    standing: standing.remove(&n).unwrap_or_default(),
                    standing_far: standing_far.remove(&n).unwrap_or_default(),
                    lying: lying.remove(&n).unwrap_or_default(),
                    road: road_reach(&cells),
                    bend: if cosine > 0.0 { sine.abs() } else { SHARP },
                    from_end: from_end(from).min(from_end(to)),
                    height: point((from + to) / 2.0).height,
                    cells,
                };
                (n, judged)
            })
            .filter(|(_, j)| (0.0..=SEARCH).contains(&j.from_end))
            .collect();
        let mut halves: Vec<f64> = judged
            .iter()
            .filter_map(|(_, j)| j.road.map(|(l, r)| (l + r) / 2.0))
            .collect();
        if halves.is_empty() {
            return None;
        }
        halves.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let usual = halves[halves.len() / 2];
        // Whether the surfaces tell the land from the road: not where most faces well beside the road
        // have the road's.
        let beside: Vec<&Cell> = judged
            .iter()
            .flat_map(|(_, j)| &j.cells)
            .filter(|c| {
                c.across.0.abs().min(c.across.1.abs()) > usual + 2.0 * BESIDE
                    && c.across.0 * c.across.1 > 0.0
            })
            .collect();
        let road_beside = beside.iter().filter(|c| c.ground == Ground::Road).count();
        let land_tells = (road_beside as f64) < beside.len() as f64 * LAND_TELLS_SHARE;
        let mut held: BTreeMap<u8, usize> = BTreeMap::new();
        for (_, j) in &judged {
            let mut pictures: Vec<u8> = (j.cells.iter())
                .filter(|c| Self::near_road(usual, c))
                .map(|c| c.style.texture)
                .collect();
            pictures.sort_unstable();
            pictures.dedup();
            for picture in pictures {
                *held.entry(picture).or_default() += 1;
            }
        }
        let rare = held
            .into_iter()
            .filter(|&(_, rows)| (rows as f64) < judged.len() as f64 * RARE_SHARE)
            .map(|(picture, _)| picture)
            .collect();
        let mut looks: BTreeMap<(u8, u8), usize> = BTreeMap::new();
        for (_, j) in &judged {
            let mut row: Vec<(u8, u8)> = j.cells.iter().map(look).collect();
            row.sort_unstable();
            row.dedup();
            for held in row {
                *looks.entry(held).or_default() += 1;
            }
        }
        Some(Self {
            judged,
            usual,
            land_tells,
            looks,
            rare,
        })
    }

    /// What keeps row `j` out of a clean stretch, the bend apart; none for a clean row.
    fn fault(&self, j: &Judged) -> Option<&'static str> {
        let (usual, land_tells) = (self.usual, self.land_tells);
        let Some((left, right)) = j.road else {
            return Some("no road under the route");
        };
        let usual_width = |v: f64| (usual * ROAD_WIDTH.0..=usual * ROAD_WIDTH.1).contains(&v);
        let road_beside = land_tells
            && j.cells.iter().any(|c| {
                c.driven
                    && c.ground == Ground::Road
                    && (c.across.0 > left + BESIDE || c.across.1 < -right - BESIDE)
            });
        let reach = |side: f64| {
            j.cells
                .iter()
                .map(|c| (c.across.0 * side).max(c.across.1 * side))
                .fold(0.0f64, f64::max)
        };
        if !usual_width(left) || !usual_width(right) {
            Some("the road wider or narrower than usual")
        } else if road_beside {
            Some("a road surface beside the road")
        } else if reach(1.0) < left + LEAST_GROUND || reach(-1.0) < right + LEAST_GROUND {
            Some(NO_GROUND)
        } else if (j.cells.iter())
            .any(|c| Self::near_road(usual, c) && self.rare.contains(&c.style.texture))
        {
            Some(RARE_PICTURE)
        } else {
            None
        }
    }

    /// Each row in the order driven: its metres from the end, the sine of its bend and its fault.
    fn faults(&self) -> Vec<(f64, f64, Option<&'static str>)> {
        self.judged
            .iter()
            .map(|(_, j)| (j.from_end, j.bend, self.fault(j)))
            .collect()
    }

    fn strip(&self, end: End) -> Strip {
        let (judged, land_tells) = (&self.judged, self.land_tells);
        // A stage walled in at its road's edges all along has no row with land beside the road:
        // its rows then give the road alone.
        let passes = |fault: Option<&str>| fault.is_none() || fault == Some(RARE_PICTURE);
        let walled_in = !judged.iter().any(|(_, j)| passes(self.fault(j)));
        let clean = |j: &Judged, (most_bend, rare): (f64, bool)| {
            let fault = self.fault(j);
            (fault.is_none()
                || (rare && fault == Some(RARE_PICTURE))
                || (walled_in && fault == Some(NO_GROUND)))
                && j.bend <= most_bend
        };
        let mut faults: BTreeMap<&'static str, usize> = BTreeMap::new();
        for (_, j) in judged {
            if let Some(fault) = self.fault(j) {
                *faults.entry(fault).or_default() += 1;
            }
        }
        // The runs of clean rows that follow one another, the nearest the end first; with the least
        // bend that gives a run long enough.
        // First with no row of a rare picture, then with them.
        let tries = [false, true]
            .into_iter()
            .flat_map(|rare| BENDS.iter().map(move |&bend| (bend, rare)));
        for most_bend in tries {
            let least = if most_bend == (f64::MAX, true) {
                1
            } else {
                LEAST_ROWS
            };
            let mut runs: Vec<&[(i64, Judged)]> = judged
                .chunk_by(|a, b| b.0 == a.0 + 1 && clean(&a.1, most_bend) && clean(&b.1, most_bend))
                .filter(|run| run.len() >= least && run.iter().all(|(_, j)| clean(j, most_bend)))
                .collect();
            runs.sort_by(|a, b| {
                let near = |run: &[(i64, Judged)]| {
                    run.iter().map(|(_, j)| j.from_end).fold(f64::MAX, f64::min)
                };
                near(a)
                    .partial_cmp(&near(b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let Some(run) = runs.first() else {
                continue;
            };
            // The part of the run nearest the end, at most `MOST_ROWS` long.
            let part: &[(i64, Judged)] = match end {
                End::Start => &run[..run.len().min(MOST_ROWS)],
                End::Finish => &run[run.len().saturating_sub(MOST_ROWS)..],
            };
            // The longest part of it whose row after the last is like its first goes round with no
            // seam.
            let mut best: Option<(usize, usize)> = None;
            for a in 0..part.len() {
                for b in (a + LEAST_LOOP..part.len()).rev() {
                    if part[a].1.mark().is_some()
                        && part[a].1.mark() == part[b].1.mark()
                        && best.is_none_or(|(x, y)| b - a > y - x)
                    {
                        best = Some((a, b));
                        break;
                    }
                }
            }
            let (kept, seamless) = match best {
                Some((a, b)) => (&part[a..b], true),
                None => (part, false),
            };
            let walls = [true, false].map(|left| {
                walls_alike(
                    kept.iter()
                        .map(|(_, j)| stacks(&j.standing, &j.lying, left))
                        .collect(),
                )
            });
            let rows: Vec<Vec<Cell>> = kept.iter().map(|(_, j)| j.cells.clone()).collect();
            let mut held: Vec<(usize, usize, usize)> = Vec::new();
            for (r, cells) in rows.iter().enumerate() {
                for (c, cell) in cells.iter().enumerate() {
                    if !held
                        .iter()
                        .any(|&(r, c, _)| look(&rows[r][c]) == look(cell))
                    {
                        held.push((r, c, self.looks.get(&look(cell)).copied().unwrap_or(0)));
                    }
                }
            }
            let (at_end, end_feet) = (judged.iter())
                .min_by(|a, b| a.1.from_end.total_cmp(&b.1.from_end))
                .map(|(_, j)| {
                    let all: Vec<Standing> =
                        (j.standing.iter().chain(&j.standing_far).copied()).collect();
                    let walls = [true, false].map(|left| stacks(&all, &j.lying, left));
                    // Each wall's foot: the lowest of the side's faces that stand where it does.
                    let feet = [true, false].map(|left| {
                        (walls[usize::from(!left)].iter())
                            .map(|stack| {
                                (all.iter())
                                    .filter(|s| {
                                        s.left == left
                                            && s.distance >= stack.distance
                                            && s.distance <= stack.distance + STACK_BAND
                                    })
                                    .map(|s| s.lowest - j.height)
                                    .fold(f64::MAX, f64::min)
                            })
                            .map(|foot| if foot == f64::MAX { 0.0 } else { foot })
                            .collect::<Vec<f64>>()
                    });
                    (walls, feet)
                })
                .unwrap_or_default();
            let end_row = (judged.iter())
                .min_by(|a, b| a.1.from_end.total_cmp(&b.1.from_end))
                .map(|(_, j)| j.cells.clone())
                .unwrap_or_default();
            return Strip {
                rows,
                walls,
                at_end,
                end_feet,
                end_row,
                land_tells,
                held,
                seamless,
                faults,
                from_end: kept
                    .iter()
                    .map(|(_, j)| j.from_end)
                    .fold(f64::MAX, f64::min),
            };
        }
        Strip {
            faults,
            ..Strip::default()
        }
    }
}

/// Why each row near `end` is or is not part of a clean stretch (a measuring tool's view of
/// `measure`): its metres from the end, the sine of its bend, its fault.
pub fn faults(
    image: &CourseImage,
    chain: &[usize],
    end: End,
    surfaces: &Surfaces,
) -> Vec<(f64, f64, Option<&'static str>)> {
    Rows::judge(image, chain, end, surfaces).map_or_else(Vec::new, |rows| rows.faults())
}

#[cfg(test)]
mod tests {
    use super::super::profile::tests::lined;
    use super::*;

    /// The surfaces of `lined`'s pictures: the road's (3) tarmac, the verge's (5) and the terrain's
    /// (9) grass, the wall's (7) none.
    fn surfaces() -> Surfaces {
        let mut by_entry = vec![None; 16];
        by_entry[3] = Some([1; 4]);
        by_entry[5] = Some([7; 4]);
        by_entry[9] = Some([7; 4]);
        by_entry[7] = Some([0; 4]);
        Surfaces::new(by_entry)
    }

    #[test]
    fn a_plain_road_gives_its_rows_from_the_end_and_they_go_round() {
        let image = lined(150);
        let chain = image.chain().unwrap();
        for end in [End::Start, End::Finish] {
            let strip = measure(&image, &chain, end, &surfaces());
            assert!(strip.len() >= LEAST_LOOP, "{}", strip.describe());
            assert!(strip.seamless);
            assert!(strip.from_end < 2.0 * ROW, "{}", strip.from_end);
            for row in 0..2 * strip.len() {
                let at = |left, want| strip.style_at(row, left, want).map(|s| s.texture);
                assert_eq!(at(0.0, Want::Road), Some(3));
                assert_eq!(at(5.5, Want::Any), Some(5));
                assert_eq!(at(-5.5, Want::Any), Some(5));
                // The road wanted beside the road is still the road; land wanted on it is the
                // land of that side.
                assert_eq!(at(6.0, Want::Road), Some(3));
                assert_eq!(at(1.0, Want::Land), Some(5));
                assert_eq!(at(-1.0, Want::Land), Some(5));
            }
        }
    }

    /// A plain style in picture `texture` of kind `kind`.
    fn plain(texture: u8, kind: u8) -> Style {
        Style {
            kind,
            texture,
            switches: 0,
            light: 0x80,
            template: [0; FACE],
            pattern: 0,
        }
    }

    #[test]
    fn the_edge_beside_the_road_is_the_verge_driven_or_not_and_never_the_road_again() {
        let cell = |across, ground, driven, texture| Cell {
            across,
            ground,
            driven,
            style: plain(texture, 0),
        };
        // A road 4 m wide with a verge the car is kept off on its left, and nothing but the
        // road on its right.
        let row = vec![
            cell((2.0, 6.0), Ground::Land, false, 5),
            cell((-2.0, 2.0), Ground::Road, true, 3),
        ];
        let strip = Strip::of_rows(vec![row.clone(); 12]).with_end_row(row);
        let at = |left: f64| strip.style_at(0, left, Want::Any).map(|s| s.texture);
        assert_eq!(at(3.0), Some(5));
        assert_eq!(at(0.0), Some(3));
        // Beside the road where the stage has no face: not the road's picture a second time.
        assert_eq!(at(-3.0), None);
        let end = |a: (f64, f64)| strip.end_style(a, Want::Any).map(|s| s.texture);
        assert_eq!(end((2.5, 3.5)), Some(5));
        assert_eq!(end((-3.5, -2.5)), None);
    }

    #[test]
    fn a_see_through_wall_alone_gets_the_dense_layer_behind_it() {
        let wall = |distance, kind, height| Stack {
            distance,
            tiers: vec![Tier {
                height,
                style: plain(40, kind),
            }],
            cap: None,
        };
        let thin = vec![wall(10.0, TWO_SIDED, 12.0)];
        let pines = vec![wall(10.0, 0, 12.0)];
        let hedge = vec![wall(5.0, TWO_SIDED, 2.0)];
        let backed = vec![wall(10.0, TWO_SIDED, 12.0), wall(14.0, 0, 13.0)];
        let mut strip = Strip::of_rows(vec![Vec::new(); 4])
            .with_walls([
                vec![thin.clone(), pines.clone(), hedge.clone(), backed.clone()],
                vec![thin.clone(); 4],
            ])
            .with_end_walls([thin.clone(), pines.clone()]);
        let layer = [Tier {
            height: 9.0,
            style: plain(80, 0),
        }];
        strip.back_see_through(&layer, 3.5);
        // The see-through wall with nothing behind it, on both sides and at the end.
        for stacks in [
            strip.walls(0, true),
            strip.walls(0, false),
            strip.end_walls(true),
        ] {
            assert_eq!(stacks.len(), 2);
            assert_eq!(stacks[1].distance, 10.0 + LAYER_BEHIND);
            assert_eq!(stacks[1].tiers[0].style.texture, 80);
        }
        // Not the opaque wall, the low hedge or the wall that has one behind it already.
        assert_eq!(strip.walls(1, true), pines.as_slice());
        assert_eq!(strip.walls(2, true), hedge.as_slice());
        assert_eq!(strip.walls(3, true), backed.as_slice());
        assert_eq!(strip.end_walls(false), pines.as_slice());
    }

    #[test]
    fn a_look_few_rows_have_at_a_place_is_not_replayed_and_a_cycle_is() {
        let cell = |across, ground, texture, over: u8| {
            let mut template = [0; FACE];
            template[SECOND_PICTURE] = over;
            Cell {
                across,
                ground,
                driven: true,
                style: Style {
                    kind: 0,
                    texture,
                    switches: 0,
                    light: 0x80,
                    template,
                    pattern: 0,
                },
            }
        };
        // Twelve rows: the road in two pictures in turn, with a puddle laid over it in one row;
        // the verge in one picture, another in one row.
        let rows = (0..12u8)
            .map(|r| {
                vec![
                    cell((4.0, 8.0), Ground::Land, if r == 7 { 6 } else { 5 }, 0),
                    cell(
                        (-4.0, 4.0),
                        Ground::Road,
                        3 + r % 2,
                        if r == 2 { 20 } else { 0 },
                    ),
                ]
            })
            .collect();
        let strip = Strip::of_rows(rows);
        for row in 0..12 {
            let road = strip.style_at(row, 0.0, Want::Road).unwrap();
            // The row with the puddle takes its picture with no puddle, from the nearest row.
            assert_eq!(road.texture, 3 + row as u8 % 2, "row {row}");
            assert_eq!(road.template[SECOND_PICTURE], 0, "row {row}");
            let verge = strip.style_at(row, 6.0, Want::Land).unwrap();
            assert_eq!(verge.texture, 5, "row {row}");
        }
    }

    #[test]
    fn a_one_off_takes_the_look_most_of_the_stages_rows_hold_not_the_stretchs_commonest() {
        let cell = |texture| Cell {
            across: (-4.0, 4.0),
            ground: Ground::Road,
            driven: true,
            style: Style {
                kind: 0,
                texture,
                switches: 0,
                light: 0x80,
                template: [0; FACE],
                pattern: 0,
            },
        };
        // Twelve rows of a stretch: the plain road (3) in three, a puddle's picture (4) in four,
        // five other pictures once each. Over the stage the plain road is by far the commonest.
        let pictures = [3, 4, 10, 4, 11, 3, 4, 12, 13, 4, 14, 3];
        let strip = Strip {
            rows: pictures.iter().map(|&p| vec![cell(p)]).collect(),
            held: vec![(0, 0, 100), (1, 0, 10)],
            land_tells: true,
            seamless: true,
            ..Strip::default()
        };
        for (row, &own) in pictures.iter().enumerate() {
            let road = strip.style_at(row, 0.0, Want::Road).unwrap().texture;
            let wanted = if own == 3 || own == 4 { own } else { 3 };
            assert_eq!(road, wanted, "row {row}");
        }
    }

    #[test]
    fn land_clear_of_the_roads_edge_takes_no_picture_laid_only_beside_the_stages_road() {
        let cell = |across, ground, texture| Cell {
            across,
            ground,
            driven: true,
            style: Style {
                kind: 0,
                texture,
                switches: 0,
                light: 0x80,
                template: [0; FACE],
                pattern: 0,
            },
        };
        // A road 6 m to each side with a kerb of 2 m (7) and fields beyond (5); in one row the
        // kerb is a wide face.
        let row = vec![
            cell((8.0, 30.0), Ground::Land, 5),
            cell((6.0, 8.0), Ground::Land, 7),
            cell((-6.0, 6.0), Ground::Road, 3),
            cell((-8.0, -6.0), Ground::Land, 7),
            cell((-30.0, -8.0), Ground::Land, 5),
        ];
        let wide = vec![
            cell((14.0, 30.0), Ground::Land, 5),
            cell((6.0, 14.0), Ground::Land, 7),
            cell((-6.0, 6.0), Ground::Road, 3),
        ];
        let mut rows = vec![row; 11];
        rows.push(wide);
        let strip = Strip::of_rows(rows);
        let land = |row, across, edge| strip.land_beyond(row, across, edge).map(|s| s.texture);
        // Right beside the built road's edge the land is the kerb, on either side.
        assert_eq!(land(0, (6.0, 8.0), 6.0), Some(7));
        assert_eq!(land(0, (-8.0, -6.0), 6.0), Some(7));
        // Clear of it the land is the field, where the stage has its kerb too (beside a
        // narrower road, in the row of the wide kerb).
        assert_eq!(land(0, (6.5, 8.0), 4.0), Some(5));
        assert_eq!(land(0, (-8.0, -6.5), 4.0), Some(5));
        assert_eq!(land(11, (7.0, 10.0), 4.0), Some(5));
        // Land that begins at the built road's edge is the field where the road's edge strip
        // lies over the stage's kerb (a road built wider than the stage's) and the kerb ends
        // within the land's face; a kerb that goes on past the face stays.
        assert_eq!(land(0, (7.0, 9.0), 7.0), Some(5));
        let wide_kerbs = Strip::of_rows(vec![strip.row(11).to_vec(); 12]);
        let kept = wide_kerbs.land_beyond(0, (7.0, 9.0), 7.0);
        assert_eq!(kept.map(|s| s.texture), Some(7));
        // By the place alone it is the kerb where the stage has it.
        let by_place = strip.style_over(0, (6.5, 8.0), Want::Land);
        assert_eq!(by_place.map(|s| s.texture), Some(7));
    }

    #[test]
    fn the_lands_usual_style_is_the_picture_most_rows_lay_there_with_none_over_it() {
        let cell = |across, ground, texture, over: u8| {
            let mut template = [0; FACE];
            template[SECOND_PICTURE] = over;
            Cell {
                across,
                ground,
                driven: true,
                style: Style {
                    kind: 0,
                    texture,
                    switches: 0,
                    light: 0x80,
                    template,
                    pattern: 0,
                },
            }
        };
        // Twelve rows: the land in picture 5 (the first two rows with another over it), four
        // rows in picture 6.
        let rows = (0..12u8)
            .map(|r| {
                vec![
                    cell(
                        (4.0, 12.0),
                        Ground::Land,
                        if r >= 8 { 6 } else { 5 },
                        if r < 2 { 9 } else { 0 },
                    ),
                    cell((-4.0, 4.0), Ground::Road, 3, 0),
                ]
            })
            .collect();
        let strip = Strip::of_rows(rows);
        let usual = strip.usual_land((6.0, 10.0), 4.0).unwrap();
        assert_eq!((usual.texture, usual.template[SECOND_PICTURE]), (5, 0));
        let road = strip.usual_over((-2.0, 2.0), Want::Any).unwrap();
        assert_eq!(road.texture, 3);
        assert_eq!(Strip::default().usual_land((6.0, 10.0), 4.0), None);
    }

    #[test]
    fn the_lands_usual_light_at_a_place_is_the_middle_one_of_the_rows_faces_there() {
        let cell = |across, driven, light| Cell {
            across,
            ground: Ground::Land,
            driven,
            style: Style {
                kind: 0,
                texture: 5,
                switches: 0,
                light,
                template: [0; FACE],
                pattern: 0,
            },
        };
        // Bright land beside the road, and darker land behind a wall that is not driven on,
        // one row of it in a tree's shade.
        let rows = (0..5u8)
            .map(|r| {
                vec![
                    cell((4.0, 8.0), true, 200),
                    cell((8.0, 30.0), false, if r == 2 { 10 } else { 90 + r }),
                ]
            })
            .collect();
        let strip = Strip::of_rows(rows);
        assert_eq!(strip.usual_light(6.0), Some(200));
        assert_eq!(strip.usual_light(20.0), Some(91));
        assert_eq!(strip.usual_light(-20.0), None);
        assert_eq!(Strip::default().usual_light(6.0), None);
    }

    #[test]
    fn the_grounds_usual_lights_are_those_of_its_faces_two_sides() {
        // An edge strip left of the road, its corners along the route first from the left
        // side: bright at the road (its right side) and dark at the trees.
        let pattern = corner_pattern([0.0, 8.0, 0.0, 8.0], [6.0, 6.0, 2.0, 2.0]).unwrap();
        let cell = |lights: [u8; 4]| {
            let mut template = [0; FACE];
            template[CORNER_LIGHTS].copy_from_slice(&lights);
            vec![Cell {
                across: (2.0, 6.0),
                ground: Ground::Edge,
                driven: true,
                style: Style {
                    kind: 0,
                    texture: 5,
                    switches: 0,
                    light: 150,
                    template,
                    pattern,
                },
            }]
        };
        let rows = vec![
            cell([48, 48, 255, 255]),
            cell([40, 60, 250, 254]),
            cell([10, 10, 90, 90]),
        ];
        let strip = Strip::of_rows(rows);
        assert_eq!(strip.usual_lights(4.0), Some([252, 48]));
        assert_eq!(strip.usual_lights(-4.0), None);
    }

    #[test]
    fn the_land_before_a_wall_takes_no_face_the_stage_has_behind_its_wall() {
        let cell = |across, ground, driven, texture| Cell {
            across,
            ground,
            driven,
            style: Style {
                kind: 0,
                texture,
                switches: 0,
                light: 0x80,
                template: [0; FACE],
                pattern: 0,
            },
        };
        let wall = |distance| {
            vec![Stack {
                distance,
                tiers: vec![Tier {
                    height: 8.0,
                    style: cell((0.0, 0.0), Ground::Land, false, 9).style,
                }],
                cap: None,
            }]
        };
        // On the left the road's edge runs to a wall of trees at 6 m, with the forest's floor
        // behind it; on the right a verge lies before the wall and the floor behind.
        let rows: Vec<Vec<Cell>> = (0..12)
            .map(|_| {
                vec![
                    cell((6.0, 20.0), Ground::Land, false, 7),
                    cell((2.0, 6.0), Ground::Edge, true, 4),
                    cell((-2.0, 2.0), Ground::Road, true, 3),
                    cell((-6.0, -2.0), Ground::Land, true, 5),
                    cell((-20.0, -6.0), Ground::Land, false, 7),
                ]
            })
            .collect();
        let strip = Strip::of_rows(rows).with_walls([vec![wall(6.0); 12], vec![wall(6.0); 12]]);
        let land = |across| strip.land_beyond(0, across, 4.0).map(|s| s.texture);
        assert_eq!(land((4.0, 6.0)), Some(4));
        assert_eq!(land((-6.0, -4.0)), Some(5));
        // (The land of no built road's side is taken where it lies.)
        assert_eq!(
            strip
                .style_over(0, (8.0, 12.0), Want::Land)
                .map(|s| s.texture),
            Some(7)
        );
    }

    #[test]
    fn open_land_is_the_widest_laid_and_a_wide_face_takes_the_face_that_covers_most_of_it() {
        let cell = |across, ground, texture| Cell {
            across,
            ground,
            driven: true,
            style: Style {
                kind: 0,
                texture,
                switches: 0,
                light: 0x80,
                template: [0; FACE],
                pattern: 0,
            },
        };
        let row = vec![
            cell((6.0, 30.0), Ground::Land, 9),
            cell((4.0, 6.0), Ground::Land, 5),
            cell((-4.0, 4.0), Ground::Road, 3),
            cell((-6.0, -4.0), Ground::Land, 6),
        ];
        let strip = Strip::of_rows(vec![row; 4]);
        assert_eq!(strip.open_land(true).map(|s| s.texture), Some(9));
        assert_eq!(strip.open_land(false).map(|s| s.texture), Some(6));
        let over = |across, want| strip.style_over(1, across, want).map(|s| s.texture);
        assert_eq!(over((4.0, 20.0), Want::Land), Some(9));
        assert_eq!(over((4.0, 6.5), Want::Land), Some(5));
        // A face far wider than any of the stage's there is the open land's.
        assert_eq!(over((-30.0, -4.0), Want::Land), Some(6));
        let narrow = Strip::of_rows(vec![
            vec![
                cell((4.0, 5.0), Ground::Land, 5),
                cell((5.0, 30.0), Ground::Land, 9),
                cell((-4.0, 4.0), Ground::Road, 3),
            ];
            2
        ]);
        assert_eq!(
            narrow
                .style_over(0, (4.0, 4.9), Want::Land)
                .map(|s| s.texture),
            Some(5)
        );
        // The land of the other side is never taken, nor the road for the land.
        assert_eq!(over((-20.0, -1.0), Want::Land), Some(6));
        assert_eq!(over((-9.0, -5.0), Want::Road), Some(3));
    }

    #[test]
    fn rows_where_the_road_is_wider_than_usual_are_not_in_the_stretch() {
        let mut image = lined(150);
        // A lay-by over the last 30 rows: the left verge in the road's picture.
        for i in 120..150 {
            image.faces[5 * i + 1][1] = 3;
        }
        let chain = image.chain().unwrap();
        let strip = measure(&image, &chain, End::Finish, &surfaces());
        assert!(strip.from_end >= 30.0 * ROW - ROW, "{}", strip.from_end);
        for row in 0..strip.len() {
            assert_eq!(
                strip.style_at(row, 5.5, Want::Any).map(|s| s.texture),
                Some(5)
            );
        }
        // (The route's last point ends the last row but one.)
        let wider = strip.faults["the road wider or narrower than usual"];
        assert!((29..=30).contains(&wider), "{wider}");
    }

    fn standing(distance: f64, lowest: f64, highest: f64, texture: u8) -> Standing {
        let style = Strip::default()
            .open_land(true)
            .unwrap_or_else(|| measure_lined().style_at(0, 0.0, Want::Road).unwrap());
        Standing {
            left: true,
            distance,
            lowest,
            highest,
            back: false,
            style: Style { texture, ..style },
        }
    }

    fn measure_lined() -> Strip {
        let image = lined(150);
        measure(&image, &image.chain().unwrap(), End::Finish, &surfaces())
    }

    #[test]
    fn a_lined_roads_walls_are_copied_beside_every_row() {
        // The wall stands on one side of the lined road; the other is open.
        let strip = measure_lined();
        let walled = !strip.walls(0, true).is_empty();
        for row in 0..2 * strip.len() {
            let walls = strip.walls(row, walled);
            assert_eq!(walls.len(), 1, "row {row}");
            assert_eq!(walls[0].tiers.len(), 1);
            assert_eq!(walls[0].tiers[0].style.texture, 7);
            assert!(
                (walls[0].height() - 2.0).abs() < 1e-6,
                "{}",
                walls[0].height()
            );
            assert!(
                (walls[0].distance - 8.0).abs() < 1e-6,
                "{}",
                walls[0].distance
            );
            assert!(strip.walls(row, !walled).is_empty());
        }
        assert_eq!(strip.most_tiers(), 1);
    }

    /// The lined road with the wall's face beside the route's last row begun `begin` metres
    /// into its 8 m and ended `end` metres into them (the faces before and after it run on).
    fn measure_with_end_wall_face(begin: f64, end: f64) -> Strip {
        let rows = 150;
        let mut image = lined(rows);
        // (The route's last checkpoint stands in the middle of the last faces: its last row
        // lies beside the second half of the faces before them.)
        let from = 8.0 * (rows - 2) as f64;
        for n in 0..image.faces.len() {
            let face = image.faces[n];
            if !is_geometry(&face) || face[1] != 7 {
                continue;
            }
            let ids: Vec<usize> = (0..4).map(|k| dword(&face, 4 + 4 * k) as usize).collect();
            let xs: Vec<f64> = (ids.iter())
                .map(|&id| f64::from(image.points[id][0]) / f64::from(UNIT))
                .collect();
            let low = xs.iter().copied().fold(f64::MAX, f64::min);
            if (low - from).abs() > 1e-6 {
                continue;
            }
            for (id, x) in ids.into_iter().zip(xs) {
                let to = if x < from + 4.0 { begin } else { end };
                image.points[id][0] = ((from + to) * f64::from(UNIT)) as i32;
            }
        }
        measure(&image, &image.chain().unwrap(), End::Finish, &surfaces())
    }

    #[test]
    fn a_face_wound_to_be_seen_from_the_land_behind_is_turned_away_on_either_side() {
        // Two corners above, two below them, the picture running the way driven on the left.
        let (along, heights) = ([0.0, 8.0, 0.0, 8.0], [10.0, 10.0, 0.0, 0.0]);
        assert!(!turned_away(along, [14.0; 4], heights));
        assert!(turned_away(along, [-14.0; 4], heights));
        // The same face wound the other way.
        let back = [8.0, 0.0, 8.0, 0.0];
        assert!(turned_away(back, [14.0; 4], heights));
        assert!(!turned_away(back, [-14.0; 4], heights));
    }

    #[test]
    fn a_short_face_that_goes_on_from_a_wall_is_the_walls_and_one_that_stands_alone_is_not() {
        let walled = !measure_lined().walls(0, true).is_empty();
        // The wall's face beside the last row 4 m long, the wall's next face on from it: the
        // wall stands beside the last row.
        let joined = measure_with_end_wall_face(4.0, 8.0);
        assert_eq!(joined.end_walls(walled).len(), 1);
        assert!((joined.end_walls(walled)[0].distance - 8.0).abs() < 1e-6);
        // The same face a metre and a half off the wall's next: a thing of its own, too
        // short to be a wall.
        let alone = measure_with_end_wall_face(2.5, 6.5);
        assert!(alone.end_walls(walled).is_empty());
        // As long as a wall's faces are, it is one wherever it stands.
        let long = measure_with_end_wall_face(1.0, 7.0);
        assert_eq!(long.end_walls(walled).len(), 1);
    }

    #[test]
    fn of_a_walls_two_faces_back_to_back_the_one_seen_from_the_road_is_the_wall() {
        let back = Standing {
            back: true,
            ..standing(6.0, 0.0, 10.0, 20)
        };
        let walls = stacks(&[back, standing(6.1, 0.1, 10.0, 21)], &[], true);
        assert_eq!(walls.len(), 1);
        assert_eq!(walls[0].tiers.len(), 1);
        assert_eq!(walls[0].tiers[0].style.texture, 21);
        // With no front to it the back is what stands there (the far side of a cutting).
        let walls = stacks(&[back, standing(6.1, 10.0, 14.0, 21)], &[], true);
        assert_eq!(walls[0].tiers[0].style.texture, 20);
    }

    #[test]
    fn faces_one_over_another_are_one_wall_and_a_wall_behind_is_the_next() {
        let faces = [
            // A hedge with its cap, the same hedge drawn again in the first's height, a fence
            // 5 m behind them, and something floating well above the hedge.
            standing(6.0, 0.0, 2.0, 10),
            standing(6.2, 2.0, 2.5, 11),
            standing(6.1, 0.5, 2.2, 12),
            standing(6.0, 6.0, 7.0, 13),
            standing(11.0, 0.0, 1.5, 14),
        ];
        let found = stacks(&faces, &[], true);
        let textures = |s: &Stack| s.tiers.iter().map(|t| t.style.texture).collect::<Vec<_>>();
        assert_eq!(found.len(), 2);
        assert_eq!(textures(&found[0]), [10, 11]);
        assert!((found[0].height() - 2.5).abs() < 1e-9);
        assert!((found[0].distance - 6.0).abs() < 1e-9);
        assert_eq!(textures(&found[1]), [14]);
        assert!(stacks(&faces, &[], false).is_empty());
    }

    #[test]
    fn a_face_lying_from_a_walls_top_to_the_top_of_the_wall_behind_is_its_cap() {
        let lying = |across, height| Lying {
            left: true,
            across,
            height,
            style: standing(0.0, 0.0, 1.0, 9).style,
        };
        // A hedge: its near side at 6 m, its far side at 8 m, both 2 m tall.
        let sides = [standing(6.0, 0.0, 2.0, 7), standing(8.0, 0.0, 2.0, 8)];
        let cap = |faces: &[Lying]| stacks(&sides, faces, true)[0].cap.map(|s| s.texture);
        assert_eq!(cap(&[lying((6.0, 8.0), 2.0)]), Some(9));
        // Not a face at the hedge's foot, one that reaches further than the far side, nor one
        // of the other side of the road.
        assert_eq!(cap(&[lying((6.0, 8.0), 0.2)]), None);
        assert_eq!(cap(&[lying((6.0, 14.0), 2.0)]), None);
        let other = Lying {
            left: false,
            ..lying((6.0, 8.0), 2.0)
        };
        assert_eq!(cap(&[other]), None);
        // The far side has none, and a wall with nothing behind it has none.
        assert_eq!(stacks(&sides, &[lying((6.0, 8.0), 2.0)], true)[1].cap, None);
        assert_eq!(
            stacks(&sides[..1], &[lying((6.0, 8.0), 2.0)], true)[0].cap,
            None
        );
    }

    #[test]
    fn a_row_with_other_walls_than_most_takes_the_nearest_rows() {
        let wall = |texture: u8| stacks(&[standing(6.0, 0.0, 2.0, texture)], &[], true);
        // A gate in the third row; the walls go round.
        let rows = vec![wall(1), wall(2), Vec::new(), wall(4), wall(5)];
        let alike = walls_alike(rows);
        let textures: Vec<u8> = alike.iter().map(|r| r[0].tiers[0].style.texture).collect();
        assert_eq!(textures, [1, 2, 2, 4, 5]);
        // A row whose wall stands far from where most do, or far taller, takes its neighbour's.
        let at = |distance: f64, height: f64, texture: u8| {
            stacks(&[standing(distance, 0.0, height, texture)], &[], true)
        };
        let rows = vec![
            at(6.0, 2.0, 1),
            at(20.0, 2.0, 2),
            at(8.9, 2.2, 3),
            at(6.0, 9.0, 4),
        ];
        let alike = walls_alike(rows);
        let textures: Vec<u8> = alike.iter().map(|r| r[0].tiers[0].style.texture).collect();
        assert_eq!(textures, [1, 1, 3, 1]);
        // And its place changes by no more than a wall turns in a row.
        let distances: Vec<f64> = alike.iter().map(|r| r[0].distance).collect();
        for k in 0..4 {
            let step = (distances[k] - distances[(k + 3) % 4]).abs();
            assert!(step <= WALL_TURN + 1e-9, "{distances:?}");
        }
        // The faces of a picture are all lit as most of them are.
        let lit = |light: u8| {
            let mut face = standing(6.0, 0.0, 2.0, 1);
            face.style.light = light;
            stacks(&[face], &[], true)
        };
        let alike = walls_alike(vec![lit(10), lit(200), lit(12)]);
        let lights: Vec<u8> = alike.iter().map(|r| r[0].tiers[0].style.light).collect();
        assert_eq!(lights, [12, 12, 12]);
        // A side open in most rows is open.
        let open = walls_alike(vec![Vec::new(), wall(1), Vec::new()]);
        assert!(open.iter().all(Vec::is_empty));
    }

    #[test]
    fn a_wall_keeps_its_cycle_of_pictures_in_the_rows_that_have_it_not() {
        let hedge = |texture: u8| standing(6.0, 0.0, 2.0, texture);
        let trees = |distance: f64, texture: u8| standing(distance, 0.0, 10.0, texture);
        let row = |faces: &[Standing]| stacks(faces, &[], true);
        // A hedge in two pictures by turns in every row; behind it a line of trees in two
        // pictures by turns that wanders from the road and is not seen beside two rows.
        let rows = vec![
            row(&[hedge(1), trees(20.0, 11)]),
            row(&[hedge(2), trees(20.0, 12)]),
            row(&[hedge(1)]),
            row(&[hedge(2)]),
            row(&[hedge(1), trees(29.0, 11)]),
            row(&[hedge(2), trees(29.0, 12)]),
            row(&[hedge(1), trees(20.0, 11)]),
            row(&[hedge(2), trees(20.0, 12)]),
        ];
        let alike = walls_alike(rows);
        let pictures = |wall: usize| -> Vec<u8> {
            (alike.iter())
                .map(|r| r[wall].tiers[0].style.texture)
                .collect()
        };
        assert_eq!(pictures(0), [1, 2, 1, 2, 1, 2, 1, 2]);
        assert_eq!(pictures(1), [11, 12, 11, 12, 11, 12, 11, 12]);
        // Each wall's place changes by no more than a wall turns in a row, the trees' too.
        for wall in 0..2 {
            for k in 0..8 {
                let step = (alike[k][wall].distance - alike[(k + 7) % 8][wall].distance).abs();
                assert!(step <= WALL_TURN + 1e-9, "wall {wall} row {k}: {step}");
            }
        }
        // The rows that have the wall hold no order that comes round: the nearest row's.
        let lone = |texture: u8| Some(vec![texture]);
        assert_eq!(
            cycle_of(&[lone(1), lone(2), None, lone(1), lone(2)]),
            Some(3)
        );
        assert_eq!(cycle_of(&[lone(1), lone(1), None, lone(1)]), None);
        assert_eq!(
            cycle_of(&[
                lone(1),
                lone(2),
                lone(3),
                lone(4),
                lone(5),
                lone(6),
                lone(7),
                lone(8),
                lone(9),
                lone(10),
                lone(11),
                lone(12),
                lone(13),
                lone(14),
                lone(15),
                lone(16),
                lone(17),
                lone(18)
            ]),
            None
        );
    }

    #[test]
    fn a_transition_between_two_pictures_is_never_laid_face_beside_face() {
        // Corner k of the pattern: along high for k = 1 and 3, across high for k = 2 and 3.
        const PATTERN: u8 = 0b11_10_01_00;
        let cell = |across, ground, texture, over: u8, opacity: [u8; 4]| {
            let mut template = [0; FACE];
            template[SECOND_PICTURE] = over;
            set_second_opacity(&mut template, opacity);
            Cell {
                across,
                ground,
                driven: true,
                style: Style {
                    kind: 0,
                    texture,
                    switches: 0,
                    light: 0x80,
                    template,
                    pattern: PATTERN,
                },
            }
        };
        const ALONG: [u8; 4] = [0, 255, 0, 255];
        const ACROSS: [u8; 4] = [0, 0, 255, 255];
        // Twelve rows. The verge is grass (5) that turns to mud (7) over rows 3 and 4 and is
        // mud after; beyond it a narrow strip (6), and in most rows a wide field's edge, grass
        // (8) graded across into ploughed earth (9).
        let rows: Vec<Vec<Cell>> = (0..12u8)
            .map(|r| {
                let verge = match r {
                    0..=2 => cell((4.0, 8.0), Ground::Land, 5, 0, [0; 4]),
                    3 | 4 => cell((4.0, 8.0), Ground::Land, 5, 7, ALONG),
                    _ => cell((4.0, 8.0), Ground::Land, 7, 0, [0; 4]),
                };
                let far = if r < 9 {
                    cell((10.0, 40.0), Ground::Land, 8, 9, ACROSS)
                } else {
                    cell((10.0, 14.0), Ground::Land, 6, 0, [0; 4])
                };
                vec![
                    cell((-4.0, 4.0), Ground::Road, 3, 0, [0; 4]),
                    verge,
                    cell((8.0, 10.0), Ground::Land, 6, 0, [0; 4]),
                    far,
                ]
            })
            .collect();
        let strip = Strip::of_rows(rows);
        // The rows of the transition along the road take a look that lasts (their own picture
        // with nothing over it, from the nearest row that has it), though two rows of twelve
        // hold the transition.
        let verge = |row: usize| {
            let style = strip.style_at(row, 6.0, Want::Land).unwrap();
            (style.texture, style.template[SECOND_PICTURE])
        };
        assert_eq!(
            [verge(2), verge(3), verge(4), verge(5)],
            [(5, 0), (5, 0), (5, 0), (7, 0)]
        );
        // A blend across the road stays in its own place in its row.
        let edge = strip.style_at(0, 25.0, Want::Land).unwrap();
        assert_eq!((edge.texture, edge.template[SECOND_PICTURE]), (8, 9));
        // The open land is no transition: the land laid widest that is none (the strip, over
        // all the rows; the field's edge is wider), and the field's edge alone gives the
        // field's own picture with nothing over it.
        let open = strip.open_land(true).unwrap();
        assert_eq!((open.texture, open.template[SECOND_PICTURE]), (6, 0));
        let edges = Strip::of_rows(vec![vec![
            cell((-4.0, 4.0), Ground::Road, 3, 0, [0; 4]),
            cell((10.0, 40.0), Ground::Land, 8, 9, ACROSS),
        ]]);
        let open = edges.open_land(true).unwrap();
        assert_eq!((open.texture, open.template[SECOND_PICTURE]), (8, 0));
        assert_eq!(open.template[SECOND_OPACITY], [0; 4]);
        // And the usual look of a place takes no transition either.
        let usual = strip.usual_land((12.0, 38.0), 4.0).unwrap();
        assert_eq!((usual.texture, usual.template[SECOND_PICTURE]), (8, 0));
    }

    #[test]
    fn a_stage_whose_surfaces_are_not_known_gives_no_strip() {
        let image = lined(40);
        let chain = image.chain().unwrap();
        let strip = measure(&image, &chain, End::Start, &Surfaces::default());
        assert!(strip.is_empty());
        assert_eq!(strip.style_at(0, 0.0, Want::Road), None);
        assert!(strip.describe().starts_with("no strip"));
    }
}
