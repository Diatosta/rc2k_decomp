//! Finding a place of a built rally in the stages' own files: the stage faces near a point, each
//! with its stage, its number in that stage's course file and its type byte, and where it lies
//! against the nearest join (which road, how many metres from each stage's end, on which side).
//! What the debug window's "Joins" tab shows, and the entries of the joins file (`joins`) it
//! writes for a face or a place.

use super::course::{CourseImage, FaceBytes, Origin, UNIT, dword, is_geometry};
use super::join_frame::{RouteFrame, StageSpan};
use super::{BuildError, Built, Direction};

/// The farthest a face may lie from the point asked about, in metres.
pub const REACH: f64 = 60.0;

/// Half the length of the run a skeleton lays about a place, in metres.
const RUN_HALF: f64 = 10.0;

/// A stage face the builder kept, with its corners' box on the plan (metres).
#[derive(Clone, Debug)]
struct Kept {
    origin: Origin,
    kind: u8,
    corners: Vec<(f64, f64)>,
    low: (f64, f64),
    high: (f64, f64),
}

/// Where a place lies against the join nearest to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// The two stages the road joins, in the rally's order.
    pub stages: [u32; 2],
    /// Metres along the road from the first stage's end, and before the second stage's start line
    /// (negative: that far inside the stage).
    pub metres: [f64; 2],
    /// Whether the place lies left of the route.
    pub left: bool,
}

impl Spot {
    /// Which end of the road the place is nearer: 0 the first stage's, 1 the second's.
    pub fn nearer(&self) -> usize {
        usize::from(self.metres[0].abs() > self.metres[1].abs())
    }
}

/// A stage face found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub stage: u32,
    /// The face's number in the stage's own course file.
    pub face: u32,
    /// The face's type byte.
    pub kind: u8,
    /// Metres from the point (0 where the point is over the face).
    pub distance: f64,
    pub spot: Spot,
}

/// A built rally's faces and route, ready to be asked about places.
pub struct Locator {
    direction: Direction,
    frame: RouteFrame,
    kept: Vec<Kept>,
}

fn metres(units: i32) -> f64 {
    f64::from(units) / f64::from(UNIT)
}

/// The length of a step on the plan.
fn length(dx: f64, dz: f64) -> f64 {
    (dx * dx + dz * dz).sqrt()
}

/// The metres from `p` to the segment `a b`.
fn segment_distance(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let squared = dx * dx + dz * dz;
    let t = if squared > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dz) / squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    length(p.0 - a.0 - t * dx, p.1 - a.1 - t * dz)
}

fn in_triangle(p: (f64, f64), a: (f64, f64), b: (f64, f64), c: (f64, f64)) -> bool {
    let side = |u: (f64, f64), v: (f64, f64)| (v.0 - u.0) * (p.1 - u.1) - (v.1 - u.1) * (p.0 - u.0);
    let (x, y, z) = (side(a, b), side(b, c), side(c, a));
    (x >= 0.0 && y >= 0.0 && z >= 0.0) || (x <= 0.0 && y <= 0.0 && z <= 0.0)
}

/// The metres from `p` to a face's outline on the plan, 0 when it is over the face.
pub fn distance_to_face(corners: &[(f64, f64)], p: (f64, f64)) -> f64 {
    let n = corners.len();
    if n >= 3
        && (in_triangle(p, corners[0], corners[1], corners[2])
            || (n > 3 && in_triangle(p, corners[0], corners[2], corners[3])))
    {
        return 0.0;
    }
    (0..n)
        .map(|k| segment_distance(p, corners[k], corners[(k + 1) % n]))
        .fold(f64::INFINITY, f64::min)
}

/// A face's corners on the plan: the fourth only when the face names one of its own.
fn corners_of(image: &CourseImage, face: &FaceBytes) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::with_capacity(4);
    let mut named = Vec::with_capacity(4);
    for k in 0..4 {
        let n = dword(face, 4 + 4 * k) as usize;
        if n < image.points.len() && !(k == 3 && named.contains(&n)) {
            named.push(n);
            let p = image.points[n];
            out.push((metres(p[0]), metres(p[2])));
        }
    }
    out
}

impl Locator {
    /// The locator of a built rally. Refused: a course that is not one route.
    pub fn new(built: &Built) -> Result<Self, BuildError> {
        let image = CourseImage::parse(&built.course.file())?;
        let chain = image.chain()?;
        let route: Vec<(f64, f64)> = chain
            .iter()
            .map(|&c| {
                let p = image.marker_place(c);
                (metres(p[0]), metres(p[2]))
            })
            .collect();
        let spans: Vec<StageSpan> = built
            .report
            .stages
            .iter()
            .map(|s| StageSpan {
                number: s.number,
                first: s.first_checkpoint,
                last: s.last_checkpoint,
            })
            .collect();
        let frame = RouteFrame::new(route, spans).map_err(BuildError::new)?;
        let kept = image
            .faces
            .iter()
            .enumerate()
            .filter(|(_, f)| is_geometry(f))
            .filter_map(|(n, f)| {
                let origin = built
                    .course
                    .origins
                    .get(n)
                    .copied()
                    .flatten()
                    .filter(|o| o.stage != super::course::MADE_STAGE)?;
                let corners = corners_of(&image, f);
                let low = corners
                    .iter()
                    .fold((f64::MAX, f64::MAX), |a, c| (a.0.min(c.0), a.1.min(c.1)));
                let high = corners
                    .iter()
                    .fold((f64::MIN, f64::MIN), |a, c| (a.0.max(c.0), a.1.max(c.1)));
                (corners.len() >= 3).then_some(Kept {
                    origin,
                    kind: origin.kind,
                    corners,
                    low,
                    high,
                })
            })
            .collect();
        Ok(Self {
            direction: built.report.direction,
            frame,
            kept,
        })
    }

    /// Where the place `p` (metres) lies against the nearest join.
    fn spot(&self, p: (f64, f64)) -> Option<Spot> {
        let place = self.frame.locate(p)?;
        Some(Spot {
            stages: place.stages,
            metres: [place.at, place.to_second],
            left: place.left(),
        })
    }

    /// The stage faces nearest to `p` (metres on the plan) within `REACH`, nearest first, at most
    /// `count`.
    pub fn near(&self, p: (f64, f64), count: usize) -> Vec<Found> {
        let mut close: Vec<(f64, &Kept)> = self
            .kept
            .iter()
            .filter(|k| {
                p.0 >= k.low.0 - REACH
                    && p.0 <= k.high.0 + REACH
                    && p.1 >= k.low.1 - REACH
                    && p.1 <= k.high.1 + REACH
            })
            .map(|k| (distance_to_face(&k.corners, p), k))
            .filter(|(d, _)| *d <= REACH)
            .collect();
        close.sort_by(|a, b| a.0.total_cmp(&b.0));
        close
            .into_iter()
            .take(count)
            .filter_map(|(distance, k)| {
                let centre = ((k.low.0 + k.high.0) / 2.0, (k.low.1 + k.high.1) / 2.0);
                Some(Found {
                    stage: k.origin.stage,
                    face: k.origin.face,
                    kind: k.kind,
                    distance,
                    spot: self.spot(centre)?,
                })
            })
            .collect()
    }

    /// The place of the route's checkpoint `n` (metres on the plan).
    pub fn route_place(&self, n: usize) -> (f64, f64) {
        self.frame.checkpoint(n)
    }

    /// The route's frame.
    pub fn frame(&self) -> &RouteFrame {
        &self.frame
    }

    /// The place `p` against the nearest join.
    pub fn spot_at(&self, p: (f64, f64)) -> Option<Spot> {
        self.spot(p)
    }

    /// The `[[join]]` header of a join's entries.
    fn header(&self, spot: &Spot) -> String {
        let way = match self.direction {
            Direction::Forward => String::new(),
            Direction::Backward => "direction = \"backward\"\n".to_owned(),
        };
        format!(
            "[[join]]\nstages = [{}, {}]\n{way}",
            spot.stages[0], spot.stages[1]
        )
    }

    /// The joins-file entry that takes the face away (`keep` false) or keeps it.
    pub fn face_entry(&self, found: &Found, keep: bool) -> String {
        format!(
            "{}[[join.{}]]\nstage = {}\nface = {}\nkind = {}\n",
            self.header(&found.spot),
            if keep { "keep" } else { "cut" },
            found.stage,
            found.face,
            found.kind
        )
    }

    /// A `[[join.run]]` entry about the place: the stage whose end is nearer, the side, a stretch of
    /// twenty metres about the place; the barrier's own height, distance and picture left to fill.
    pub fn run_entry(&self, spot: &Spot) -> String {
        let end = spot.nearer();
        let from = (spot.metres[end] - RUN_HALF).max(0.0);
        format!(
            "{}[[join.run]]\nstage = {}\nside = \"{}\"\nfrom = {from:.1}\nto = {:.1}\n\
             # height = 3.0\n# distance = 6.0\n# picture = \"barrier\"\n",
            self.header(spot),
            spot.stages[end],
            if spot.left { "left" } else { "right" },
            from + 2.0 * RUN_HALF,
        )
    }
}
