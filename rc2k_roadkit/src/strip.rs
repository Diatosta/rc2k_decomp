//! A stage's own ground beside its route, row by row: the faces across the road of a clean stretch
//! near one of the route's ends, each with its place across, what it is (by the game's record of
//! its picture's surfaces) and its style. A road laid on from the stage takes each of its faces'
//! styles from the stage's face at the same place across, in the stage's own order along the road,
//! so that nothing about the stage's look is guessed.

use super::course::{CourseImage, FACE, dword, is_geometry, is_ground, switches};
use super::profile::{
    End, Nearby, RoutePoint, Style, corner_pattern, distances, plan, route, steepness,
};
use std::collections::BTreeMap;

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
/// The fault of a row whose ground ends at its road's edges.
const NO_GROUND: &str = "no ground beside the road";
/// How far from a face's edge a place across may lie to still take the face, in metres.
const NEAR_CELL: f64 = 2.0;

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

/// The rows of a stage's clean stretch, in the order they are driven.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Strip {
    rows: Vec<Vec<Cell>>,
    /// Whether the pictures' surfaces tell the land from the road.
    land_tells: bool,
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
        format!(
            "its own ground in {} rows from {:.0} m in{}",
            self.rows.len(),
            self.from_end,
            if self.seamless {
                ", going round with no seam"
            } else {
                ""
            }
        )
    }

    /// Every style of the strip.
    pub fn styles_mut(&mut self) -> impl Iterator<Item = &mut Style> {
        self.rows.iter_mut().flatten().map(|c| &mut c.style)
    }

    fn row(&self, row: usize) -> &[Cell] {
        &self.rows[row % self.rows.len()]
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
        if self.rows.is_empty() {
            return None;
        }
        let n = self.rows.len();
        let (lo, hi) = (across.0.min(across.1), across.0.max(across.1));
        let left = (lo + hi) / 2.0;
        let wanted = |c: &Cell| match want {
            Want::Any => c.driven,
            Want::Road => c.driven && c.ground != Ground::Land,
            // Never a face of the road's surface where the surfaces tell the two apart.
            Want::Land => {
                (c.across.0 + c.across.1) * left > 0.0
                    && (c.ground == Ground::Land || (!self.land_tells && c.ground != Ground::Edge))
            }
        };
        let found = [row, row + 1, row + n - 1]
            .into_iter()
            .find_map(|r| match want {
                Want::Any => Self::cell_in(self.row(r), left, wanted),
                Want::Road | Want::Land => {
                    let gap = |c: &Cell| (c.across.0 - left).max(left - c.across.1).max(0.0);
                    let uncovered =
                        |c: &Cell| (hi - lo) - (c.across.1.min(hi) - c.across.0.max(lo)).max(0.0);
                    self.row(r).iter().filter(|c| wanted(c)).min_by(|a, b| {
                        (uncovered(a), gap(a), a.across.1 - a.across.0)
                            .partial_cmp(&(uncovered(b), gap(b), b.across.1 - b.across.0))
                            .unwrap_or(std::cmp::Ordering::Equal)
                    })
                }
            })?;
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
            let alike =
                |s: &Style| s.texture == cell.style.texture && s.pattern == cell.style.pattern;
            match widths.iter_mut().find(|(s, _)| alike(s)) {
                Some((_, width)) => *width += cell.across.1 - cell.across.0,
                None => widths.push((cell.style, cell.across.1 - cell.across.0)),
            }
        }
        widths
            .into_iter()
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
            .map(|(style, _)| style)
    }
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
    /// The road's reach to the left and to the right of the route; none where the route's middle
    /// lies on no road face.
    road: Option<(f64, f64)>,
    bend: f64,
    from_end: f64,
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
}

impl Rows {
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
            let scenery = || {
                steepness(&corners) > LYING
                    && surfaces
                        .of(face)
                        .is_some_and(|cells| cells.iter().all(|c| c & 0xF != 0))
                    && ground_of(face) == Some(Ground::Land)
            };
            if !driven && !scenery() {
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
        // Each row judged, in the order driven.
        let tangent = |along: f64| {
            let i = cum.partition_point(|&c| c < along).min(all.len() - 1);
            all[i].tangent
        };
        let judged: Vec<(i64, Judged)> = rows
            .into_iter()
            .map(|(n, cells)| {
                let (from, to) = (n as f64 * ROW, (n + 1) as f64 * ROW);
                let (a, b) = (tangent(from), tangent(to));
                let (sine, cosine) = (a.0 * b.1 - a.1 * b.0, a.0 * b.0 + a.1 * b.1);
                let judged = Judged {
                    road: road_reach(&cells),
                    bend: if cosine > 0.0 { sine.abs() } else { SHARP },
                    from_end: from_end(from).min(from_end(to)),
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
        Some(Self {
            judged,
            usual,
            land_tells,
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
        let walled_in = !judged.iter().any(|(_, j)| self.fault(j).is_none());
        let clean = |j: &Judged, most_bend: f64| {
            let fault = self.fault(j);
            (fault.is_none() || (walled_in && fault == Some(NO_GROUND))) && j.bend <= most_bend
        };
        let mut faults: BTreeMap<&'static str, usize> = BTreeMap::new();
        for (_, j) in judged {
            if let Some(fault) = self.fault(j) {
                *faults.entry(fault).or_default() += 1;
            }
        }
        // The runs of clean rows that follow one another, the nearest the end first; with the least
        // bend that gives a run long enough.
        for (try_n, &most_bend) in BENDS.iter().enumerate() {
            let least = if try_n + 1 == BENDS.len() {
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
            return Strip {
                rows: kept.iter().map(|(_, j)| j.cells.clone()).collect(),
                land_tells,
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
